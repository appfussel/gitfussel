use crate::events::{AppEvent, emit};
use crate::state::AppState;
use ide_core::{IdeError, IdeResult};
use ide_vcs::{Repo, TextEncoding};
use std::panic::Location;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, Manager};

pub mod bisect;
pub mod branches;
pub mod changes;
pub mod conflicts;
pub mod history;
pub mod lfs;
pub mod open;
pub mod ops;
pub mod patch;
pub mod project;
pub mod read;
pub mod remotes;
pub mod repo;
pub mod settings;
pub mod stash;
pub mod submodules;

/// Runs blocking repository work off the async runtime.
#[track_caller]
pub(crate) fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> IdeResult<T> + Send + 'static,
) -> impl Future<Output = IdeResult<T>> {
    blocking_at(Location::caller(), f)
}

/// [`blocking`], traced as started at `at`.
async fn blocking_at<T: Send + 'static>(
    at: &'static Location<'static>,
    f: impl FnOnce() -> IdeResult<T> + Send + 'static,
) -> IdeResult<T> {
    let _job = crate::trace::job(at);
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| IdeError::internal(e.to_string()))?
}

/// Runs `f` with the open repository `id`, off the async runtime.
#[track_caller]
pub(crate) fn with_repo<T, F>(app: &AppHandle, id: &str, f: F) -> impl Future<Output = IdeResult<T>> + use<T, F>
where
    T: Send + 'static,
    F: FnOnce(&Repo) -> IdeResult<T> + Send + 'static,
{
    let at = Location::caller();
    let repo = app.state::<AppState>().repo(id);
    async move {
        let repo = repo?;
        blocking_at(at, move || f(&repo)).await
    }
}

/// Runs a cancellable git operation whose progress output goes to the UI.
#[track_caller]
pub(crate) fn operation<T, F>(app: &AppHandle, id: &str, f: F) -> impl Future<Output = IdeResult<T>> + use<T, F>
where
    T: Send + 'static,
    F: FnOnce(&Repo, &ide_core::CancellationToken, &dyn Fn(String)) -> IdeResult<T> + Send + 'static,
{
    let at = Location::caller();
    let state = app.state::<AppState>();
    let started = state.repo(id).map(|repo: Arc<Repo>| (repo, state.begin_operation()));
    let app = app.clone();
    async move {
        let (repo, cancel) = started?;
        blocking_at(at, move || {
            let out = |line: String| emit(&app, AppEvent::Output { line });
            f(&repo, &cancel, &out)
        })
        .await
    }
}

pub(crate) fn utf8() -> TextEncoding {
    encoding_rs::UTF_8.into()
}

/// Repository-relative paths from the UI as absolute paths.
pub(crate) fn abs(repo: &Repo, paths: &[String]) -> Vec<PathBuf> {
    paths.iter().map(|p| repo.root().join(p)).collect()
}

macro_rules! all_commands {
    () => {
        tauri_specta::collect_commands![
            crate::commands::repo::open_repo,
            crate::commands::repo::trust_repo,
            crate::commands::repo::untrust_repo,
            crate::commands::repo::close_repo,
            crate::commands::repo::init_repo,
            crate::commands::repo::clone_repo,
            crate::commands::repo::cancel_operation,
            crate::commands::repo::repo_heads,
            crate::commands::read::status,
            crate::commands::read::ignored_files,
            crate::commands::read::config_value,
            crate::commands::read::branch_info,
            crate::commands::read::log,
            crate::commands::read::log_details,
            crate::commands::read::reflog,
            crate::commands::read::content_files,
            crate::commands::read::log_users,
            crate::commands::read::commit_files,
            crate::commands::read::diff_revisions,
            crate::commands::read::diff_with_worktree,
            crate::commands::read::file_at,
            crate::commands::read::worktree_file,
            crate::commands::read::image_at,
            crate::commands::read::branches,
            crate::commands::read::remotes,
            crate::commands::read::tags,
            crate::commands::read::worktrees,
            crate::commands::changes::stage,
            crate::commands::changes::unstage,
            crate::commands::changes::discard,
            crate::commands::changes::local_changes,
            crate::commands::changes::write_worktree_file,
            crate::commands::changes::add_to_ignore,
            crate::commands::changes::commit,
            crate::commands::changes::commit_messages,
            crate::commands::branches::checkout,
            crate::commands::branches::create_branch,
            crate::commands::branches::rename_branch,
            crate::commands::branches::delete_branch,
            crate::commands::branches::restore_branch,
            crate::commands::branches::delete_remote_branch,
            crate::commands::remotes::fetch,
            crate::commands::remotes::update_branches,
            crate::commands::remotes::background_fetch,
            crate::commands::remotes::pull,
            crate::commands::remotes::push,
            crate::commands::remotes::force_push_rejected,
            crate::commands::remotes::edit_remote,
            crate::commands::remotes::askpass_answer,
            crate::commands::stash::stashes,
            crate::commands::submodules::submodules,
            crate::commands::submodules::update_submodules,
            crate::commands::submodules::sync_submodules,
            crate::commands::submodules::add_submodule,
            crate::commands::submodules::submodule_change,
            crate::commands::submodules::submodule_file,
            crate::commands::submodules::submodule_image,
            crate::commands::submodules::unpushed_pointers,
            crate::commands::bisect::bisect_state,
            crate::commands::bisect::bisect_start,
            crate::commands::bisect::bisect_mark,
            crate::commands::bisect::bisect_reset,
            crate::commands::lfs::lfs_overview,
            crate::commands::lfs::lfs_track,
            crate::commands::lfs::lfs_untrack,
            crate::commands::lfs::pull_lfs,
            crate::commands::project::config_values_in,
            crate::commands::project::set_local_config,
            crate::commands::project::object_stats,
            crate::commands::project::gc,
            crate::commands::project::prune,
            crate::commands::project::background_maintenance,
            crate::commands::project::set_background_maintenance,
            crate::commands::stash::stash_push,
            crate::commands::stash::stash_apply,
            crate::commands::stash::stash_drop,
            crate::commands::ops::merge,
            crate::commands::ops::rebase,
            crate::commands::ops::interactive_rebase,
            crate::commands::ops::cherry_pick,
            crate::commands::ops::revert,
            crate::commands::ops::continue_operation,
            crate::commands::ops::abort_operation,
            crate::commands::ops::force_abort_rebase,
            crate::commands::ops::skip_operation,
            crate::commands::ops::reset,
            crate::commands::ops::reword,
            crate::commands::ops::undo_commit,
            crate::commands::ops::create_tag,
            crate::commands::ops::delete_tag,
            crate::commands::ops::delete_tag_on_remotes,
            crate::commands::ops::remote_tags,
            crate::commands::ops::push_tag,
            crate::commands::ops::add_worktree,
            crate::commands::ops::remove_worktree,
            crate::commands::conflicts::merge_sides,
            crate::commands::conflicts::merge_versions,
            crate::commands::conflicts::accept_conflict_side,
            crate::commands::conflicts::conflict_markers,
            crate::commands::conflicts::resolve_conflict,
            crate::commands::history::blame,
            crate::commands::patch::export_patch,
            crate::commands::patch::export_commits_patch,
            crate::commands::patch::patch_preview,
            crate::commands::patch::apply_patch,
            crate::commands::open::open_in_editor,
            crate::commands::open::reveal_in_file_manager,
            crate::commands::settings::get_settings,
            crate::commands::settings::save_settings,
            crate::commands::settings::git_version,
            crate::commands::settings::log_error,
            crate::commands::settings::log_folder,
            crate::commands::settings::trace_enabled,
            crate::commands::settings::trace_frontend,
            crate::commands::settings::read_image,
        ]
    };
}
pub(crate) use all_commands;
