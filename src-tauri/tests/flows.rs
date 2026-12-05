use ide_vcs::{CommitOptions, LogQuery, Repo};
use std::process::Command;

fn git(dir: &std::path::Path, args: &[&str]) {
    assert!(Command::new("git").current_dir(dir).args(args).status().unwrap().success());
}

#[test]
fn stage_hunks_commit_and_log() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    git(d, &["init", "-q", "-b", "main"]);
    git(d, &["config", "user.name", "T"]);
    git(d, &["config", "user.email", "t@example.com"]);
    std::fs::write(d.join("a.txt"), "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n").unwrap();
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "init"]);
    let repo = Repo::discover(d).unwrap().unwrap();
    repo.set_execution_allowed(true);
    let utf8 = || -> ide_vcs::TextEncoding { encoding_rs::UTF_8.into() };

    std::fs::write(d.join("a.txt"), "1x\n2\n3\n4\n5\n6\n7\n8\n9\n10x\n").unwrap();
    let path = repo.root().join("a.txt");
    let current = std::fs::read_to_string(&path).unwrap();
    let hunks = repo.line_hunks(&path, &current, true, utf8()).unwrap();
    assert_eq!(hunks.len(), 2, "{hunks:?}");
    repo.stage_hunks(&path, &current, &[0], utf8()).unwrap();
    let st = repo.status().unwrap();
    assert!(st[0].staged.is_some() && st[0].unstaged.is_some(), "{st:?}");

    // Nothing staged: commit the unstaged file through `stage`.
    repo.unstage(std::slice::from_ref(&path)).unwrap();
    let options = CommitOptions { run_hooks: true, stage: vec![ide_core::IpcPath(path.clone())], ..Default::default() };
    repo.commit_with("second", &options, &|_| Ok(utf8())).unwrap();
    assert!(repo.status().unwrap().is_empty());

    let q = LogQuery { limit: 10, path: Some(ide_core::IpcPath(path.clone())), follow: true, ..Default::default() };
    let log = repo.log(&q).unwrap();
    assert_eq!(log.len(), 2);
    let all = repo.log(&LogQuery { limit: 10, ..Default::default() }).unwrap();
    assert_eq!(all.len(), 2);
    let range =
        repo.log(&LogQuery { limit: 10, range: Some(format!("{}..HEAD", all[1].id)), ..Default::default() }).unwrap();
    assert_eq!(range.len(), 1);
    assert_eq!(repo.file_at(&path, Some(":0"), utf8()).unwrap().unwrap(), current);

    // Checked files: a new file and one changed file are committed, a staged file left out stays staged.
    std::fs::write(d.join("new.txt"), "new\n").unwrap();
    std::fs::write(d.join("b.txt"), "b\n").unwrap();
    std::fs::write(d.join("a.txt"), "changed\n").unwrap();
    repo.stage(&[repo.root().join("b.txt")]).unwrap();
    let options = CommitOptions {
        run_hooks: true,
        stage: vec![ide_core::IpcPath(repo.root().join("new.txt")), ide_core::IpcPath(path.clone())],
        exclude: vec![ide_core::IpcPath(repo.root().join("b.txt"))],
        ..Default::default()
    };
    repo.commit_with("third", &options, &|_| Ok(utf8())).unwrap();
    let files: Vec<String> = repo.commit_files("HEAD").unwrap().into_iter().map(|f| f.path).collect();
    assert_eq!(files, ["a.txt", "new.txt"]);
    let st = repo.status().unwrap();
    assert_eq!(st.len(), 1, "{st:?}");
    assert_eq!(st[0].rel_path, "b.txt");
    assert!(st[0].staged.is_some());
}

#[test]
fn partial_commit_of_hunks_and_single_lines() {
    use ide_vcs::{HunkRange, PartialCommitFile, PartialCommitHunk};
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    git(d, &["init", "-q", "-b", "main"]);
    git(d, &["config", "user.name", "T"]);
    git(d, &["config", "user.email", "t@example.com"]);
    let original: String = (1..=30).map(|i| format!("line {i}\n")).collect();
    std::fs::write(d.join("f.txt"), &original).unwrap();
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "init"]);
    let repo = Repo::discover(d).unwrap().unwrap();
    repo.set_execution_allowed(true);
    let utf8 = || -> ide_vcs::TextEncoding { encoding_rs::UTF_8.into() };

    let edited = original.replace("line 2\n", "two a\ntwo b\n").replace("line 28\n", "twenty-eight\n");
    std::fs::write(d.join("f.txt"), &edited).unwrap();
    let path = repo.root().join("f.txt");
    let hunks = repo.line_hunks(&path, &edited, false, utf8()).unwrap();
    assert_eq!(hunks.len(), 2, "{hunks:?}");
    let range = |h: &ide_vcs::LineHunk| HunkRange {
        start: h.start,
        lines: h.lines,
        old_start: h.old_start,
        old_lines: h.old_lines,
    };
    let lines: Vec<&str> = edited.split_inclusive('\n').collect();
    let first = &hunks[0];
    let new_text = lines[first.start as usize..(first.start + first.lines) as usize].concat();

    // Of the first hunk only the removal of "line 2" and the line "two a"; the second hunk stays out.
    let file = PartialCommitFile {
        path: ide_core::IpcPath(path.clone()),
        hunks: vec![],
        line_hunks: vec![PartialCommitHunk {
            range: range(first),
            old_text: first.old_text.clone(),
            new_text,
            deletions: vec![0],
            additions: vec![0],
        }],
        prepared: None,
    };
    let options = CommitOptions { run_hooks: true, partial: vec![file], ..Default::default() };
    repo.commit_with("partial", &options, &|_| Ok(utf8())).unwrap();
    let committed = repo.file_at(&path, Some("HEAD"), utf8()).unwrap().unwrap();
    assert_eq!(committed, original.replace("line 2\n", "two a\n"));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), edited, "the working tree is untouched");

    // Whole hunks: the remaining change at line 28.
    let hunks = repo.line_hunks(&path, &edited, false, utf8()).unwrap();
    let last = hunks.iter().find(|h| h.old_text == "line 28\n").unwrap();
    let file = PartialCommitFile {
        path: ide_core::IpcPath(path.clone()),
        hunks: vec![range(last)],
        line_hunks: vec![],
        prepared: None,
    };
    let options = CommitOptions { run_hooks: true, partial: vec![file], ..Default::default() };
    repo.commit_with("rest", &options, &|_| Ok(utf8())).unwrap();
    let committed = repo.file_at(&path, Some("HEAD"), utf8()).unwrap().unwrap();
    assert_eq!(committed, original.replace("line 2\n", "two a\n").replace("line 28\n", "twenty-eight\n"));
}

#[test]
fn update_selected_branch_and_compare_with_current() {
    let tmp = tempfile::tempdir().unwrap();
    let (origin, work, other) = (tmp.path().join("origin"), tmp.path().join("work"), tmp.path().join("other"));
    std::fs::create_dir(&origin).unwrap();
    git(&origin, &["init", "-q", "--bare", "-b", "main"]);
    let clone = |dir: &std::path::Path| {
        git(tmp.path(), &["clone", "-q", origin.to_str().unwrap(), dir.to_str().unwrap()]);
        git(dir, &["config", "user.name", "T"]);
        git(dir, &["config", "user.email", "t@example.com"]);
    };
    clone(&other);
    std::fs::write(other.join("a.txt"), "1\n").unwrap();
    git(&other, &["add", "."]);
    git(&other, &["commit", "-qm", "init"]);
    git(&other, &["push", "-q", "origin", "main", "main:feature"]);
    clone(&work);
    git(&work, &["branch", "-q", "--track", "feature", "origin/feature"]);

    std::fs::write(other.join("b.txt"), "2\n").unwrap();
    git(&other, &["add", "."]);
    git(&other, &["commit", "-qm", "feature work"]);
    git(&other, &["push", "-q", "origin", "HEAD:feature"]);

    let repo = Repo::discover(&work).unwrap().unwrap();
    repo.set_execution_allowed(true);
    let updates = repo.update_branches(&["feature".to_string()], &ide_core::CancellationToken::new(), &|_| {}).unwrap();
    assert_eq!(updates.len(), 1);
    assert!(matches!(updates[0].status, ide_vcs::BranchUpdateStatus::Updated), "{updates:?}");

    // Compare with Current: commits in `feature` that `main` lacks, and the files between them.
    let q = LogQuery { limit: 10, range: Some("main..feature".into()), ..Default::default() };
    let commits = repo.log(&q).unwrap();
    assert_eq!(commits.iter().map(|c| c.summary.as_str()).collect::<Vec<_>>(), ["feature work"]);
    let back = LogQuery { limit: 10, range: Some("feature..main".into()), ..Default::default() };
    assert!(repo.log(&back).unwrap().is_empty());
    let files = repo.diff_revisions("main", "feature").unwrap();
    assert_eq!(files.len(), 1);
    assert!(files[0].path.ends_with("b.txt"), "{files:?}");
}

#[test]
fn rejected_push_after_rebase_can_be_forced_with_lease() {
    let tmp = tempfile::tempdir().unwrap();
    let origin = tmp.path().join("origin.git");
    let d = tmp.path().join("work");
    git(tmp.path(), &["init", "-q", "--bare", "-b", "main", origin.to_str().unwrap()]);
    git(tmp.path(), &["clone", "-q", origin.to_str().unwrap(), d.to_str().unwrap()]);
    git(&d, &["config", "user.name", "T"]);
    git(&d, &["config", "user.email", "t@example.com"]);
    std::fs::write(d.join("a.txt"), "a\n").unwrap();
    git(&d, &["add", "."]);
    git(&d, &["commit", "-qm", "first"]);
    git(&d, &["push", "-q", "-u", "origin", "main"]);
    std::fs::write(d.join("a.txt"), "b\n").unwrap();
    git(&d, &["commit", "-qam", "second"]);
    git(&d, &["push", "-q"]);
    // Rewrite the pushed commit, as a rebase or amend does.
    std::fs::write(d.join("a.txt"), "c\n").unwrap();
    git(&d, &["commit", "-q", "--amend", "-am", "second, reworded"]);

    let repo = Repo::discover(&d).unwrap().unwrap();
    repo.set_execution_allowed(true);
    let cancel = ide_core::CancellationToken::new();
    let selection = ide_vcs::PushSelection {
        branch: Some("main".into()),
        revision: None,
        remote: "origin".into(),
        target: "main".into(),
        special_ref: false,
    };
    let error = repo.push_selected(&selection, None, Default::default(), &cancel, &|_| {}).unwrap_err();
    let Some(ide_core::error::ErrorData::PushRejected { divergence: Some(divergence), .. }) = error.data else {
        panic!("not a rejection with divergence: {error:?}");
    };
    assert_eq!(divergence.remote_commits, 1);

    // Someone pushes while the dialog is open: the lease from the dialog must refuse to overwrite it.
    let other = tmp.path().join("other");
    git(tmp.path(), &["clone", "-q", origin.to_str().unwrap(), other.to_str().unwrap()]);
    git(&other, &["config", "user.name", "O"]);
    git(&other, &["config", "user.email", "o@example.com"]);
    std::fs::write(other.join("b.txt"), "other\n").unwrap();
    git(&other, &["add", "."]);
    git(&other, &["commit", "-qm", "from someone else"]);
    git(&other, &["push", "-q"]);
    assert!(repo.force_push_rejected(&divergence, None, false, &cancel, &|_| {}).is_err());

    // After a fetch the new rejection shows both remote commits, and forcing it replaces them.
    git(&d, &["fetch", "-q"]);
    let error = repo.push_selected(&selection, None, Default::default(), &cancel, &|_| {}).unwrap_err();
    let Some(ide_core::error::ErrorData::PushRejected { divergence: Some(divergence), .. }) = error.data else {
        panic!("not a rejection with divergence: {error:?}");
    };
    assert_eq!(divergence.remote_commits, 2);
    repo.force_push_rejected(&divergence, None, false, &cancel, &|_| {}).unwrap();
    let remote = Command::new("git").current_dir(&d).args(["ls-remote", "origin", "main"]).output().unwrap();
    let local = Command::new("git").current_dir(&d).args(["rev-parse", "HEAD"]).output().unwrap();
    assert!(String::from_utf8_lossy(&remote.stdout).starts_with(String::from_utf8_lossy(&local.stdout).trim()));
}
