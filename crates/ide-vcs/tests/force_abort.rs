//! Getting out of a rebase whose step was interrupted and left files that block `--abort`.

use ide_core::CancellationToken;
use ide_vcs::Repo;
use std::path::Path;
use std::process::Command;

fn git(dir: &Path, args: &[&str], env: &[(&str, &str)]) -> std::process::Output {
    Command::new("git").current_dir(dir).args(args).envs(env.iter().copied()).output().unwrap()
}

fn ok(dir: &Path, args: &[&str]) -> String {
    let out = git(dir, args, &[]);
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

#[test]
fn leaves_a_root_rebase_that_cannot_be_aborted() {
    let temp = tempfile::tempdir().unwrap();
    let root = dunce::canonicalize(temp.path()).unwrap();
    ok(&root, &["init", "-qb", "main"]);
    for (key, value) in [("user.name", "Test"), ("user.email", "test@example.com"), ("commit.gpgsign", "false")] {
        ok(&root, &["config", key, value]);
    }
    for n in 0..3 {
        std::fs::write(root.join("a.txt"), format!("version {n}\n")).unwrap();
        ok(&root, &["add", "-A"]);
        ok(&root, &["commit", "-qm", &format!("step {n}")]);
    }
    let tip = ok(&root, &["rev-parse", "HEAD"]);

    // A root rebase checks out an empty commit first; stopping right there leaves no tracked files.
    let todo = root.join("todo");
    std::fs::write(&todo, "exec false\n").unwrap();
    let editor = format!("cp '{}'", todo.display());
    let started = git(&root, &["rebase", "-i", "--root"], &[("GIT_SEQUENCE_EDITOR", &editor)]);
    assert!(!started.status.success(), "the exec step stops the rebase");
    // As after an interrupted checkout: a half written file where a tracked one goes.
    std::fs::write(root.join("a.txt"), "").unwrap();

    let repo = Repo::discover(&root).unwrap().unwrap();
    repo.set_execution_allowed(true);
    let cancel = CancellationToken::default();
    assert_eq!(repo.operation().unwrap().as_deref(), Some("rebase"));
    assert!(repo.abort_operation(&cancel, &|_| {}).is_err(), "git refuses to overwrite the file");

    repo.force_abort_rebase(&cancel, &|_| {}).unwrap();
    assert_eq!(repo.operation().unwrap(), None);
    assert_eq!(ok(&root, &["rev-parse", "--abbrev-ref", "HEAD"]), "main");
    assert_eq!(ok(&root, &["rev-parse", "HEAD"]), tip);
    assert_eq!(std::fs::read_to_string(root.join("a.txt")).unwrap(), "version 2\n");
    assert!(repo.force_abort_rebase(&cancel, &|_| {}).is_err(), "nothing left to abort");
}
