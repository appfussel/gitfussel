use super::{utf8, with_repo};
use base64::Engine;
use ide_core::CancellationToken;
use ide_core::{IdeError, IdeResult};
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

/// Images larger than this are not shown in a diff.
const MAX_IMAGE_BYTES: usize = 32 * 1024 * 1024;

/// A picture file as a data URL: at `rev` (`:0` for the index), or on disk without one.
/// `None` when the file does not exist there.
#[tauri::command]
#[specta::specta]
pub async fn image_at(app: AppHandle, id: String, path: String, rev: Option<String>) -> IdeResult<Option<String>> {
    let Some(mime) = image_mime(&path) else {
        return Err(IdeError::invalid(format!("{path} is not a picture")));
    };
    with_repo(&app, &id, move |r| image_data(r, &path, rev.as_deref(), mime)).await
}

/// A picture of `repo` at `rev`, or on disk without one, as a data URL.
pub(crate) fn image_data(repo: &ide_vcs::Repo, path: &str, rev: Option<&str>, mime: &str) -> IdeResult<Option<String>> {
    let full = repo.root().join(path);
    let bytes = match rev {
        Some(rev) => repo.file_bytes_at(&full, Some(rev))?,
        None => match std::fs::read(&full) {
            Ok(bytes) => Some(bytes),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(e.into()),
        },
    };
    let Some(bytes) = bytes else { return Ok(None) };
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err(IdeError::invalid("the picture is larger than 32 MB"));
    }
    Ok(Some(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))))
}

/// The MIME type of a picture the web view can show, by the file's extension.
pub(crate) fn image_mime(path: &str) -> Option<&'static str> {
    let ext = Path::new(path).extension()?.to_str()?.to_ascii_lowercase();
    Some(match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "bmp" => "image/bmp",
        "ico" => "image/x-icon",
        "svg" => "image/svg+xml",
        _ => return None,
    })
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
