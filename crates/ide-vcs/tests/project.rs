//! A repository's own config values and its object store.

use ide_core::CancellationToken;
use ide_vcs::{ConfigScope, Repo};
use std::{fs, path::Path, process::Command};

fn git(root: &Path, args: &[&str]) {
    let result = Command::new("git")
        .current_dir(root)
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false"])
        .args(args)
        .output()
        .unwrap();
    assert!(result.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&result.stderr));
}

#[test]
fn sets_and_removes_local_values() {
    let temp = tempfile::tempdir().unwrap();
    let root = dunce::canonicalize(temp.path()).unwrap();
    git(&root, &["init", "-qb", "main"]);
    let repo = Repo::discover(&root).unwrap().unwrap();
    repo.set_execution_allowed(true);

    assert_eq!(repo.config_get_in("user.email", ConfigScope::Local).unwrap(), None);
    repo.config_set_local("user.email", Some(" work@example.com ")).unwrap();
    assert_eq!(repo.config_get_in("user.email", ConfigScope::Local).unwrap().as_deref(), Some("work@example.com"));

    repo.config_set_local("user.email", Some("")).unwrap();
    assert_eq!(repo.config_get_in("user.email", ConfigScope::Local).unwrap(), None);
    // Removing a value that is not set is fine.
    repo.config_set_local("user.email", None).unwrap();
}

#[test]
fn gc_packs_loose_objects() {
    let temp = tempfile::tempdir().unwrap();
    let root = dunce::canonicalize(temp.path()).unwrap();
    git(&root, &["init", "-qb", "main"]);
    fs::write(root.join("a.txt"), "a").unwrap();
    git(&root, &["add", "a.txt"]);
    git(&root, &["commit", "-qm", "First"]);
    let repo = Repo::discover(&root).unwrap().unwrap();
    repo.set_execution_allowed(true);

    let before = repo.object_stats().unwrap();
    assert_eq!(before.loose_objects, 3, "blob, tree and commit");
    assert_eq!(before.packs, 0);

    repo.gc(&CancellationToken::default(), &|_| {}).unwrap();
    let after = repo.object_stats().unwrap();
    assert_eq!(after.loose_objects, 0);
    assert_eq!(after.packed_objects, 3);
    assert_eq!(after.packs, 1);
    repo.prune(&CancellationToken::default(), &|_| {}).unwrap();
}
