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

/// Conflict blocks still open in each file, counted by their `<<<<<<<` markers in the working tree.
/// `None` for a file without text to count: deleted on one side, binary or unreadable.
#[tauri::command]
#[specta::specta]
pub async fn conflict_markers(app: AppHandle, id: String, paths: Vec<String>) -> IdeResult<Vec<Option<u32>>> {
    with_repo(&app, &id, move |r| Ok(paths.iter().map(|p| markers(&r.root().join(p))).collect())).await
}

fn markers(file: &std::path::Path) -> Option<u32> {
    let bytes = std::fs::read(file).ok()?;
    if bytes.contains(&0) {
        return None;
    }
    let count = bytes.split(|&b| b == b'\n').filter(|line| line.starts_with(b"<<<<<<<")).count();
    Some(count as u32)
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
