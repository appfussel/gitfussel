//! Settings of one repository: its own config values, and housekeeping of its object store.

use crate::{Repo, cli};
use ide_core::{CancellationToken, IdeError, IdeResult};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::path::Path;

/// Where a config value is read from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ConfigScope {
    /// The repository's own `.git/config`.
    Local,
    /// The user's `~/.gitconfig`.
    Global,
}

impl ConfigScope {
    fn flag(self) -> &'static str {
        match self {
            Self::Local => "--local",
            Self::Global => "--global",
        }
    }
}

/// Size of the object store, from `git count-objects -v`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ObjectStats {
    pub loose_objects: u32,
    pub loose_kib: u32,
    pub packed_objects: u32,
    pub packs: u32,
    pub pack_kib: u32,
    /// Files in the object store that are neither objects nor packs.
    pub garbage_kib: u32,
}

impl Repo {
    /// A config value of one scope only; `None` when that scope does not set it.
    pub fn config_get_in(&self, key: &str, scope: ConfigScope) -> IdeResult<Option<String>> {
        let _scope = self.execution_scope();
        let args = ["config", scope.flag(), "--get", "--", key];
        let out = cli::run_raw(self.root(), &args, None)?;
        match out.code {
            Some(0) => Ok(Some(out.stdout_str().trim().to_string())),
            Some(1) if out.stderr.is_empty() => Ok(None),
            _ => Err(cli::failure(&args, &out.stderr, &out.stdout, out.code)),
        }
    }

    /// Sets `key` in this repository's config; `None` or an empty value removes it, so the
    /// global value applies again.
    pub fn config_set_local(&self, key: &str, value: Option<&str>) -> IdeResult<()> {
        let _scope = self.execution_scope();
        match value.map(str::trim).filter(|v| !v.is_empty()) {
            Some(value) => cli::run(self.root(), &["config", "--local", "--", key, value], None).map(drop),
            None => {
                let args = ["config", "--local", "--unset-all", "--", key];
                let out = cli::run_raw(self.root(), &args, None)?;
                // 5: the key was not set.
                match out.code {
                    Some(0 | 5) => Ok(()),
                    _ => Err(cli::failure(&args, &out.stderr, &out.stdout, out.code)),
                }
            }
        }
    }

    pub fn object_stats(&self) -> IdeResult<ObjectStats> {
        let _scope = self.execution_scope();
        let out = cli::run(self.root(), &["count-objects", "-v"], None)?;
        Ok(parse_object_stats(&out.stdout_str()))
    }

    /// `git gc`: packs loose objects and removes unreachable ones older than two weeks.
    pub fn gc(&self, cancel: &CancellationToken, on_output: &dyn Fn(String)) -> IdeResult<()> {
        let _scope = self.execution_scope();
        cli::run_streaming(self.root(), &["gc"], cancel, on_output)
    }

    /// `git prune`: removes all loose objects no branch, tag or reflog reaches, now.
    pub fn prune(&self, cancel: &CancellationToken, on_output: &dyn Fn(String)) -> IdeResult<()> {
        let _scope = self.execution_scope();
        cli::run_streaming(self.root(), &["prune", "--verbose"], cancel, on_output)
    }

    /// Whether `git maintenance start` registered this repository.
    pub fn background_maintenance(&self) -> IdeResult<bool> {
        let _scope = self.execution_scope();
        let args = ["config", "--global", "--get-all", "maintenance.repo"];
        let out = cli::run_raw(self.root(), &args, None)?;
        match out.code {
            Some(0) => Ok(out.stdout_str().lines().any(|line| same_path(line.trim(), self.root()))),
            Some(1) => Ok(false),
            _ => Err(cli::failure(&args, &out.stderr, &out.stdout, out.code)),
        }
    }

    /// Registers this repository for Git's scheduled maintenance, or removes it.
    pub fn set_background_maintenance(
        &self,
        on: bool,
        cancel: &CancellationToken,
        on_output: &dyn Fn(String),
    ) -> IdeResult<()> {
        let _scope = self.execution_scope();
        if !crate::execution_allowed() {
            return Err(IdeError::unavailable("Maintenance requires a trusted project"));
        }
        let args: &[&str] = if on { &["maintenance", "start"] } else { &["maintenance", "unregister"] };
        cli::run_streaming(self.root(), args, cancel, on_output)
    }
}

fn same_path(registered: &str, root: &Path) -> bool {
    let normalize = |p: &str| {
        let p = p.replace('\\', "/");
        let p = p.trim_end_matches('/');
        if cfg!(windows) { p.to_lowercase() } else { p.to_string() }
    };
    normalize(registered) == normalize(&root.to_string_lossy())
}

pub(crate) fn parse_object_stats(text: &str) -> ObjectStats {
    let mut stats = ObjectStats::default();
    for line in text.lines() {
        let Some((key, value)) = line.split_once(':') else { continue };
        let value: u32 = value.trim().parse().unwrap_or(0);
        match key.trim() {
            "count" => stats.loose_objects = value,
            "size" => stats.loose_kib = value,
            "in-pack" => stats.packed_objects = value,
            "packs" => stats.packs = value,
            "size-pack" => stats.pack_kib = value,
            "size-garbage" => stats.garbage_kib = value,
            _ => {}
        }
    }
    stats
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_count_objects() {
        let stats = parse_object_stats(
            "count: 12\nsize: 48\nin-pack: 3400\npacks: 2\nsize-pack: 1024\nprune-packable: 0\ngarbage: 0\nsize-garbage: 0\n",
        );
        assert_eq!(stats.loose_objects, 12);
        assert_eq!(stats.loose_kib, 48);
        assert_eq!(stats.packed_objects, 3400);
        assert_eq!(stats.packs, 2);
        assert_eq!(stats.pack_kib, 1024);
    }

    #[test]
    fn compares_registered_paths() {
        assert!(same_path("/home/me/repo/", Path::new("/home/me/repo")));
        assert!(!same_path("/home/me/repo2", Path::new("/home/me/repo")));
    }
}
