use super::{operation, with_repo};
use ide_core::{CancellationToken, IdeResult};
use ide_vcs::{BisectMark, BisectState};
use tauri::AppHandle;

#[tauri::command]
#[specta::specta]
pub async fn bisect_state(app: AppHandle, id: String) -> IdeResult<Option<BisectState>> {
    with_repo(&app, &id, |r| r.bisect_state(&CancellationToken::new())).await
}

/// Starts a bisect between a bad commit and good ones.
#[tauri::command]
#[specta::specta]
pub async fn bisect_start(app: AppHandle, id: String, bad: Option<String>, good: Vec<String>) -> IdeResult<()> {
    operation(&app, &id, move |r, cancel, out| r.bisect_start(bad.as_deref(), &good, cancel, out)).await
}

/// Marks a commit (HEAD when `None`) good, bad or skipped; starts a bisect when none runs.
#[tauri::command]
#[specta::specta]
pub async fn bisect_mark(app: AppHandle, id: String, mark: BisectMark, commit: Option<String>) -> IdeResult<()> {
    operation(&app, &id, move |r, cancel, out| r.bisect_mark(mark, commit.as_deref(), cancel, out)).await
}

#[tauri::command]
#[specta::specta]
pub async fn bisect_reset(app: AppHandle, id: String) -> IdeResult<()> {
    operation(&app, &id, |r, cancel, out| r.bisect_reset(cancel, out)).await
}
