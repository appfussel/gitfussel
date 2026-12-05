use super::blocking;
use crate::state::AppState;
use ide_core::{IdeError, IdeResult};
use std::process::Command;
use tauri::{AppHandle, Manager};
use tauri_plugin_opener::OpenerExt;

/// Opens a file with the editor from the settings, or with the system's default app.
#[tauri::command]
#[specta::specta]
pub async fn open_in_editor(app: AppHandle, path: String) -> IdeResult<()> {
    let editor = app.state::<AppState>().settings().editor;
    let mut words = editor.split_whitespace();
    let Some(program) = words.next() else {
        return app.opener().open_path(path, None::<&str>).map_err(|e| IdeError::invalid(e.to_string()));
    };
    let mut command = Command::new(program);
    command.args(words).arg(&path);
    blocking(move || {
        let mut child = command.spawn().map_err(|e| IdeError::invalid(format!("cannot start {editor}: {e}")))?;
        // Reaped in the background; editors that stay open must not block or linger as zombies.
        std::thread::spawn(move || child.wait());
        Ok(())
    })
    .await
}

/// Shows a file or folder in the system's file manager.
#[tauri::command]
#[specta::specta]
pub async fn reveal_in_file_manager(app: AppHandle, path: String) -> IdeResult<()> {
    #[cfg(target_os = "linux")]
    if blocking({
        let path = path.clone();
        move || Ok(reveal_with_default(&path))
    })
    .await?
    {
        return Ok(());
    }
    app.opener().reveal_item_in_dir(path).map_err(|e| IdeError::invalid(e.to_string()))
}

/// Starts the file manager set as default for folders, selecting `path`. D-Bus' FileManager1,
/// which the opener asks, is whichever file manager registered it first, not the default one.
/// False when the default is unknown or does not start.
#[cfg(target_os = "linux")]
fn reveal_with_default(path: &str) -> bool {
    let Ok(out) = Command::new("xdg-mime").args(["query", "default", "inode/directory"]).output() else { return false };
    let desktop = String::from_utf8_lossy(&out.stdout).to_lowercase();
    let parent = std::path::Path::new(path).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    let (program, args): (&str, Vec<&str>) = match () {
        _ if desktop.contains("dolphin") => ("dolphin", vec!["--select", path]),
        _ if desktop.contains("nautilus") => ("nautilus", vec!["--select", path]),
        _ if desktop.contains("caja") => ("caja", vec!["--select", path]),
        _ if desktop.contains("nemo") => ("nemo", vec![path]),
        // These cannot select a file; they open its folder.
        _ if desktop.contains("thunar") => ("thunar", vec![parent.as_str()]),
        _ if desktop.contains("pcmanfm") => ("pcmanfm", vec![parent.as_str()]),
        _ => return false,
    };
    match Command::new(program).args(args).spawn() {
        Ok(mut child) => {
            std::thread::spawn(move || child.wait());
            true
        }
        Err(_) => false,
    }
}
