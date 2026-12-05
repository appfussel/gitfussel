//! The reflog lists where HEAD has been and marks commits that only the reflog still keeps.

use ide_core::CancellationToken;
use ide_vcs::*;
use std::path::Path;
use std::process::Command;

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").current_dir(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

#[test]
fn lists_entries_and_lost_commits() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = dunce::canonicalize(tmp.path()).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    for (key, value) in [("user.name", "Test"), ("user.email", "test@example.com"), ("commit.gpgsign", "false")] {
        git(&dir, &["config", key, value]);
    }
    for (file, message) in [("a", "first"), ("b", "second: with a colon")] {
        std::fs::write(dir.join(file), "x\n").unwrap();
        git(&dir, &["add", "."]);
        git(&dir, &["commit", "-q", "-m", message]);
    }
    git(&dir, &["reset", "-q", "--hard", "HEAD~1"]);

    let repo = Repo::discover(&dir).unwrap().unwrap();
    repo.set_execution_allowed(true);
    let entries = repo.reflog(None, 50, &CancellationToken::new()).unwrap();

    let summary: Vec<_> =
        entries.iter().map(|e| (e.selector.as_str(), e.action.as_str(), e.message.as_str(), e.lost)).collect();
    assert_eq!(
        summary,
        [
            ("HEAD@{0}", "reset", "moving to HEAD~1", false),
            ("HEAD@{1}", "commit", "second: with a colon", true),
            ("HEAD@{2}", "commit (initial)", "first", false),
        ]
    );
    assert!(entries.iter().all(|e| e.time_ms > 0.0 && e.commit.len() == 40));
    assert_eq!(repo.reflog(None, 1, &CancellationToken::new()).unwrap().len(), 1);

    // The view shows a lost commit's details through the log.
    let lost = &entries[1].commit;
    let found = repo.log(&LogQuery { branch: Some(lost.clone()), limit: 1, ..Default::default() }).unwrap();
    assert_eq!(found.first().map(|c| &c.id), Some(lost));
}
