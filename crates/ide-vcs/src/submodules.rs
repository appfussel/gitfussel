//! Operations on the commits recorded for submodules.

use crate::{Commit, FileStatus, LogQuery, Repo, cli, preserve, repo::gx};
use gix::bstr::{BStr, ByteSlice};
use gix::index::entry::Stage;
use ide_core::{CancellationToken, IdeError, IdeResult};
use std::path::{Component, Path, PathBuf};

/// A submodule of the repository and how its checkout relates to what the repository records.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Submodule {
    pub name: String,
    /// Relative to the repository root, with `/`.
    pub path: String,
    pub url: Option<String>,
    /// The branch `.gitmodules` names for `git submodule update --remote`.
    pub branch: Option<String>,
    /// The commit the repository's index records for it.
    pub recorded: String,
    /// The commit checked out in it; `None` until it is initialized.
    pub current: Option<String>,
    /// The branch checked out in it; `None` when detached (as `git submodule update` leaves it).
    pub checked_out_branch: Option<String>,
    /// Files changed inside its checkout.
    pub changes: u32,
    /// `update = none` or `active = false`: `git submodule update --init` leaves it out.
    pub skipped: bool,
}

/// A submodule's change in the working tree: the commits its checkout moved by since HEAD,
/// and the files changed inside it.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SubmoduleChange {
    pub path: String,
    /// The commit HEAD records; `None` for a submodule added since.
    pub head: Option<String>,
    /// The commit checked out in it; `None` until it is initialized.
    pub current: Option<String>,
    /// Commits the checkout has that HEAD's commit lacks, newest first.
    pub added: Vec<Commit>,
    /// Commits HEAD's commit has that the checkout lacks, newest first.
    pub removed: Vec<Commit>,
    /// Files changed inside the checkout, relative to it.
    pub files: Vec<FileStatus>,
}

/// A submodule pointer a push would publish while the commit it points to is on none of the
/// submodule's remote branches yet (as of its last fetch).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct UnpushedPointer {
    pub path: String,
    pub commit: String,
}

/// Commits listed per side of a [`SubmoduleChange`].
const CHANGE_COMMITS: u32 = 100;

#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum SubmoduleRollbackSource {
    Head,
    Index,
}

impl Repo {
    pub(crate) fn submodule_links(&self) -> IdeResult<Vec<(PathBuf, gix::ObjectId)>> {
        let repo = self.gix()?;
        let Some(modules) = repo.submodules().map_err(gx)? else { return Ok(Vec::new()) };
        let index = repo.index_or_empty().map_err(gx)?;
        let mut links = Vec::new();
        for module in modules {
            let raw = module.path().map_err(gx)?;
            let Ok(name) = raw.to_str() else { continue };
            let path = Path::new(name);
            if name.is_empty() || !path.components().all(|part| matches!(part, Component::Normal(_))) {
                continue;
            }
            if let Some(entry) = index.entry_by_path_and_stage(BStr::new(name.as_bytes()), Stage::Unconflicted)
                && entry.mode.is_submodule()
            {
                links.push((path.to_path_buf(), entry.id));
            }
        }
        Ok(links)
    }

    pub(crate) fn initialized_submodule(&self, rel: &Path) -> Option<PathBuf> {
        let path = self.root().join(rel);
        if !path.join(".git").exists() {
            return None;
        }
        let root = dunce::canonicalize(self.root()).ok()?;
        (dunce::canonicalize(&path).ok()?.strip_prefix(root).ok()? == rel).then_some(path)
    }

    pub(crate) fn initialized_submodules(&self) -> IdeResult<Vec<PathBuf>> {
        Ok(self.submodule_links()?.into_iter().filter_map(|(rel, _)| self.initialized_submodule(&rel)).collect())
    }

    /// Submodules recorded in the index whose checkout is missing (never initialized), except
    /// those `git submodule update --init` skips (`update = none`, `active = false`).
    pub fn uninitialized_submodules(&self) -> IdeResult<Vec<PathBuf>> {
        let repo = self.gix()?;
        let mut skipped = Vec::new();
        if let Some(modules) = repo.submodules().map_err(gx)? {
            let config = repo.config_snapshot();
            for module in modules {
                let inactive = config.boolean(format!("submodule.{}.active", module.name()).as_str()) == Some(false);
                if inactive || matches!(module.update(), Ok(Some(gix::submodule::config::Update::None))) {
                    skipped.extend(module.path().ok().and_then(|path| path.to_str().ok().map(PathBuf::from)));
                }
            }
        }
        Ok(self
            .submodule_links()?
            .into_iter()
            .filter_map(|(rel, _)| {
                (self.initialized_submodule(&rel).is_none() && !skipped.contains(&rel)).then_some(rel)
            })
            .collect())
    }

    /// The initialized submodule at `path` (relative, with `/`) as a repository of its own,
    /// allowed to run git when this one is.
    pub fn submodule_repo(&self, path: &str) -> IdeResult<Repo> {
        let rel = Path::new(path);
        if !self.submodule_links()?.iter().any(|(link, _)| link == rel) {
            return Err(IdeError::invalid(format!("{path} is not a submodule")));
        }
        let root = self
            .initialized_submodule(rel)
            .ok_or_else(|| IdeError::invalid(format!("Submodule {path} is not initialized")))?;
        let child = Self::discover(&root)?
            .filter(|child| child.root() == root)
            .ok_or_else(|| IdeError::invalid(format!("Submodule {path} has no repository")))?;
        child.set_execution_allowed(self.execution_allowed.load(std::sync::atomic::Ordering::Acquire));
        Ok(child)
    }

    /// How the submodule at `path` differs from what HEAD records for it.
    pub fn submodule_change(&self, path: &str) -> IdeResult<SubmoduleChange> {
        let head = match self.head()?.1 {
            Some(rev) => self.diff_entry_at(&self.root().join(path), &rev)?.and_then(|entry| entry.gitlink),
            None => None,
        };
        let mut change = SubmoduleChange {
            path: path.to_owned(),
            head,
            current: None,
            added: Vec::new(),
            removed: Vec::new(),
            files: Vec::new(),
        };
        let Ok(child) = self.submodule_repo(path) else { return Ok(change) };
        let log = |range: Option<String>, branch: Option<String>| {
            // A commit missing from the checkout (not fetched yet) leaves the list empty.
            child.log(&LogQuery { range, branch, limit: CHANGE_COMMITS, ..Default::default() }).unwrap_or_default()
        };
        change.current = child.head()?.1;
        match (&change.head, &change.current) {
            (Some(head), Some(current)) if head != current => {
                change.added = log(Some(format!("{head}..{current}")), None);
                change.removed = log(Some(format!("{current}..{head}")), None);
            }
            (None, Some(current)) => change.added = log(None, Some(current.clone())),
            _ => {}
        }
        change.files = child.status()?;
        Ok(change)
    }

    /// Submodule pointers that `to` records differently from `from` (all of them without
    /// `from`, for a new branch) whose commits no remote branch of the submodule has.
    /// Submodules that are not initialized, have no remote or lack the commit are left out.
    pub fn unpushed_pointers(&self, from: Option<&str>, to: &str) -> IdeResult<Vec<UnpushedPointer>> {
        let mut out = Vec::new();
        for (rel, _) in self.submodule_links()? {
            let full = self.root().join(&rel);
            let Some(commit) = self.diff_entry_at(&full, to)?.and_then(|entry| entry.gitlink) else { continue };
            if let Some(from) = from
                && self.diff_entry_at(&full, from)?.and_then(|entry| entry.gitlink).as_deref() == Some(commit.as_str())
            {
                continue;
            }
            let path = ide_core::ipc_path::to_ipc(&rel);
            let Ok(child) = self.submodule_repo(&path) else { continue };
            let _scope = child.execution_scope();
            if child.remotes()?.is_empty()
                || cli::run(child.root(), &["cat-file", "-e", &format!("{commit}^{{commit}}")], None).is_err()
            {
                continue;
            }
            let out_of = cli::run(child.root(), &["branch", "-r", "--contains", &commit], None)?;
            if String::from_utf8_lossy(&out_of.stdout).trim().is_empty() {
                out.push(UnpushedPointer { path, commit });
            }
        }
        Ok(out)
    }

    /// The submodules recorded in the index, with the state of their checkouts.
    pub fn submodules(&self) -> IdeResult<Vec<Submodule>> {
        let _scope = self.execution_scope();
        let repo = self.gix()?;
        let links = self.submodule_links()?;
        let Some(modules) = repo.submodules().map_err(gx)? else { return Ok(Vec::new()) };
        let config = repo.config_snapshot();
        let mut list = Vec::new();
        for module in modules {
            let Some(path) = module.path().ok().and_then(|p| p.to_str().ok().map(PathBuf::from)) else { continue };
            let Some((_, recorded)) = links.iter().find(|(rel, _)| *rel == path) else { continue };
            let name = module.name().to_string();
            let inactive = config.boolean(format!("submodule.{name}.active").as_str()) == Some(false);
            let skipped = inactive || matches!(module.update(), Ok(Some(gix::submodule::config::Update::None)));
            let branch = match module.branch() {
                Ok(Some(gix::submodule::config::Branch::Name(name))) => Some(name.to_string()),
                Ok(Some(gix::submodule::config::Branch::CurrentInSuperproject)) => Some(".".to_owned()),
                _ => None,
            };
            let child = self
                .initialized_submodule(&path)
                .and_then(|root| Self::discover(&root).ok().flatten().filter(|child| child.root() == root));
            let (checked_out_branch, current, changes) = match child {
                Some(child) => {
                    let (branch, head) = child.head()?;
                    let changes = child.status().map(|s| s.len() as u32).unwrap_or(0);
                    (branch, head, changes)
                }
                None => (None, None, 0),
            };
            list.push(Submodule {
                name,
                path: ide_core::ipc_path::to_ipc(&path),
                url: module.url().ok().map(|u| u.to_bstring().to_string()),
                branch,
                recorded: recorded.to_string(),
                current,
                checked_out_branch,
                changes,
                skipped,
            });
        }
        list.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(list)
    }

    /// Checks out the recorded commit in each submodule of `paths`, cloning those not
    /// initialized yet. With `remote`, fetches the branch each tracks and checks out its tip
    /// instead, which the repository then shows as a submodule change.
    pub fn update_submodules(
        &self,
        paths: &[String],
        remote: bool,
        cancel: &CancellationToken,
        on_output: &dyn Fn(String),
    ) -> IdeResult<()> {
        let _scope = self.execution_scope();
        if !crate::execution_allowed() {
            return Err(IdeError::invalid("Submodule update requires a trusted project"));
        }
        let known: Vec<PathBuf> = self.submodule_links()?.into_iter().map(|(rel, _)| rel).collect();
        for path in paths {
            if !known.iter().any(|rel| ide_core::ipc_path::to_ipc(rel) == *path) {
                return Err(IdeError::invalid(format!("{path} is not a submodule")));
            }
        }
        if paths.is_empty() {
            return Ok(());
        }
        if self.operation()?.is_some() || !crate::write::unmerged_paths(self)?.is_empty() {
            return Err(IdeError::invalid("Finish the Git operation in the repository before updating its submodules"));
        }
        let mut args = vec!["-c", "submodule.recurse=false", "--literal-pathspecs", "submodule", "update", "--init"];
        if remote {
            args.push("--remote");
        }
        args.extend(["--recursive", "--"]);
        args.extend(paths.iter().map(String::as_str));
        cli::run_streaming(self.root(), &args, cancel, on_output)
    }

    /// Clones `url` into `path` (relative to the root) and stages it as a submodule, tracking
    /// `branch` when one is given (`git submodule add`).
    pub fn add_submodule(
        &self,
        url: &str,
        path: &str,
        branch: Option<&str>,
        cancel: &CancellationToken,
        on_output: &dyn Fn(String),
    ) -> IdeResult<()> {
        let _scope = self.execution_scope();
        if !crate::execution_allowed() {
            return Err(IdeError::invalid("Adding a submodule requires a trusted project"));
        }
        let url = url.trim();
        let path = path.trim().trim_end_matches('/');
        if url.is_empty() || url.starts_with('-') {
            return Err(IdeError::invalid("Enter the URL of the repository to add"));
        }
        if path.is_empty() || !Path::new(path).components().all(|part| matches!(part, Component::Normal(_))) {
            return Err(IdeError::invalid("Enter a folder inside the repository, e.g. libs/name"));
        }
        let mut args = vec!["-c", "submodule.recurse=false", "submodule", "add", "--progress"];
        let branch = branch.map(str::trim).filter(|b| !b.is_empty());
        if let Some(branch) = branch {
            if branch.starts_with('-') {
                return Err(IdeError::invalid("invalid branch"));
            }
            args.extend(["-b", branch]);
        }
        args.extend(["--", url, path]);
        cli::run_streaming(self.root(), &args, cancel, on_output)
    }

    /// Clones and checks out the uninitialized submodules, and their own submodules. Initialized
    /// ones are left alone: Update Project updates those without detaching a checked-out branch.
    pub fn init_submodules(&self, cancel: &CancellationToken, on_output: &dyn Fn(String)) -> IdeResult<()> {
        let _scope = self.execution_scope();
        if !crate::execution_allowed() {
            return Err(IdeError::invalid("Submodule initialization requires a trusted project"));
        }
        let paths: Vec<String> =
            self.uninitialized_submodules()?.iter().map(|path| ide_core::ipc_path::to_ipc(path)).collect();
        if paths.is_empty() {
            return Ok(());
        }
        let mut args = vec!["-c", "submodule.recurse=false", "--literal-pathspecs", "submodule", "update", "--init"];
        args.extend(["--recursive", "--"]);
        args.extend(paths.iter().map(String::as_str));
        cli::run_streaming(self.root(), &args, cancel, on_output)
    }

    /// Copies the submodule URLs in `.gitmodules` to the repository and submodule configs.
    pub fn sync_submodules(&self, cancel: &CancellationToken, on_output: &dyn Fn(String)) -> IdeResult<()> {
        let _scope = self.execution_scope();
        if !crate::execution_allowed() {
            return Err(IdeError::invalid("Submodule sync requires a trusted project"));
        }
        cli::run_streaming(self.root(), &["submodule", "sync", "--recursive"], cancel, on_output)
    }

    /// Restores the parent index, an initialized checkout, or a missing submodule directory.
    pub fn rollback_submodule(
        &self,
        path: &Path,
        source: SubmoduleRollbackSource,
        restore_checkout: bool,
    ) -> IdeResult<()> {
        let _scope = self.execution_scope();
        if !crate::execution_allowed() {
            return Err(IdeError::invalid("Submodule rollback requires a trusted project"));
        }
        let rel = self.rel_path(path)?;
        let index = self.diff_entry_at(path, ":0")?;
        let head = if source == SubmoduleRollbackSource::Head { self.head()?.1 } else { None };
        let recorded = head.as_deref().map(|rev| self.diff_entry_at(path, rev)).transpose()?.flatten();
        let index_commit = index.as_ref().and_then(|entry| entry.gitlink.as_deref());
        let target = match source {
            SubmoduleRollbackSource::Head => recorded.as_ref().and_then(|entry| entry.gitlink.as_deref()),
            SubmoduleRollbackSource::Index => index_commit,
        };
        if target.is_none() && (source != SubmoduleRollbackSource::Head || index_commit.is_none()) {
            return Err(IdeError::invalid(format!("{rel} is no longer a submodule change")));
        }
        let reset_index = source == SubmoduleRollbackSource::Head && target != index_commit;
        if restore_checkout && let Some(target) = target {
            let checkout = self.root().join(&rel);
            let child = self
                .initialized_submodule(Path::new(&rel))
                .and_then(|root| Self::discover(&root).ok().flatten().filter(|repo| repo.root() == root));
            if let Some(child) = child {
                child.set_execution_allowed(true);
                if child.head()?.1.as_deref() != Some(target) {
                    if child.operation()?.is_some() || !crate::write::unmerged_paths(&child)?.is_empty() {
                        return Err(IdeError::invalid(
                            "Finish the Git operation in the submodule before rolling it back",
                        ));
                    }
                    // A normal checkout lets Git carry edits across or refuse an overwrite. Nested
                    // submodules are separate changes in the parent Commit tree.
                    cli::run(child.root(), &["checkout", "--no-recurse-submodules", "--detach", target, "--"], None)?;
                }
            } else if std::fs::symlink_metadata(checkout)
                .is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound)
            {
                let mut args = vec!["--literal-pathspecs", "restore", "--worktree", "--no-recurse-submodules"];
                if let Some(rev) = head.as_deref() {
                    args.extend(["--source", rev]);
                }
                args.extend(["--", &rel]);
                cli::run(self.root(), &args, None)?;
            } else if !reset_index {
                return Err(IdeError::invalid(format!("Submodule checkout is unavailable for {rel}")));
            }
        }
        if reset_index {
            if let Some(head) = head {
                cli::run(
                    self.root(),
                    &[
                        "--literal-pathspecs",
                        "restore",
                        "--staged",
                        "--no-recurse-submodules",
                        "--source",
                        &head,
                        "--",
                        &rel,
                    ],
                    None,
                )?;
            } else {
                crate::write::unstage(self, std::slice::from_ref(&path.to_path_buf()))?;
            }
        }
        Ok(())
    }

    /// Updates a single detached checkout. The caller visits every child in parent-first order
    /// so Git does not switch checked-out branches or bypass protection in nested worktrees.
    pub fn update_from_superproject(
        &self,
        parent: &Repo,
        cancel: &CancellationToken,
        on_output: &dyn Fn(String),
    ) -> IdeResult<()> {
        // The superproject's git runs it; the submodule can only restrict what it may do.
        let _parent = parent.execution_scope();
        let _scope = self.execution_scope();
        if !crate::execution_allowed() {
            return Err(IdeError::invalid("Submodule update requires a trusted project"));
        }
        let relative = self
            .root()
            .strip_prefix(parent.root())
            .map_err(|_| IdeError::invalid("The submodule is outside its parent repository"))?;
        let Some((_, target)) = parent.submodule_links()?.into_iter().find(|(path, _)| path == relative) else {
            return Ok(());
        };
        if !parent.initialized_submodules()?.iter().any(|path| path == self.root()) {
            return Err(IdeError::invalid("The submodule worktree is no longer available"));
        }
        let (branch, head) = self.head()?;
        if branch.is_some() {
            return Err(IdeError::invalid("The submodule is now on a branch. Update it again to use its upstream."));
        }
        if head.as_deref() == Some(target.to_string().as_str()) {
            return Ok(());
        }
        if parent.operation()?.is_some() || !crate::write::unmerged_paths(parent)?.is_empty() {
            return Err(IdeError::invalid(
                "Finish the Git operation in the parent repository before updating its submodule",
            ));
        }
        if self.operation()?.is_some() || !crate::write::unmerged_paths(self)?.is_empty() {
            return Err(IdeError::invalid("Finish the Git operation in the submodule before updating it"));
        }
        let path = ide_core::ipc_path::to_ipc(relative);
        preserve::around(self, "Local changes saved before update", || {
            if self.head()?.0.is_some() {
                return Err(IdeError::invalid(
                    "The submodule is now on a branch. Update it again to use its upstream.",
                ));
            }
            cli::run_streaming(
                parent.root(),
                &["-c", "submodule.recurse=false", "--literal-pathspecs", "submodule", "update", "--", &path],
                cancel,
                on_output,
            )
        })
    }
}
