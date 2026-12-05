use super::read::read_text;
use super::{utf8, with_repo};
use ide_core::IdeResult;
use ide_vcs::BlameLine;
use tauri::AppHandle;

/// Annotates a file: the working tree version, or the version at `revision`.
#[tauri::command]
#[specta::specta]
pub async fn blame(app: AppHandle, id: String, path: String, revision: Option<String>) -> IdeResult<Vec<BlameLine>> {
    with_repo(&app, &id, move |r| {
        let path = r.root().join(&path);
        let current = match revision {
            Some(_) => None,
            None => read_text(&path)?,
        };
        r.blame(&path, current.as_deref(), revision.as_deref(), utf8())
    })
    .await
}
