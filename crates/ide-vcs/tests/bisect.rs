//! Bisecting a history down to the commit that broke it.

use ide_core::CancellationToken;
use ide_vcs::{BisectMark, Repo};
use std::path::Path;
use std::process::Command;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").current_dir(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

#[test]
fn finds_the_first_bad_commit_and_resets() {
    let temp = tempfile::tempdir().unwrap();
    let root = dunce::canonicalize(temp.path()).unwrap();
    git(&root, &["init", "-qb", "main"]);
    for (key, value) in [("user.name", "Test"), ("user.email", "test@example.com"), ("commit.gpgsign", "false")] {
        git(&root, &["config", key, value]);
    }
    let mut commits = Vec::new();
    for n in 0..10 {
        std::fs::write(root.join("state.txt"), if n < 6 { "works" } else { "broken" }).unwrap();
        std::fs::write(root.join("n.txt"), n.to_string()).unwrap();
        git(&root, &["add", "-A"]);
        git(&root, &["commit", "-qm", &format!("step {n}")]);
        commits.push(git(&root, &["rev-parse", "HEAD"]));
    }

    let repo = Repo::discover(&root).unwrap().unwrap();
    repo.set_execution_allowed(true);
    let cancel = CancellationToken::default();
    let quiet = |_: String| {};
    assert_eq!(repo.bisect_state(&cancel).unwrap(), None);

    // Marking starts the bisect by itself.
    repo.bisect_mark(BisectMark::Bad, None, &cancel, &quiet).unwrap();
    let started = repo.bisect_state(&cancel).unwrap().unwrap();
    assert_eq!(started.original.as_deref(), Some("main"));
    assert_eq!(started.bad.as_deref(), Some(commits[9].as_str()));
    assert_eq!(started.remaining, 0);

    repo.bisect_mark(BisectMark::Good, Some(&commits[0]), &cancel, &quiet).unwrap();
    let state = repo.bisect_state(&cancel).unwrap().unwrap();
    assert_eq!(state.remaining, 9);
    assert!(state.steps > 0);

    let found = loop {
        let state = repo.bisect_state(&cancel).unwrap().unwrap();
        if let Some(first) = state.first_bad {
            break first;
        }
        let broken = std::fs::read_to_string(root.join("state.txt")).unwrap() == "broken";
        let mark = if broken { BisectMark::Bad } else { BisectMark::Good };
        repo.bisect_mark(mark, None, &cancel, &quiet).unwrap();
    };
    assert_eq!(found, commits[6]);

    repo.bisect_reset(&cancel, &quiet).unwrap();
    assert_eq!(repo.bisect_state(&cancel).unwrap(), None);
    assert_eq!(git(&root, &["rev-parse", "--abbrev-ref", "HEAD"]), "main");
}

#[test]
fn starts_between_two_commits() {
    let temp = tempfile::tempdir().unwrap();
    let root = dunce::canonicalize(temp.path()).unwrap();
    git(&root, &["init", "-qb", "main"]);
    for (key, value) in [("user.name", "Test"), ("user.email", "test@example.com"), ("commit.gpgsign", "false")] {
        git(&root, &["config", key, value]);
    }
    let mut commits = Vec::new();
    for n in 0..4 {
        std::fs::write(root.join("n.txt"), n.to_string()).unwrap();
        git(&root, &["add", "-A"]);
        git(&root, &["commit", "-qm", &format!("step {n}")]);
        commits.push(git(&root, &["rev-parse", "HEAD"]));
    }
    let repo = Repo::discover(&root).unwrap().unwrap();
    repo.set_execution_allowed(true);
    let cancel = CancellationToken::default();
    repo.bisect_start(Some(&commits[3]), &[commits[0].clone()], &cancel, &|_| {}).unwrap();
    let state = repo.bisect_state(&cancel).unwrap().unwrap();
    assert_eq!(state.good, vec![commits[0].clone()]);
    assert_eq!(state.remaining, 3);
    assert_ne!(git(&root, &["rev-parse", "HEAD"]), commits[3], "it checks out a commit in between");
}
