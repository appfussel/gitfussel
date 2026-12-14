use super::{operation, with_repo};
use ide_core::{CancellationToken, IdeResult};
use ide_vcs::{DeletedTag, HeadChange, MergeOptions, MergeOutcome, RebaseEntry, RebaseOptions, RemoteTag, ResetMode};
use std::path::PathBuf;
use tauri::AppHandle;

/// Merges `branch` into the current branch. With `smart`, local changes in the way are
/// saved and restored around the merge.
#[tauri::command]
#[specta::specta]
pub async fn merge(
    app: AppHandle,
    id: String,
    branch: String,
    options: MergeOptions,
    smart: bool,
) -> IdeResult<MergeOutcome> {
    with_repo(&app, &id, move |r| r.merge_attempt(&[branch], &options, smart)).await
}

#[tauri::command]
#[specta::specta]
pub async fn rebase(app: AppHandle, id: String, upstream: Option<String>, options: RebaseOptions) -> IdeResult<()> {
    with_repo(&app, &id, move |r| r.rebase_with(upstream.as_deref(), &options)).await
}

/// Rewrites `base..HEAD` following `entries`, oldest first.
#[tauri::command]
#[specta::specta]
pub async fn interactive_rebase(
    app: AppHandle,
    id: String,
    base: Option<String>,
    entries: Vec<RebaseEntry>,
) -> IdeResult<()> {
    operation(&app, &id, move |r, cancel, out| r.interactive_rebase(base.as_deref(), &entries, cancel, out)).await
}

#[tauri::command]
#[specta::specta]
pub async fn cherry_pick(app: AppHandle, id: String, commits: Vec<String>) -> IdeResult<()> {
    operation(&app, &id, move |r, cancel, out| r.cherry_pick(&commits, cancel, out)).await
}

#[tauri::command]
#[specta::specta]
pub async fn revert(app: AppHandle, id: String, commits: Vec<String>) -> IdeResult<()> {
    operation(&app, &id, move |r, cancel, out| r.revert(&commits, cancel, out)).await
}

/// Continues the merge, rebase, cherry-pick or revert in progress.
#[tauri::command]
#[specta::specta]
pub async fn continue_operation(app: AppHandle, id: String) -> IdeResult<()> {
    operation(&app, &id, |r, cancel, out| r.continue_operation(cancel, out)).await
}

#[tauri::command]
#[specta::specta]
pub async fn abort_operation(app: AppHandle, id: String) -> IdeResult<()> {
    operation(&app, &id, |r, cancel, out| r.abort_operation(cancel, out)).await
}

/// Leaves a rebase that cannot be aborted and checks out where it started.
#[tauri::command]
#[specta::specta]
pub async fn force_abort_rebase(app: AppHandle, id: String) -> IdeResult<()> {
    operation(&app, &id, |r, cancel, out| r.force_abort_rebase(cancel, out)).await
}

#[tauri::command]
#[specta::specta]
pub async fn skip_operation(app: AppHandle, id: String) -> IdeResult<()> {
    operation(&app, &id, |r, cancel, out| r.skip_operation(cancel, out)).await
}

#[tauri::command]
#[specta::specta]
pub async fn reset(app: AppHandle, id: String, commit: String, mode: ResetMode) -> IdeResult<()> {
    operation(&app, &id, move |r, cancel, out| r.reset(&commit, mode, cancel, out)).await
}

#[tauri::command]
#[specta::specta]
pub async fn reword(app: AppHandle, id: String, commit: String, message: String) -> IdeResult<HeadChange> {
    with_repo(&app, &id, move |r| r.reword(&commit, &message)).await
}

/// Undoes the latest commit, keeping its changes in the working tree.
#[tauri::command]
#[specta::specta]
pub async fn undo_commit(app: AppHandle, id: String, commit: String) -> IdeResult<String> {
    with_repo(&app, &id, move |r| r.undo_commit(&commit)).await
}

#[tauri::command]
#[specta::specta]
pub async fn create_tag(
    app: AppHandle,
    id: String,
    name: String,
    commit: String,
    message: Option<String>,
) -> IdeResult<()> {
    with_repo(&app, &id, move |r| r.create_tag(&name, &commit, message.as_deref(), false)).await
}

#[tauri::command]
#[specta::specta]
pub async fn delete_tag(app: AppHandle, id: String, name: String) -> IdeResult<DeletedTag> {
    with_repo(&app, &id, move |r| r.delete_tag(&name)).await
}

#[tauri::command]
#[specta::specta]
pub async fn remote_tags(app: AppHandle, id: String, remote: String) -> IdeResult<Vec<RemoteTag>> {
    with_repo(&app, &id, move |r| r.remote_tags(&remote, &CancellationToken::new())).await
}

#[tauri::command]
#[specta::specta]
pub async fn delete_tag_on_remotes(app: AppHandle, id: String, deleted: DeletedTag) -> IdeResult<()> {
    operation(&app, &id, move |r, cancel, out| r.delete_tag_on_remotes(&deleted, cancel, out)).await
}

/// Returns the tag as the remote now has it. With `force` it replaces a tag that points elsewhere there.
#[tauri::command]
#[specta::specta]
pub async fn push_tag(app: AppHandle, id: String, name: String, remote: String, force: bool) -> IdeResult<RemoteTag> {
    operation(&app, &id, move |r, cancel, out| {
        if force {
            r.force_push_tag(&name, &remote, cancel, out)?;
        } else {
            r.push_tag(&name, &remote, cancel, out)?;
        }
        r.local_tag(&name)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn add_worktree(
    app: AppHandle,
    id: String,
    path: String,
    commitish: String,
    new_branch: Option<String>,
) -> IdeResult<()> {
    with_repo(&app, &id, move |r| r.add_worktree(&PathBuf::from(path), &commitish, new_branch.as_deref())).await
}

#[tauri::command]
#[specta::specta]
pub async fn remove_worktree(app: AppHandle, id: String, path: String, force: bool) -> IdeResult<()> {
    with_repo(&app, &id, move |r| r.remove_worktree(&PathBuf::from(path), force)).await
}
