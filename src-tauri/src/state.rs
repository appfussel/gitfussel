use crate::askpass::AskpassServer;
use crate::settings::Settings;
use ide_core::{CancellationToken, IdeError, IdeResult};
use ide_vcs::Repo;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};

pub struct AppState {
    repos: RwLock<HashMap<String, Arc<Repo>>>,
    settings: Mutex<Settings>,
    settings_path: PathBuf,
    data_dir: PathBuf,
    operation: Mutex<Option<CancellationToken>>,
    pub askpass: Option<AskpassServer>,
}

impl AppState {
    pub fn new(config_dir: &Path, data_dir: PathBuf, askpass: Option<AskpassServer>) -> Self {
        let settings_path = config_dir.join("settings.json");
        let settings = Settings::load(&settings_path);
        ide_vcs::set_default_git_executable(settings.git_executable().as_deref());
        Self {
            repos: RwLock::default(),
            settings: Mutex::new(settings),
            settings_path,
            data_dir,
            operation: Mutex::default(),
            askpass,
        }
    }

    pub fn repo(&self, id: &str) -> IdeResult<Arc<Repo>> {
        self.repos
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .get(id)
            .cloned()
            .ok_or_else(|| IdeError::not_found(format!("repository `{id}` is not open")))
    }

    pub fn insert_repo(&self, id: String, repo: Arc<Repo>) {
        self.repos.write().unwrap_or_else(|e| e.into_inner()).insert(id, repo);
    }

    pub fn remove_repo(&self, id: &str) {
        self.repos.write().unwrap_or_else(|e| e.into_inner()).remove(id);
    }

    pub fn settings(&self) -> Settings {
        self.settings.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Changes the settings and saves them.
    pub fn update_settings<T>(&self, f: impl FnOnce(&mut Settings) -> T) -> T {
        let mut settings = self.settings.lock().unwrap_or_else(|e| e.into_inner());
        let out = f(&mut settings);
        settings.save(&self.settings_path);
        out
    }

    pub fn log_cache_dir(&self) -> PathBuf {
        self.data_dir.join("cache").join("git-log")
    }

    /// Starts a cancellable operation, cancelling the one before it.
    pub fn begin_operation(&self) -> CancellationToken {
        let token = CancellationToken::new();
        if let Some(old) = self.operation.lock().unwrap_or_else(|e| e.into_inner()).replace(token.clone()) {
            old.cancel();
        }
        token
    }

    pub fn cancel_operation(&self) {
        if let Some(token) = self.operation.lock().unwrap_or_else(|e| e.into_inner()).take() {
            token.cancel();
        }
    }
}
