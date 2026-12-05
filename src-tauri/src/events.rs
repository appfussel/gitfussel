use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Emitter};

pub const APP_EVENT: &str = "app-event";

#[derive(Clone, Debug, Serialize, Type)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum AppEvent {
    /// A line of progress output from a running git operation.
    Output { line: String },
    /// git or ssh asks for a user name, password or passphrase.
    Askpass { id: u32, prompt: String, secret: bool },
    /// A git child process finished.
    GitCommand { id: u64, success: bool, stderr: String },
}

pub fn emit(app: &AppHandle, event: AppEvent) {
    if let Err(e) = app.emit(APP_EVENT, &event) {
        tracing::warn!("failed to emit event: {e}");
    }
}
