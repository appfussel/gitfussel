use super::blocking;
use crate::state::AppState;
use ide_core::{IdeError, IdeResult};
use ide_vcs::Repo;
use serde::Serialize;
use specta::Type;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::{AppHandle, Manager, State};

#[derive(Clone, Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RepoInfo {
    /// Key of the open repository in later commands: its root path.
    pub id: String,
    pub root: String,
    pub name: String,
    /// Whether git may run in this repository (see Restricted Mode).
    pub trusted: bool,
}

fn open(app: &AppHandle, path: &Path) -> IdeResult<RepoInfo> {
    let state = app.state::<AppState>();
    let repo = Repo::discover(path)?
        .ok_or_else(|| IdeError::not_found(format!("{} is not a Git repository", path.display())))?;
    let root = repo.root().to_string_lossy().into_owned();
    let trusted = state.settings().trusted_repos.contains(&root);
    repo.set_execution_allowed(trusted);
    repo.enable_log_index(&state.log_cache_dir());
    let name = repo.root().file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| root.clone());
    state.insert_repo(root.clone(), Arc::new(repo));
    state.update_settings(|s| s.add_recent(&root));
    Ok(RepoInfo { id: root.clone(), root, name, trusted })
}

#[tauri::command]
#[specta::specta]
pub async fn open_repo(app: AppHandle, path: String) -> IdeResult<RepoInfo> {
    blocking(move || open(&app, Path::new(&path))).await
}

/// Allows git to run in the repository and remembers the decision.
#[tauri::command]
#[specta::specta]
pub fn trust_repo(state: State<'_, AppState>, id: String) -> IdeResult<()> {
    state.repo(&id)?.set_execution_allowed(true);
    state.update_settings(|s| {
        if !s.trusted_repos.contains(&id) {
            s.trusted_repos.push(id.clone());
        }
    });
    Ok(())
}

/// Takes back the trust: Git stops running in the repository, and it asks again when opened.
#[tauri::command]
#[specta::specta]
pub fn untrust_repo(state: State<'_, AppState>, id: String) -> IdeResult<()> {
    state.repo(&id)?.set_execution_allowed(false);
    state.update_settings(|s| s.trusted_repos.retain(|r| r != &id));
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn close_repo(state: State<'_, AppState>, id: String) {
    state.remove_repo(&id);
}

#[tauri::command]
#[specta::specta]
pub async fn init_repo(app: AppHandle, path: String) -> IdeResult<RepoInfo> {
    blocking(move || {
        let path = PathBuf::from(path);
        std::fs::create_dir_all(&path)?;
        ide_vcs::init(&path)?;
        let mut info = open(&app, &path)?;
        trust_new(&app, &mut info);
        Ok(info)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn clone_repo(app: AppHandle, url: String, dest: String) -> IdeResult<RepoInfo> {
    let state = app.state::<AppState>();
    let cancel = state.begin_operation();
    let handle = app.clone();
    blocking(move || {
        let out = |line: String| crate::events::emit(&handle, crate::events::AppEvent::Output { line });
        ide_vcs::clone(&url, Path::new(&dest), None, false, &cancel, &out)?;
        let mut info = open(&handle, Path::new(&dest))?;
        trust_new(&handle, &mut info);
        Ok(info)
    })
    .await
}

/// A repository the user just created or cloned here needs no trust prompt.
fn trust_new(app: &AppHandle, info: &mut RepoInfo) {
    info.trusted = true;
    let state = app.state::<AppState>();
    if let Ok(repo) = state.repo(&info.id) {
        repo.set_execution_allowed(true);
    }
    state.update_settings(|s| {
        if !s.trusted_repos.contains(&info.id) {
            s.trusted_repos.push(info.id.clone());
        }
    });
}

#[tauri::command]
#[specta::specta]
pub fn cancel_operation(state: State<'_, AppState>) {
    state.cancel_operation();
}

#[derive(Clone, Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RepoHead {
    pub path: String,
    /// Current branch; `None` when detached or not readable.
    pub branch: Option<String>,
    /// Whether the folder still holds a repository.
    pub exists: bool,
}

/// Current branches of repositories that are not open, for the repository menu. Reads
/// in-process only, so no git runs in untrusted folders.
#[tauri::command]
#[specta::specta]
pub async fn repo_heads(paths: Vec<String>) -> IdeResult<Vec<RepoHead>> {
    blocking(move || {
        Ok(paths
            .into_iter()
            .map(|path| match Repo::discover(Path::new(&path)) {
                Ok(Some(repo)) => {
                    RepoHead { branch: repo.head().ok().and_then(|(branch, _)| branch), path, exists: true }
                }
                _ => RepoHead { path, branch: None, exists: false },
            })
            .collect())
    })
    .await
}
