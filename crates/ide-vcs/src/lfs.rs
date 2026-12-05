//! Git LFS: tracked files still checked out as pointer files, and pulling their content.

use crate::{Repo, cli};
use ide_core::{CancellationToken, IdeError, IdeResult};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::ffi::OsStr;
use std::io::Read;
use std::path::Path;

const POINTER: &str = "version https://git-lfs.github.com/spec/v1\n";
/// LFS pointer files are a few hundred bytes at most.
const MAX_POINTER: u64 = 1024;

#[derive(Debug, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LfsStatus {
    /// `git lfs` runs.
    pub installed: bool,
    /// LFS-tracked files (repository-relative) whose checkout is still a pointer file.
    pub pointers: Vec<String>,
}

/// What the LFS view shows: the patterns in the root `.gitattributes` and the files they match.
#[derive(Debug, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LfsOverview {
    /// `git lfs` runs.
    pub installed: bool,
    /// The repository's config has the LFS filters (`git lfs install`).
    pub set_up: bool,
    /// Patterns the root `.gitattributes` hands to LFS, in file order.
    pub patterns: Vec<String>,
    pub files: Vec<LfsFile>,
}

#[derive(Debug, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LfsFile {
    /// Repository-relative, with `/`.
    pub path: String,
    /// The checkout is still the pointer file, not the content.
    pub pointer: bool,
    pub size: Option<u64>,
}

const LFS_ATTRIBUTES: &str = "filter=lfs diff=lfs merge=lfs -text";

/// The pattern of a `.gitattributes` line that assigns the LFS filter.
fn lfs_pattern(line: &str) -> Option<&str> {
    let line = line.trim();
    if line.starts_with('#') {
        return None;
    }
    let mut parts = line.split_whitespace();
    let pattern = parts.next()?;
    parts.any(|attr| attr == "filter=lfs").then_some(pattern)
}

impl Repo {
    fn lfs_installed(&self, cancel: &CancellationToken) -> IdeResult<bool> {
        Ok(cli::run_cancellable_raw(self.root(), &["lfs", "version"], cancel)?.code == Some(0))
    }

    pub fn lfs_overview(&self, cancel: &CancellationToken) -> IdeResult<LfsOverview> {
        let _scope = self.execution_scope();
        if !crate::execution_allowed() {
            return Err(IdeError::unavailable("Git LFS requires a trusted project"));
        }
        let attributes = std::fs::read_to_string(self.root().join(".gitattributes")).unwrap_or_default();
        let patterns = attributes.lines().filter_map(lfs_pattern).map(str::to_owned).collect();
        let args = ["-c", "core.quotepath=false", "ls-files", "-z", "--", ":(attr:filter=lfs)"];
        let listed = cli::run_cancellable(self.root(), &args, cancel)?;
        let files = listed
            .stdout
            .split(|&byte| byte == 0)
            .filter_map(|path| std::str::from_utf8(path).ok())
            .filter(|path| !path.is_empty())
            .map(|path| {
                let full = self.root().join(path);
                let pointer = is_pointer(&full);
                let size = if pointer { pointer_size(&full) } else { std::fs::metadata(&full).ok().map(|m| m.len()) };
                LfsFile { path: path.to_owned(), pointer, size }
            })
            .collect();
        Ok(LfsOverview {
            installed: self.lfs_installed(cancel)?,
            set_up: self.config_get("filter.lfs.process")?.is_some(),
            patterns,
            files,
        })
    }

    /// Hands files matching `patterns` to LFS in the root `.gitattributes` (like `git lfs track`),
    /// and sets up the repository's LFS filters when `git lfs` is there and they are missing.
    pub fn lfs_track(
        &self,
        patterns: &[String],
        cancel: &CancellationToken,
        on_output: &dyn Fn(String),
    ) -> IdeResult<()> {
        let _scope = self.execution_scope();
        if !crate::execution_allowed() {
            return Err(IdeError::unavailable("Git LFS requires a trusted project"));
        }
        let path = self.root().join(".gitattributes");
        let mut text = std::fs::read_to_string(&path).unwrap_or_default();
        let mut known: Vec<String> = text.lines().filter_map(lfs_pattern).map(str::to_owned).collect();
        let mut added = false;
        for pattern in patterns.iter().map(|p| p.trim()).filter(|p| !p.is_empty()) {
            if pattern.chars().any(char::is_whitespace) {
                return Err(IdeError::invalid(format!("{pattern}: patterns with spaces are not supported")));
            }
            if known.iter().any(|k| k == pattern) {
                continue;
            }
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
            text.push_str(&format!("{pattern} {LFS_ATTRIBUTES}\n"));
            known.push(pattern.to_owned());
            added = true;
        }
        if added {
            std::fs::write(&path, text)?;
        }
        if self.config_get("filter.lfs.process")?.is_none() && self.lfs_installed(cancel)? {
            cli::run_streaming(self.root(), &["lfs", "install", "--local"], cancel, on_output)?;
        }
        Ok(())
    }

    /// Takes `patterns` out of LFS: removes their lines from the root `.gitattributes` (like `git lfs untrack`).
    pub fn lfs_untrack(&self, patterns: &[String]) -> IdeResult<()> {
        let _scope = self.execution_scope();
        let path = self.root().join(".gitattributes");
        let Ok(text) = std::fs::read_to_string(&path) else { return Ok(()) };
        let kept: Vec<&str> =
            text.lines().filter(|line| !lfs_pattern(line).is_some_and(|p| patterns.iter().any(|q| q == p))).collect();
        let mut out = kept.join("\n");
        if !out.is_empty() {
            out.push('\n');
        }
        Ok(std::fs::write(&path, out)?)
    }

    /// The repository's root `.gitattributes` assigns the LFS filter to some paths.
    pub fn uses_lfs(&self) -> bool {
        std::fs::read_to_string(self.root().join(".gitattributes")).is_ok_and(|text| {
            text.lines().any(|line| !line.trim_start().starts_with('#') && line.contains("filter=lfs"))
        })
    }

    pub fn lfs_status(&self, cancel: &CancellationToken) -> IdeResult<LfsStatus> {
        let _scope = self.execution_scope();
        if !crate::execution_allowed() {
            return Err(IdeError::unavailable("Git LFS requires a trusted project"));
        }
        let args = ["-c", "core.quotepath=false", "ls-files", "-z", "--", ":(attr:filter=lfs)"];
        let listed = cli::run_cancellable(self.root(), &args, cancel)?;
        let pointers: Vec<String> = listed
            .stdout
            .split(|&byte| byte == 0)
            .filter_map(|path| std::str::from_utf8(path).ok())
            .filter(|path| !path.is_empty() && is_pointer(&self.root().join(path)))
            .map(str::to_owned)
            .collect();
        let installed =
            !pointers.is_empty() && cli::run_cancellable_raw(self.root(), &["lfs", "version"], cancel)?.code == Some(0);
        Ok(LfsStatus { installed, pointers })
    }

    /// Downloads the LFS objects of the checked-out commit and replaces the pointer files,
    /// first setting up the repository's LFS filters and hooks when no Git config has them.
    pub fn pull_lfs(&self, cancel: &CancellationToken, on_output: &dyn Fn(String)) -> IdeResult<()> {
        let _scope = self.execution_scope();
        if !crate::execution_allowed() {
            return Err(IdeError::unavailable("Git LFS requires a trusted project"));
        }
        // git-lfs prints progress only to a terminal.
        let env = [("GIT_LFS_FORCE_PROGRESS", OsStr::new("1"))];
        if self.config_get("filter.lfs.process")?.is_none() {
            // It sets the filters before the hooks, so an existing hook (husky…) only costs the hooks.
            if let Err(error) =
                cli::run_streaming_env(self.root(), &["lfs", "install", "--local"], &env, cancel, on_output)
            {
                if self.config_get("filter.lfs.process")?.is_none() {
                    return Err(error);
                }
                on_output(error.message);
            }
        }
        cli::run_streaming_env(self.root(), &["lfs", "pull"], &env, cancel, on_output)
    }
}

/// The size of the content a pointer file stands for.
fn pointer_size(path: &Path) -> Option<u64> {
    let text = std::fs::read_to_string(path).ok()?;
    text.lines().find_map(|line| line.strip_prefix("size ")?.trim().parse().ok())
}

/// The LFS pointer format: the version line, then `oid sha256:…` and `size …`.
fn is_pointer(path: &Path) -> bool {
    let mut text = String::new();
    std::fs::metadata(path).is_ok_and(|meta| meta.is_file() && meta.len() <= MAX_POINTER)
        && std::fs::File::open(path).and_then(|mut file| file.read_to_string(&mut text)).is_ok()
        && text.starts_with(POINTER)
        && text.contains("\noid sha256:")
        && text.contains("\nsize ")
}
