//! The submodule list with its state, and updating single submodules.

use ide_core::CancellationToken;
use ide_vcs::Repo;
use std::path::Path;
use std::process::Command;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .current_dir(dir)
        .args(["-c", "protocol.file.allow=always", "-c", "core.autocrlf=false"])
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

fn init(dir: &Path) {
    std::fs::create_dir(dir).unwrap();
    git(dir, &["init", "-qb", "main"]);
    for (key, value) in [("user.name", "Test"), ("user.email", "test@example.com"), ("commit.gpgsign", "false")] {
        git(dir, &["config", key, value]);
    }
}

fn commit(dir: &Path, file: &str, text: &str) -> String {
    std::fs::write(dir.join(file), text).unwrap();
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-qm", file]);
    git(dir, &["rev-parse", "HEAD"])
}

fn open(dir: &Path) -> Repo {
    let repo = Repo::discover(dir).unwrap().unwrap();
    repo.set_execution_allowed(true);
    repo
}

#[test]
fn lists_and_updates_submodules() {
    // Local submodule clones need file:// allowed, for the git the library runs too.
    unsafe { std::env::set_var("GIT_CONFIG_PARAMETERS", "'protocol.file.allow=always'") };
    let tmp = tempfile::tempdir().unwrap();
    let root = dunce::canonicalize(tmp.path()).unwrap();
    let library = root.join("library");
    init(&library);
    let first = commit(&library, "lib.txt", "one\n");
    let app = root.join("app");
    init(&app);
    commit(&app, "app.txt", "app\n");
    let repo = open(&app);
    let cancel = CancellationToken::new();
    assert!(repo.add_submodule(library.to_str().unwrap(), "../outside", None, &cancel, &|_| {}).is_err());
    assert!(repo.submodules().unwrap().is_empty());
    repo.add_submodule(library.to_str().unwrap(), "modules/library/", Some("main"), &cancel, &|_| {}).unwrap();
    git(&app, &["commit", "-qm", "add library"]);

    let list = repo.submodules().unwrap();
    assert_eq!(list.len(), 1);
    let module = &list[0];
    assert_eq!(module.path, "modules/library");
    assert_eq!(module.branch.as_deref(), Some("main"));
    assert_eq!(module.recorded, first);
    assert_eq!(module.current.as_deref(), Some(first.as_str()));
    assert_eq!(module.changes, 0);

    // Edits inside the checkout are counted.
    std::fs::write(app.join("modules/library/lib.txt"), "edited\n").unwrap();
    assert_eq!(repo.submodules().unwrap()[0].changes, 1);
    git(&app.join("modules/library"), &["checkout", "-q", "--", "lib.txt"]);

    // `remote` moves it to the tip of its branch, ahead of what the repository records.
    let second = commit(&library, "lib.txt", "two\n");
    repo.update_submodules(&["modules/library".into()], true, &cancel, &|_| {}).unwrap();
    let module = &repo.submodules().unwrap()[0];
    assert_eq!(module.recorded, first);
    assert_eq!(module.current.as_deref(), Some(second.as_str()));
    // Without it, back to the recorded commit.
    repo.update_submodules(&["modules/library".into()], false, &cancel, &|_| {}).unwrap();
    assert_eq!(repo.submodules().unwrap()[0].current.as_deref(), Some(first.as_str()));
    assert!(repo.update_submodules(&["app.txt".into()], false, &cancel, &|_| {}).is_err());

    // A fresh clone lists it as not initialized until it is updated.
    let clone = root.join("clone");
    git(&root, &["clone", "-q", app.to_str().unwrap(), clone.to_str().unwrap()]);
    let cloned = open(&clone);
    assert_eq!(cloned.submodules().unwrap()[0].current, None);
    cloned.update_submodules(&["modules/library".into()], false, &cancel, &|_| {}).unwrap();
    assert_eq!(cloned.submodules().unwrap()[0].current.as_deref(), Some(first.as_str()));
}
