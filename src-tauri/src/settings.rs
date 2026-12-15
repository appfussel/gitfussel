use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const MAX_RECENT: usize = 15;
const MAX_MESSAGES: usize = 30;

#[derive(Clone, Debug, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Path to the git executable; empty uses the one on `PATH`.
    pub git_path: String,
    /// Minutes between background fetches; 0 turns them off.
    pub fetch_interval_minutes: u32,
    /// Branches that must not be force-pushed or have their history rewritten.
    pub protected_branches: Vec<String>,
    /// How single repositories change the protected branches, by their root.
    pub project_protection: BTreeMap<String, ProjectProtection>,
    pub recent_repos: Vec<String>,
    pub trusted_repos: Vec<String>,
    pub commit_messages: Vec<String>,
    /// How each repository looks in tabs and lists, by its root.
    pub repo_styles: BTreeMap<String, RepoStyle>,
    /// Other `Name <email>` identities of the user, next to the one in the Git config.
    pub my_identities: Vec<String>,
    /// Command that opens files, e.g. `code` or `idea`; empty opens them with the system's default app.
    pub editor: String,
    /// Looks for a newer release at start; installs it where the app can replace itself, otherwise links to it.
    pub check_for_updates: bool,
}

/// A repository's changes to the global protected branches.
#[derive(Clone, Debug, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct ProjectProtection {
    /// Protected in this repository only.
    pub added: Vec<String>,
    /// Globally protected branches that are not protected in this repository.
    pub lifted: Vec<String>,
}

/// A repository's own look; an empty field keeps the default.
#[derive(Clone, Debug, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct RepoStyle {
    /// The avatar picture as a data URL.
    pub image: String,
    /// CSS color behind the avatar; empty is transparent.
    pub background: String,
    /// CSS color that tints the toolbar.
    pub color: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            git_path: String::new(),
            fetch_interval_minutes: 10,
            protected_branches: vec!["main".into(), "master".into()],
            project_protection: BTreeMap::new(),
            recent_repos: Vec::new(),
            trusted_repos: Vec::new(),
            commit_messages: Vec::new(),
            repo_styles: BTreeMap::new(),
            my_identities: Vec::new(),
            editor: String::new(),
            check_for_updates: true,
        }
    }
}

impl Settings {
    pub fn load(path: &Path) -> Self {
        std::fs::read(path).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        match serde_json::to_vec_pretty(self) {
            Ok(bytes) => {
                if let Err(e) = std::fs::write(path, bytes) {
                    tracing::warn!("failed to save settings: {e}");
                }
            }
            Err(e) => tracing::warn!("failed to serialize settings: {e}"),
        }
    }

    pub fn add_recent(&mut self, root: &str) {
        self.recent_repos.retain(|r| r != root);
        self.recent_repos.insert(0, root.to_owned());
        self.recent_repos.truncate(MAX_RECENT);
    }

    pub fn add_commit_message(&mut self, message: &str) {
        let message = message.trim();
        if message.is_empty() {
            return;
        }
        self.commit_messages.retain(|m| m != message);
        self.commit_messages.insert(0, message.to_owned());
        self.commit_messages.truncate(MAX_MESSAGES);
    }

    pub fn git_executable(&self) -> Option<PathBuf> {
        let path = self.git_path.trim();
        (!path.is_empty()).then(|| PathBuf::from(path))
    }
}
