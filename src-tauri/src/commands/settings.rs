use super::blocking;
use crate::settings::Settings;
use crate::state::AppState;
use base64::Engine;
use ide_core::{IdeError, IdeResult};
use tauri::{AppHandle, Manager, State};

#[tauri::command]
#[specta::specta]
pub fn get_settings(state: State<'_, AppState>) -> Settings {
    state.settings()
}

#[tauri::command]
#[specta::specta]
pub fn save_settings(state: State<'_, AppState>, settings: Settings) {
    ide_vcs::set_default_git_executable(settings.git_executable().as_deref());
    state.update_settings(|s| *s = settings);
}

/// Version of the configured git, e.g. `2.47.1`.
#[tauri::command]
#[specta::specta]
pub async fn git_version(state: State<'_, AppState>) -> IdeResult<String> {
    let git = state.settings().git_executable();
    let version = blocking(move || ide_vcs::git_version(git.as_deref())).await?;
    // ide-vcs returns the whole `git --version` line.
    Ok(version.strip_prefix("git version ").unwrap_or(&version).to_string())
}

const MAX_IMAGE_BYTES: u64 = 1024 * 1024;

/// A PNG, JPEG or SVG file as a data URL, for a repository's avatar.
#[tauri::command]
#[specta::specta]
pub async fn read_image(path: String) -> IdeResult<String> {
    blocking(move || {
        let path = std::path::PathBuf::from(path);
        let mime = match path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
            Some("png") => "image/png",
            Some("jpg" | "jpeg") => "image/jpeg",
            Some("svg") => "image/svg+xml",
            _ => return Err(IdeError::invalid("pick a PNG, JPEG or SVG file")),
        };
        let size = std::fs::metadata(&path).map_err(|e| IdeError::invalid(e.to_string()))?.len();
        if size > MAX_IMAGE_BYTES {
            return Err(IdeError::invalid("the picture is larger than 1 MB"));
        }
        let bytes = std::fs::read(&path).map_err(|e| IdeError::invalid(e.to_string()))?;
        Ok(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
    })
    .await
}

/// Writes an error of the UI to the log file, next to the backend's own.
#[tauri::command]
#[specta::specta]
pub fn log_error(message: String) {
    tracing::error!(target: "frontend", "{message}");
}

/// Whether the UI should report its calls and a heartbeat (see `trace_frontend`).
#[tauri::command]
#[specta::specta]
pub fn trace_enabled() -> bool {
    crate::trace::on()
}

/// A line of the UI's trace: its heartbeat with the calls since the last one, or a step of the start.
#[tauri::command]
#[specta::specta]
pub fn trace_frontend(line: String) {
    tracing::info!(target: "frontend", "{line}");
}

/// The folder with the log files, for "Show Log Folder".
#[tauri::command]
#[specta::specta]
pub fn log_folder(app: AppHandle) -> IdeResult<String> {
    let dir = app.path().app_log_dir().map_err(|e| IdeError::invalid(e.to_string()))?;
    Ok(dir.to_string_lossy().into_owned())
}
