use super::{operation, with_repo};
use ide_core::IdeResult;
use ide_vcs::Submodule;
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
