use super::read::read_text;
use super::{abs, utf8, with_repo};
use crate::state::AppState;
use ide_core::{IdeError, IdeResult};
use ide_vcs::{CommitOptions, LineHunk};
use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Manager, State};

#[tauri::command]
#[specta::specta]
pub async fn stage(app: AppHandle, id: String, paths: Vec<String>) -> IdeResult<()> {
    with_repo(&app, &id, move |r| r.stage(&abs(r, &paths))).await
}

#[tauri::command]
#[specta::specta]
pub async fn unstage(app: AppHandle, id: String, paths: Vec<String>) -> IdeResult<()> {
    with_repo(&app, &id, move |r| r.unstage(&abs(r, &paths))).await
}

/// Rolls back local changes, deleting unversioned files.
#[tauri::command]
#[specta::specta]
pub async fn discard(app: AppHandle, id: String, paths: Vec<String>) -> IdeResult<()> {
    with_repo(&app, &id, move |r| r.discard(&abs(r, &paths))).await
}

/// A file's text in HEAD and on disk with the hunks between them, read together so they match.
#[derive(Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LocalChanges {
    pub head: Option<String>,
    pub current: Option<String>,
    /// Hunks of `current` against HEAD, as partial commits expect them.
    pub hunks: Vec<LineHunk>,
}

/// Local changes of a file against HEAD (`old_path` for a staged rename).
#[tauri::command]
#[specta::specta]
pub async fn local_changes(
    app: AppHandle,
    id: String,
    path: String,
    old_path: Option<String>,
) -> IdeResult<LocalChanges> {
    with_repo(&app, &id, move |r| {
        let file = r.root().join(&path);
        let current = read_text(&file)?;
        let head = r.file_at(&r.root().join(old_path.as_deref().unwrap_or(&path)), Some("HEAD"), utf8())?;
        let hunks = match &current {
            Some(text) => r.line_hunks(&file, text, false, utf8())?,
            None => Vec::new(),
        };
        Ok(LocalChanges { head, current, hunks })
    })
    .await
}

/// Adds ignore patterns to the root `.gitignore`, or with `local` to `info/exclude`, which only
/// this clone reads. Patterns already in the file are left out; returns the file written.
#[tauri::command]
#[specta::specta]
pub async fn add_to_ignore(app: AppHandle, id: String, patterns: Vec<String>, local: bool) -> IdeResult<String> {
    with_repo(&app, &id, move |r| {
        let file = if local { r.metadata_dirs()?[1].join("info").join("exclude") } else { r.root().join(".gitignore") };
        let mut text = read_text(&file)?.unwrap_or_default();
        let known: Vec<String> = text.lines().map(|l| l.trim().to_owned()).collect();
        let new: Vec<&str> =
            patterns.iter().map(|p| p.trim()).filter(|p| !p.is_empty() && !known.iter().any(|k| k == p)).collect();
        if !new.is_empty() {
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
            for p in new {
                text.push_str(p);
                text.push('\n');
            }
            if let Some(dir) = file.parent() {
                std::fs::create_dir_all(dir)?;
            }
            std::fs::write(&file, text)?;
        }
        Ok(file.to_string_lossy().into_owned())
    })
    .await
}

/// Replaces a file's content, but only while it still holds `expected` (rolling back a change).
#[tauri::command]
#[specta::specta]
pub async fn write_worktree_file(
    app: AppHandle,
    id: String,
    path: String,
    expected: String,
    text: String,
) -> IdeResult<()> {
    with_repo(&app, &id, move |r| {
        let file = r.root().join(&path);
        let bytes = std::fs::read(&file)?;
        if std::str::from_utf8(&bytes).ok() != Some(expected.as_str()) {
            return Err(IdeError::invalid(format!("{path} changed on disk; review its changes again")));
        }
        std::fs::write(&file, text)?;
        Ok(())
    })
    .await
}

/// Commits the index and returns the new commit id.
#[tauri::command]
#[specta::specta]
pub async fn commit(app: AppHandle, id: String, message: String, options: CommitOptions) -> IdeResult<String> {
    let handle = app.clone();
    let recorded = message.clone();
    let commit = with_repo(&app, &id, move |r| r.commit_with(&message, &options, &|_| Ok(utf8()))).await?;
    handle.state::<AppState>().update_settings(|s| s.add_commit_message(&recorded));
    Ok(commit)
}

/// Recent commit messages, newest first.
#[tauri::command]
#[specta::specta]
pub fn commit_messages(state: State<'_, AppState>) -> Vec<String> {
    state.settings().commit_messages
}
