//! `git bisect`: finding the commit that introduced a change by marking commits good or bad.

use crate::{Repo, cli};
use ide_core::{CancellationToken, IdeError, IdeResult};

/// A running bisect, read from the `refs/bisect` refs and `BISECT_LOG`.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct BisectState {
    /// The branch (or commit, when detached) checked out before the bisect started.
    pub original: Option<String>,
    pub bad: Option<String>,
    pub good: Vec<String>,
    pub skipped: Vec<String>,
    /// Commits that may still be the first bad one; 0 until a good and a bad commit are marked.
    pub remaining: u32,
    /// Roughly how many more commits need testing.
    pub steps: u32,
    /// Found: the first bad commit.
    pub first_bad: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum BisectMark {
    Good,
    Bad,
    Skip,
}

impl BisectMark {
    fn arg(self) -> &'static str {
        match self {
            BisectMark::Good => "good",
            BisectMark::Bad => "bad",
            BisectMark::Skip => "skip",
        }
    }
}

impl Repo {
    fn bisecting(&self) -> IdeResult<bool> {
        Ok(self.operation()?.as_deref() == Some("bisect"))
    }

    fn check_bisect_allowed(&self) -> IdeResult<()> {
        if !crate::execution_allowed() {
            return Err(IdeError::invalid("Bisect requires a trusted project"));
        }
        Ok(())
    }

    /// The running bisect, `None` when there is none.
    pub fn bisect_state(&self, cancel: &CancellationToken) -> IdeResult<Option<BisectState>> {
        let _scope = self.execution_scope();
        self.check_bisect_allowed()?;
        if !self.bisecting()? {
            return Ok(None);
        }
        let [git_dir, common] = self.metadata_dirs()?;
        let read = |name: &str| {
            std::fs::read_to_string(git_dir.join(name)).or_else(|_| std::fs::read_to_string(common.join(name))).ok()
        };
        let original = read("BISECT_START")
            .map(|s| s.trim().trim_start_matches("refs/heads/").to_owned())
            .filter(|s| !s.is_empty());
        let first_bad = read("BISECT_LOG").and_then(|log| {
            log.lines().rev().find_map(|line| {
                // `# first bad commit: [id] …`, newer Git quotes the term: `# first 'bad' commit: [id] …`.
                let rest = line.strip_prefix("# first ")?;
                let (_, id) = rest.split_once(" commit: [")?;
                Some(id.split(']').next()?.to_owned())
            })
        });

        let listed = cli::run_cancellable(
            self.root(),
            &["for-each-ref", "--format=%(refname) %(objectname)", "refs/bisect/"],
            cancel,
        )?;
        let mut state = BisectState { original, first_bad, ..Default::default() };
        for line in String::from_utf8_lossy(&listed.stdout).lines() {
            let Some((name, id)) = line.split_once(' ') else { continue };
            match name.strip_prefix("refs/bisect/") {
                Some("bad") => state.bad = Some(id.to_owned()),
                Some(n) if n.starts_with("good-") => state.good.push(id.to_owned()),
                Some(n) if n.starts_with("skip-") => state.skipped.push(id.to_owned()),
                _ => {}
            }
        }

        if let Some(bad) = &state.bad
            && !state.good.is_empty()
        {
            let mut args = vec!["rev-list", "--bisect-vars", bad.as_str(), "--not"];
            args.extend(state.good.iter().map(String::as_str));
            let vars = cli::run_cancellable(self.root(), &args, cancel)?;
            for line in String::from_utf8_lossy(&vars.stdout).lines() {
                let Some((key, value)) = line.split_once('=') else { continue };
                let value = value.trim_matches('\'').parse().unwrap_or(0);
                match key {
                    "bisect_all" => state.remaining = value,
                    "bisect_steps" => state.steps = value,
                    _ => {}
                }
            }
        }
        Ok(Some(state))
    }

    /// Starts a bisect, optionally with the first bad commit and known good ones.
    pub fn bisect_start(
        &self,
        bad: Option<&str>,
        good: &[String],
        cancel: &CancellationToken,
        on_output: &dyn Fn(String),
    ) -> IdeResult<()> {
        let _scope = self.execution_scope();
        self.check_bisect_allowed()?;
        if let Some(op) = self.operation()? {
            return Err(IdeError::invalid(format!("Finish the {op} before starting a bisect")));
        }
        if bad.is_none() && !good.is_empty() {
            return Err(IdeError::invalid("Mark a bad commit to start from known good ones"));
        }
        let mut args = vec!["bisect", "start"];
        args.extend(bad);
        args.extend(good.iter().map(String::as_str));
        args.push("--");
        cli::run_streaming(self.root(), &args, cancel, on_output)
    }

    /// Marks `commit` (HEAD when `None`) and checks out the next one to test. Starts a bisect when none runs.
    pub fn bisect_mark(
        &self,
        mark: BisectMark,
        commit: Option<&str>,
        cancel: &CancellationToken,
        on_output: &dyn Fn(String),
    ) -> IdeResult<()> {
        let _scope = self.execution_scope();
        self.check_bisect_allowed()?;
        if !self.bisecting()? {
            self.bisect_start(None, &[], cancel, on_output)?;
        }
        let mut args = vec!["bisect", mark.arg()];
        args.extend(commit);
        cli::run_streaming(self.root(), &args, cancel, on_output)
    }

    /// Ends the bisect and checks out what was checked out before it.
    pub fn bisect_reset(&self, cancel: &CancellationToken, on_output: &dyn Fn(String)) -> IdeResult<()> {
        let _scope = self.execution_scope();
        self.check_bisect_allowed()?;
        cli::run_streaming(self.root(), &["bisect", "reset"], cancel, on_output)
    }
}
