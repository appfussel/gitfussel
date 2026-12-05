use super::{utf8, with_repo};
use ide_core::CancellationToken;
use ide_core::IdeResult;
use ide_vcs::{BranchInfo, ChangedFile, Commit, FileStatus, LogDetails, LogQuery, ReflogEntry, Remote, Worktree};
use std::path::Path;
use tauri::AppHandle;

#[tauri::command]
#[specta::specta]
pub async fn status(app: AppHandle, id: String) -> IdeResult<Vec<FileStatus>> {
    with_repo(&app, &id, |r| r.status()).await
}

/// Ignored files and folders of the working tree.
#[tauri::command]
#[specta::specta]
pub async fn ignored_files(app: AppHandle, id: String) -> IdeResult<Vec<FileStatus>> {
    with_repo(&app, &id, |r| r.ignored_files()).await
}

#[tauri::command]
#[specta::specta]
pub async fn branch_info(app: AppHandle, id: String) -> IdeResult<BranchInfo> {
    with_repo(&app, &id, |r| r.branch_info()).await
}

#[tauri::command]
#[specta::specta]
pub async fn log(app: AppHandle, id: String, query: LogQuery) -> IdeResult<Vec<Commit>> {
    with_repo(&app, &id, move |r| r.log(&query)).await
}

#[tauri::command]
#[specta::specta]
pub async fn log_details(app: AppHandle, id: String, revision: String) -> IdeResult<LogDetails> {
    with_repo(&app, &id, move |r| r.log_details(&revision)).await
}

/// Files of `commit` that the log's content filter in `query` matches.
#[tauri::command]
#[specta::specta]
pub async fn content_files(app: AppHandle, id: String, commit: String, query: LogQuery) -> IdeResult<Vec<String>> {
    with_repo(&app, &id, move |r| r.content_files(&commit, &query)).await
}

#[tauri::command]
#[specta::specta]
pub async fn reflog(app: AppHandle, id: String, reference: Option<String>, limit: u32) -> IdeResult<Vec<ReflogEntry>> {
    with_repo(&app, &id, move |r| r.reflog(reference.as_deref(), limit as usize, &CancellationToken::new())).await
}

#[tauri::command]
#[specta::specta]
pub async fn log_users(app: AppHandle, id: String) -> IdeResult<Vec<String>> {
    with_repo(&app, &id, |r| r.log_users()).await
}

/// A git config value from all scopes, e.g. `user.email`; `None` when unset.
#[tauri::command]
#[specta::specta]
pub async fn config_value(app: AppHandle, id: String, key: String) -> IdeResult<Option<String>> {
    with_repo(&app, &id, move |r| r.config_get(&key)).await
}

#[tauri::command]
#[specta::specta]
pub async fn commit_files(app: AppHandle, id: String, commit: String) -> IdeResult<Vec<ChangedFile>> {
    with_repo(&app, &id, move |r| r.commit_files(&commit)).await
}

/// Files changed between two revisions.
#[tauri::command]
#[specta::specta]
pub async fn diff_revisions(app: AppHandle, id: String, from: String, to: String) -> IdeResult<Vec<ChangedFile>> {
    with_repo(&app, &id, move |r| r.diff_revisions(&from, &to)).await
}

#[tauri::command]
#[specta::specta]
pub async fn diff_with_worktree(app: AppHandle, id: String, rev: String) -> IdeResult<Vec<ChangedFile>> {
    with_repo(&app, &id, move |r| r.diff_with_worktree(&rev)).await
}

/// Text of a repository-relative file at `rev` (default HEAD, `:0` for the index).
#[tauri::command]
#[specta::specta]
pub async fn file_at(app: AppHandle, id: String, path: String, rev: Option<String>) -> IdeResult<Option<String>> {
    with_repo(&app, &id, move |r| r.file_at(&r.root().join(&path), rev.as_deref(), utf8())).await
}

/// Text of a repository-relative file on disk; `None` when it does not exist.
#[tauri::command]
#[specta::specta]
pub async fn worktree_file(app: AppHandle, id: String, path: String) -> IdeResult<Option<String>> {
    with_repo(&app, &id, move |r| read_text(&r.root().join(&path))).await
}

pub(crate) fn read_text(path: &Path) -> IdeResult<Option<String>> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(String::from_utf8_lossy(&bytes).into_owned())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

#[tauri::command]
#[specta::specta]
pub async fn branches(app: AppHandle, id: String) -> IdeResult<Vec<ide_vcs::Branch>> {
    with_repo(&app, &id, |r| r.branches()).await
}

#[tauri::command]
#[specta::specta]
pub async fn remotes(app: AppHandle, id: String) -> IdeResult<Vec<Remote>> {
    with_repo(&app, &id, |r| r.remotes()).await
}

#[tauri::command]
#[specta::specta]
pub async fn tags(app: AppHandle, id: String) -> IdeResult<Vec<String>> {
    with_repo(&app, &id, |r| r.tags()).await
}

#[tauri::command]
#[specta::specta]
pub async fn worktrees(app: AppHandle, id: String) -> IdeResult<Vec<Worktree>> {
    with_repo(&app, &id, |r| r.worktrees()).await
}
