# Upstream

`crates/ide-core` and `crates/ide-vcs` are copied from OpenIDEA.

- Repository: https://github.com/l0ng-ai/openidea
- Commit: `8f080ee99ed8d4be5caee5a92faccaf860fc3e61`
- License: Apache-2.0 (`LICENSE-APACHE`, `NOTICE`)

## Local patches

| File | Change | Reason |
|---|---|---|
| `crates/ide-core/Cargo.toml` | `license = "Apache-2.0"` instead of `license.workspace = true` | the gitfussel workspace is AGPL-3.0-or-later |
| `crates/ide-vcs/Cargo.toml` | `license = "Apache-2.0"` instead of `license.workspace = true` | the gitfussel workspace is AGPL-3.0-or-later |
| `crates/ide-vcs/src/lib.rs`, `crates/ide-vcs/src/ops.rs`, `crates/ide-vcs/tests/history_ops.rs` | `Repo::remote_tags`, `Repo::local_tag` and `RemoteTag` | the tag view shows which tags exist on the remotes, and marks a pushed tag without asking the remote again; upstream has no way to list them |
| `crates/ide-vcs/src/lib.rs`, `crates/ide-vcs/src/ops.rs`, `crates/ide-vcs/tests/history_ops.rs` | `Repo::force_push_tag` | the tag push dialog replaces a tag that points elsewhere on the remote; upstream can only push a tag that is new there |
| `crates/ide-vcs/src/lib.rs`, `crates/ide-vcs/src/ops.rs`, `crates/ide-vcs/tests/reflog.rs` | `Repo::reflog` and `ReflogEntry` | the reflog view lists where HEAD has been, to get back after a reset, rebase or squash; upstream has no reflog |
| `crates/ide-vcs/src/lib.rs`, `crates/ide-vcs/src/history.rs`, `crates/ide-vcs/tests/log_content.rs` | `LogQuery::content`, filtered with `git log -S` / `-G`, and `Repo::content_files` | the log finds commits by what they changed; upstream only searches messages |
| `crates/ide-vcs/src/lib.rs`, `crates/ide-vcs/src/submodules.rs`, `crates/ide-vcs/tests/submodule_list.rs` | `Repo::submodules`, `Submodule`, `Repo::update_submodules` and `Repo::add_submodule` | the submodules view lists each submodule with its state and updates single ones; upstream only initializes all missing ones and updates from the superproject one by one |
| `crates/ide-vcs/src/lib.rs`, `crates/ide-vcs/src/bisect.rs`, `crates/ide-vcs/tests/bisect.rs` | `Repo::bisect_state`, `Repo::bisect_start`, `Repo::bisect_mark`, `Repo::bisect_reset`, `BisectState` and `BisectMark` | the log and the bisect banner run `git bisect`; upstream has no bisect |
| `crates/ide-vcs/src/lib.rs`, `crates/ide-vcs/src/lfs.rs`, `crates/ide-vcs/tests/lfs_track.rs` | `Repo::lfs_overview`, `Repo::lfs_track`, `Repo::lfs_untrack`, `LfsOverview` and `LfsFile` | the LFS view lists the tracked patterns and files and edits the patterns; upstream only pulls pointer files |
| `crates/ide-vcs/src/lib.rs`, `crates/ide-vcs/src/ops.rs`, `crates/ide-vcs/tests/force_abort.rs` | `Repo::force_abort_rebase` | a rebase interrupted in the middle of a checkout cannot be aborted, because Git will not overwrite the files it left; this leaves the rebase and checks out where it started |
| `crates/ide-vcs/src/lib.rs`, `crates/ide-vcs/src/project.rs`, `crates/ide-vcs/tests/project.rs` | `Repo::config_get_in`, `Repo::config_set_local`, `Repo::object_stats`, `Repo::gc`, `Repo::prune`, `Repo::background_maintenance`, `Repo::set_background_maintenance`, `ConfigScope` and `ObjectStats` | the project settings set a Git identity per repository and clean up its object store; upstream only sets name and email |

| `crates/ide-vcs/src/lib.rs`, `crates/ide-vcs/src/submodules.rs`, `crates/ide-vcs/tests/submodule_list.rs` | `Repo::submodule_repo`, `Repo::submodule_change`, `Repo::unpushed_pointers`, `SubmoduleChange` and `UnpushedPointer` | Changes shows a submodule's commits since HEAD and the files changed inside it, and Push warns about pointers to commits the submodule's remote lacks; upstream only rolls a submodule back |
