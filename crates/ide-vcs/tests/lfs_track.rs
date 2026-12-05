//! Tracking patterns with LFS in `.gitattributes`, and the files they match.

use ide_core::CancellationToken;
use ide_vcs::Repo;
use std::{fs, path::Path, process::Command};

const POINTER: &str = "version https://git-lfs.github.com/spec/v1\noid sha256:4d7a214614ab2935c943f9e0ff69d22eadbb8f32b1258daaa5e2ca24d17e2393\nsize 12345\n";

fn git(root: &Path, args: &[&str]) {
    // The machine's own LFS filters must not rewrite the fixture's pointer files.
    let result = Command::new("git")
        .current_dir(root)
        .args(["-c", "filter.lfs.process=", "-c", "filter.lfs.clean=cat", "-c", "filter.lfs.smudge=cat"])
        .args(["-c", "filter.lfs.required=false"])
        .args(args)
        .output()
        .unwrap();
    assert!(result.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&result.stderr));
}

#[test]
fn tracks_and_untracks_patterns() {
    let temp = tempfile::tempdir().unwrap();
    let root = dunce::canonicalize(temp.path()).unwrap();
    git(&root, &["init", "-qb", "main"]);
    fs::write(root.join(".gitattributes"), "*.txt text eol=lf\n# *.old filter=lfs\n").unwrap();
    fs::write(root.join("model.psd"), POINTER).unwrap();
    fs::write(root.join("song.wav"), vec![1u8; 300]).unwrap();
    fs::write(root.join("notes.txt"), "plain").unwrap();

    let repo = Repo::discover(&root).unwrap().unwrap();
    let cancel = CancellationToken::default();
    assert!(repo.lfs_overview(&cancel).is_err(), "untrusted projects run no LFS commands");
    repo.set_execution_allowed(true);
    assert!(repo.lfs_overview(&cancel).unwrap().patterns.is_empty());

    let patterns = ["*.psd".to_owned(), "*.wav".to_owned(), "*.psd".to_owned()];
    repo.lfs_track(&patterns, &cancel, &|_| {}).unwrap();
    assert_eq!(
        fs::read_to_string(root.join(".gitattributes")).unwrap(),
        "*.txt text eol=lf\n# *.old filter=lfs\n*.psd filter=lfs diff=lfs merge=lfs -text\n*.wav filter=lfs diff=lfs merge=lfs -text\n"
    );
    assert!(repo.lfs_track(&["my file.bin".to_owned()], &cancel, &|_| {}).is_err());

    git(&root, &["add", "-A"]);
    let overview = repo.lfs_overview(&cancel).unwrap();
    assert_eq!(overview.patterns, ["*.psd", "*.wav"]);
    let files: Vec<_> = overview.files.iter().map(|f| (f.path.as_str(), f.pointer, f.size)).collect();
    assert_eq!(files, [("model.psd", true, Some(12345)), ("song.wav", false, Some(300))]);

    repo.lfs_untrack(&["*.psd".to_owned()]).unwrap();
    assert_eq!(
        fs::read_to_string(root.join(".gitattributes")).unwrap(),
        "*.txt text eol=lf\n# *.old filter=lfs\n*.wav filter=lfs diff=lfs merge=lfs -text\n"
    );
}
