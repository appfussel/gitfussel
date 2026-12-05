use super::{abs, with_repo};
use ide_core::IdeResult;
use ide_vcs::{ApplyOutcome, PatchFile};
use tauri::AppHandle;

/// Writes the local changes of `paths` as a patch file to `dest`.
#[tauri::command]
#[specta::specta]
pub async fn export_patch(app: AppHandle, id: String, paths: Vec<String>, dest: String) -> IdeResult<()> {
    with_repo(&app, &id, move |r| {
        let patch = r.create_patch(&abs(r, &paths), false)?;
        std::fs::write(dest, patch)?;
        Ok(())
    })
    .await
}

/// Writes the changes made by `commits` (oldest first) as a patch file to `dest`.
#[tauri::command]
#[specta::specta]
pub async fn export_commits_patch(app: AppHandle, id: String, commits: Vec<String>, dest: String) -> IdeResult<()> {
    with_repo(&app, &id, move |r| {
        let patch = r.create_commits_patch(&commits, false)?;
        std::fs::write(dest, patch)?;
        Ok(())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn patch_preview(app: AppHandle, id: String, file: String) -> IdeResult<Vec<PatchFile>> {
    with_repo(&app, &id, move |r| r.patch_preview(&std::fs::read_to_string(file)?)).await
}

#[tauri::command]
#[specta::specta]
pub async fn apply_patch(app: AppHandle, id: String, file: String) -> IdeResult<ApplyOutcome> {
    with_repo(&app, &id, move |r| r.apply_patch(&std::fs::read_to_string(file)?)).await
}
