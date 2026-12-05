use super::{abs, with_repo};
use ide_core::IdeResult;
use ide_vcs::{Stash, StashApplyResult};
use tauri::AppHandle;

#[tauri::command]
#[specta::specta]
pub async fn stashes(app: AppHandle, id: String) -> IdeResult<Vec<Stash>> {
    with_repo(&app, &id, |r| r.stashes()).await
}

#[tauri::command]
#[specta::specta]
pub async fn stash_push(
    app: AppHandle,
    id: String,
    message: Option<String>,
    include_untracked: bool,
    keep_index: bool,
    paths: Vec<String>,
) -> IdeResult<()> {
    with_repo(&app, &id, move |r| r.stash_push(message.as_deref(), include_untracked, keep_index, &abs(r, &paths))).await
}

/// Applies a stash, or pops it with `pop`.
#[tauri::command]
#[specta::specta]
pub async fn stash_apply(
    app: AppHandle,
    id: String,
    stash: Stash,
    pop: bool,
    reinstate_index: bool,
) -> IdeResult<StashApplyResult> {
    with_repo(&app, &id, move |r| r.unstash_selected(&stash, pop, reinstate_index, None)).await
}

#[tauri::command]
#[specta::specta]
pub async fn stash_drop(app: AppHandle, id: String, stash: Stash) -> IdeResult<()> {
    with_repo(&app, &id, move |r| r.drop_selected_stash(&stash).map(|_| ())).await
}
