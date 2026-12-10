use super::{operation, with_repo};
use ide_core::{IdeError, IdeResult};
use ide_vcs::{ConfigScope, ObjectStats};
use tauri::AppHandle;

/// Config keys the project settings may change; others could make Git run programs.
const EDITABLE_KEYS: &[&str] = &["user.name", "user.email", "user.signingkey", "commit.gpgsign", "gpg.format"];

/// Values of `keys` in one config scope, in the same order; `None` where it sets none.
#[tauri::command]
#[specta::specta]
pub async fn config_values_in(
    app: AppHandle,
    id: String,
    keys: Vec<String>,
    scope: ConfigScope,
) -> IdeResult<Vec<Option<String>>> {
    with_repo(&app, &id, move |r| keys.iter().map(|k| r.config_get_in(k, scope)).collect()).await
}

/// Sets a value in the repository's own config; an empty value removes it.
#[tauri::command]
#[specta::specta]
pub async fn set_local_config(app: AppHandle, id: String, key: String, value: String) -> IdeResult<()> {
    if !EDITABLE_KEYS.contains(&key.as_str()) {
        return Err(IdeError::invalid(format!("{key} cannot be changed here")));
    }
    with_repo(&app, &id, move |r| r.config_set_local(&key, Some(&value))).await
}

#[tauri::command]
#[specta::specta]
pub async fn object_stats(app: AppHandle, id: String) -> IdeResult<ObjectStats> {
    with_repo(&app, &id, |r| r.object_stats()).await
}

#[tauri::command]
#[specta::specta]
pub async fn gc(app: AppHandle, id: String) -> IdeResult<()> {
    operation(&app, &id, |r, cancel, out| r.gc(cancel, out)).await
}

#[tauri::command]
#[specta::specta]
pub async fn prune(app: AppHandle, id: String) -> IdeResult<()> {
    operation(&app, &id, |r, cancel, out| r.prune(cancel, out)).await
}

#[tauri::command]
#[specta::specta]
pub async fn background_maintenance(app: AppHandle, id: String) -> IdeResult<bool> {
    with_repo(&app, &id, |r| r.background_maintenance()).await
}

#[tauri::command]
#[specta::specta]
pub async fn set_background_maintenance(app: AppHandle, id: String, on: bool) -> IdeResult<()> {
    operation(&app, &id, move |r, cancel, out| r.set_background_maintenance(on, cancel, out)).await
}
