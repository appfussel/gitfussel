use super::{abs, utf8, with_repo};
use ide_core::IdeResult;
use ide_vcs::{ConflictSide, MergeSides, MergeVersions};
use tauri::AppHandle;

#[tauri::command]
#[specta::specta]
pub async fn merge_sides(app: AppHandle, id: String) -> IdeResult<MergeSides> {
    with_repo(&app, &id, |r| r.merge_sides()).await
}

/// Base, yours, theirs and the automatic merge of a conflicted file.
#[tauri::command]
#[specta::specta]
pub async fn merge_versions(app: AppHandle, id: String, path: String) -> IdeResult<MergeVersions> {
    with_repo(&app, &id, move |r| r.merge_versions(&r.root().join(&path), utf8())).await
}

#[tauri::command]
#[specta::specta]
pub async fn accept_conflict_side(app: AppHandle, id: String, paths: Vec<String>, side: ConflictSide) -> IdeResult<()> {
    with_repo(&app, &id, move |r| r.accept_conflict_side(&abs(r, &paths), side)).await
}

/// Saves the merged text of a conflicted file and marks it resolved.
#[tauri::command]
#[specta::specta]
pub async fn resolve_conflict(app: AppHandle, id: String, path: String, content: String) -> IdeResult<()> {
    with_repo(&app, &id, move |r| {
        let file = r.root().join(&path);
        std::fs::write(&file, content)?;
        r.stage(&[file])
    })
    .await
}
