//! The log's content filter: commits whose changes add or remove a text (`-S`) or touch lines matching a regex (`-G`).

use ide_vcs::*;
use std::path::Path;
use std::process::Command;

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").current_dir(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

fn commit(dir: &Path, file: &str, text: &str, message: &str) {
    std::fs::write(dir.join(file), text).unwrap();
    git(dir, &["add", "."]);
    git(dir, &["commit", "-q", "-m", message]);
}

#[test]
fn finds_commits_by_their_changes() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = dunce::canonicalize(tmp.path()).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    for (key, value) in [("user.name", "Test"), ("user.email", "test@example.com"), ("commit.gpgsign", "false")] {
        git(&dir, &["config", key, value]);
    }
    commit(&dir, "a.txt", "hello\n", "start");
    std::fs::write(dir.join("c.txt"), "a needle too\n").unwrap();
    commit(&dir, "a.txt", "hello\nlet Needle = 1;\n", "add it");
    commit(&dir, "b.txt", "unrelated\n", "other file");
    commit(&dir, "a.txt", "hello\nlet Needle = 2;\n", "change the value");
    commit(&dir, "a.txt", "hello\n", "remove it");

    let repo = Repo::discover(&dir).unwrap().unwrap();
    repo.set_execution_allowed(true);
    let messages = |q: LogQuery| -> Vec<String> {
        repo.log(&LogQuery { branch: Some("main".into()), limit: 50, ..q })
            .unwrap()
            .into_iter()
            .map(|c| c.summary)
            .collect()
    };

    // `-S` counts occurrences: changing the value keeps one "Needle", so that commit is left out.
    assert_eq!(messages(LogQuery { content: Some("needle".into()), ..Default::default() }), ["remove it", "add it"]);
    // With match case only the lowercase "needle" in c.txt counts.
    assert_eq!(
        messages(LogQuery { content: Some("needle".into()), text_match_case: true, ..Default::default() }),
        ["add it"]
    );
    assert_eq!(
        messages(LogQuery { content: Some("Needle = [0-9]+".into()), text_regex: true, ..Default::default() }),
        ["remove it", "change the value", "add it"]
    );
    // Together with the message filter, both have to match.
    assert_eq!(
        messages(LogQuery { content: Some("Needle".into()), text: Some("add".into()), ..Default::default() }),
        ["add it"]
    );

    // The details of a found commit point at the files the text is in.
    let found = repo
        .log(&LogQuery { branch: Some("main".into()), content: Some("needle".into()), limit: 50, ..Default::default() })
        .unwrap();
    let added = found.iter().find(|c| c.summary == "add it").unwrap();
    let query = LogQuery { content: Some("needle".into()), ..Default::default() };
    assert_eq!(repo.content_files(&added.id, &query).unwrap(), ["a.txt", "c.txt"]);
    assert_eq!(repo.content_files(&added.id, &LogQuery { text_match_case: true, ..query.clone() }).unwrap(), ["c.txt"]);
    assert!(repo.content_files(&added.id, &LogQuery::default()).unwrap().is_empty());
}
