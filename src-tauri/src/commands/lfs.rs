use super::{operation, with_repo};
use ide_core::{CancellationToken, IdeResult};
use ide_vcs::LfsOverview;
use tauri::AppHandle;

#[tauri::command]
#[specta::specta]
pub async fn lfs_overview(app: AppHandle, id: String) -> IdeResult<LfsOverview> {
    with_repo(&app, &id, |r| r.lfs_overview(&CancellationToken::new())).await
}

#[tauri::command]
#[specta::specta]
pub async fn lfs_track(app: AppHandle, id: String, patterns: Vec<String>) -> IdeResult<()> {
    operation(&app, &id, move |r, cancel, out| r.lfs_track(&patterns, cancel, out)).await
}

#[tauri::command]
#[specta::specta]
pub async fn lfs_untrack(app: AppHandle, id: String, patterns: Vec<String>) -> IdeResult<()> {
    with_repo(&app, &id, move |r| r.lfs_untrack(&patterns)).await
}

/// Downloads the LFS content of the checked-out commit in place of the pointer files.
#[tauri::command]
#[specta::specta]
pub async fn pull_lfs(app: AppHandle, id: String) -> IdeResult<()> {
    operation(&app, &id, |r, cancel, out| r.pull_lfs(cancel, out)).await
}
