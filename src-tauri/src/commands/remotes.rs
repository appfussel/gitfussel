use super::{operation, with_repo};
use crate::state::AppState;
use ide_core::error::PushDivergence;
use ide_core::{CancellationToken, IdeResult};
use ide_vcs::{BranchUpdate, FetchReport, MergeOptions, PushOptions, PushReport, PushSelection, RemoteEdit};
use serde::Deserialize;
use specta::Type;
use tauri::{AppHandle, State};

/// Fetches one remote, or all of them.
#[tauri::command]
#[specta::specta]
pub async fn fetch(app: AppHandle, id: String, remote: Option<String>) -> IdeResult<FetchReport> {
    operation(&app, &id, move |r, cancel, out| r.fetch_report(remote.as_deref(), Default::default(), cancel, out)).await
}

/// Fast-forwards local branches to their upstreams (Update Selected).
#[tauri::command]
#[specta::specta]
pub async fn update_branches(app: AppHandle, id: String, branches: Vec<String>) -> IdeResult<Vec<BranchUpdate>> {
    operation(&app, &id, move |r, cancel, out| r.update_branches(&branches, cancel, out)).await
}

/// Fetches all remotes without prompting for credentials.
#[tauri::command]
#[specta::specta]
pub async fn background_fetch(app: AppHandle, id: String) -> IdeResult<FetchReport> {
    with_repo(&app, &id, |r| r.fetch_in_background(&[], &CancellationToken::new(), &|_| {})).await
}

/// Pulls the current branch's upstream (merge, or rebase with `rebase`).
#[tauri::command]
#[specta::specta]
pub async fn pull(app: AppHandle, id: String, remote: String, branch: String, rebase: bool) -> IdeResult<()> {
    operation(&app, &id, move |r, cancel, out| {
        r.pull_from(&remote, &[branch], Some(rebase), &MergeOptions::default(), cancel, out)
    })
    .await
}

#[derive(Clone, Debug, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PushRequest {
    /// Local branch to push.
    pub branch: String,
    pub remote: String,
    /// Remote branch name.
    pub target: String,
    pub force_with_lease: bool,
    pub set_upstream: bool,
    pub no_verify: bool,
}

/// Pushes a local branch to the remote branch chosen in the Push dialog. A push the
/// remote rejects carries the divergence, so the dialog can offer a leased force push.
#[tauri::command]
#[specta::specta]
pub async fn push(app: AppHandle, id: String, request: PushRequest) -> IdeResult<PushReport> {
    operation(&app, &id, move |r, cancel, out| {
        let selection = PushSelection {
            branch: Some(request.branch),
            revision: None,
            remote: request.remote,
            target: request.target,
            special_ref: false,
        };
        let options = PushOptions {
            force_with_lease: request.force_with_lease,
            set_upstream: request.set_upstream,
            no_verify: request.no_verify,
            ..Default::default()
        };
        r.push_selected(&selection, None, options, cancel, out)
    })
    .await
}

/// Repeats a rejected push as force-with-lease, leased on the remote tip the user reviewed.
#[tauri::command]
#[specta::specta]
pub async fn force_push_rejected(app: AppHandle, id: String, divergence: PushDivergence, no_verify: bool) -> IdeResult<PushReport> {
    operation(&app, &id, move |r, cancel, out| r.force_push_rejected(&divergence, None, no_verify, cancel, out)).await
}

#[tauri::command]
#[specta::specta]
pub async fn edit_remote(app: AppHandle, id: String, edit: RemoteEdit) -> IdeResult<()> {
    with_repo(&app, &id, move |r| r.edit_remote(&edit)).await
}

/// Answers a credential prompt; `None` cancels it.
#[tauri::command]
#[specta::specta]
pub fn askpass_answer(state: State<'_, AppState>, prompt: u32, answer: Option<String>) {
    if let Some(server) = &state.askpass {
        server.answer(prompt, answer);
    }
}
