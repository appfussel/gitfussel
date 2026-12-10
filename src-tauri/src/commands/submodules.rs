use super::read::{image_data, image_mime, read_text};
use super::{operation, utf8, with_repo};
use ide_core::{IdeError, IdeResult};
use ide_vcs::{Submodule, SubmoduleChange, UnpushedPointer};
use tauri::AppHandle;

#[tauri::command]
#[specta::specta]
pub async fn submodules(app: AppHandle, id: String) -> IdeResult<Vec<Submodule>> {
    with_repo(&app, &id, |r| r.submodules()).await
}

/// Checks out the recorded commits of `paths` (initializing them), or with `remote` the tips of their branches.
#[tauri::command]
#[specta::specta]
pub async fn update_submodules(app: AppHandle, id: String, paths: Vec<String>, remote: bool) -> IdeResult<()> {
    operation(&app, &id, move |r, cancel, out| r.update_submodules(&paths, remote, cancel, out)).await
}

/// Copies the URLs in `.gitmodules` to the submodules' configs.
#[tauri::command]
#[specta::specta]
pub async fn sync_submodules(app: AppHandle, id: String) -> IdeResult<()> {
    operation(&app, &id, |r, cancel, out| r.sync_submodules(cancel, out)).await
}

/// Clones `url` into `path` and stages it as a submodule.
#[tauri::command]
#[specta::specta]
pub async fn add_submodule(
    app: AppHandle,
    id: String,
    url: String,
    path: String,
    branch: Option<String>,
) -> IdeResult<()> {
    operation(&app, &id, move |r, cancel, out| r.add_submodule(&url, &path, branch.as_deref(), cancel, out)).await
}

/// What changed in the submodule at `path`: its commits since HEAD and the files changed inside.
#[tauri::command]
#[specta::specta]
pub async fn submodule_change(app: AppHandle, id: String, path: String) -> IdeResult<SubmoduleChange> {
    with_repo(&app, &id, move |r| r.submodule_change(&path)).await
}

/// Submodule pointers between `from` and `to` whose commits are not on the submodules' remotes.
#[tauri::command]
#[specta::specta]
pub async fn unpushed_pointers(
    app: AppHandle,
    id: String,
    from: Option<String>,
    to: String,
) -> IdeResult<Vec<UnpushedPointer>> {
    with_repo(&app, &id, move |r| r.unpushed_pointers(from.as_deref(), &to)).await
}

/// Text of `file` inside the submodule at `submodule`: at `rev`, or on disk without one.
#[tauri::command]
#[specta::specta]
pub async fn submodule_file(
    app: AppHandle,
    id: String,
    submodule: String,
    file: String,
    rev: Option<String>,
) -> IdeResult<Option<String>> {
    inside(&file)?;
    with_repo(&app, &id, move |r| {
        let child = r.submodule_repo(&submodule)?;
        let full = child.root().join(&file);
        match rev {
            Some(rev) => child.file_at(&full, Some(&rev), utf8()),
            None => read_text(&full),
        }
    })
    .await
}

/// A picture inside the submodule at `submodule` as a data URL, like `image_at`.
#[tauri::command]
#[specta::specta]
pub async fn submodule_image(
    app: AppHandle,
    id: String,
    submodule: String,
    file: String,
    rev: Option<String>,
) -> IdeResult<Option<String>> {
    let Some(mime) = image_mime(&file) else {
        return Err(IdeError::invalid(format!("{file} is not a picture")));
    };
    inside(&file)?;
    with_repo(&app, &id, move |r| image_data(&r.submodule_repo(&submodule)?, &file, rev.as_deref(), mime)).await
}

/// Refuses a path that leaves the submodule.
fn inside(file: &str) -> IdeResult<()> {
    let path = std::path::Path::new(file);
    if path.components().all(|part| matches!(part, std::path::Component::Normal(_))) {
        Ok(())
    } else {
        Err(IdeError::invalid(format!("{file} is not a path inside the submodule")))
    }
}
