use super::{operation, with_repo};
use ide_core::IdeResult;
use ide_vcs::{CheckoutOptions, CheckoutOutcome, DeletedBranch};
use tauri::AppHandle;

#[tauri::command]
#[specta::specta]
pub async fn checkout(
    app: AppHandle,
    id: String,
    branch: String,
    options: CheckoutOptions,
) -> IdeResult<CheckoutOutcome> {
    with_repo(&app, &id, move |r| r.checkout_with(&branch, false, &options)).await
}

#[tauri::command]
#[specta::specta]
pub async fn create_branch(
    app: AppHandle,
    id: String,
    name: String,
    start: Option<String>,
    checkout: bool,
) -> IdeResult<()> {
    with_repo(&app, &id, move |r| r.create_branch(&name, start.as_deref(), checkout)).await
}

#[tauri::command]
#[specta::specta]
pub async fn rename_branch(app: AppHandle, id: String, from: String, to: String) -> IdeResult<()> {
    with_repo(&app, &id, move |r| r.rename_branch(&from, &to, false)).await
}

/// Deletes a local branch; the result restores it.
#[tauri::command]
#[specta::specta]
pub async fn delete_branch(app: AppHandle, id: String, name: String) -> IdeResult<DeletedBranch> {
    with_repo(&app, &id, move |r| r.delete_branch_restorable(&name)).await
}

#[tauri::command]
#[specta::specta]
pub async fn restore_branch(app: AppHandle, id: String, deleted: DeletedBranch) -> IdeResult<()> {
    with_repo(&app, &id, move |r| r.restore_branch(&deleted)).await
}

#[tauri::command]
#[specta::specta]
pub async fn delete_remote_branch(app: AppHandle, id: String, name: String) -> IdeResult<()> {
    operation(&app, &id, move |r, cancel, out| r.delete_remote_branch(&name, cancel, out)).await
}
