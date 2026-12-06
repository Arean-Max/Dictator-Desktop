use std::path::{Path, PathBuf};

use directories::ProjectDirs;

use crate::CoreError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppPaths {
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub models_dir: PathBuf,
}

impl AppPaths {
    pub fn resolve() -> Result<Self, CoreError> {
        let dirs = ProjectDirs::from("org", "dictator", "DictatorDesktop")
            .ok_or_else(|| CoreError::Config("unable to resolve platform directories".into()))?;
        Ok(Self::from_roots(
            dirs.config_dir().to_path_buf(),
            dirs.data_local_dir().to_path_buf(),
            dirs.cache_dir().to_path_buf(),
        ))
    }

    pub fn from_roots(config_dir: PathBuf, data_dir: PathBuf, cache_dir: PathBuf) -> Self {
        let models_dir = data_dir.join("models");
        Self { config_dir, data_dir, cache_dir, models_dir }
    }

    pub fn config_file(&self) -> PathBuf {
        self.config_dir.join("config.json")
    }

    pub fn vault_file(&self) -> PathBuf {
        self.data_dir.join("vault.enc")
    }

    pub fn journal_file(&self) -> PathBuf {
        self.data_dir.join("journal.log")
    }

    pub fn db_file(&self) -> PathBuf {
        self.data_dir.join("state.db")
    }

    pub fn bin_dir(&self) -> PathBuf {
        self.data_dir.join("bin")
    }

    pub fn find_binary(&self, names: &[&str]) -> Option<PathBuf> {
        let exe_suffix = if cfg!(windows) { ".exe" } else { "" };
        for name in names {
            let local = self.bin_dir().join(format!("{name}{exe_suffix}"));
            if local.is_file() {
                return Some(local);
            }
        }
        let path_var = std::env::var_os("PATH")?;
        for dir in std::env::split_paths(&path_var) {
            for name in names {
                let candidate = dir.join(format!("{name}{exe_suffix}"));
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
        None
    }

    pub fn ipc_endpoint(&self) -> String {
        #[cfg(windows)]
        {
            r"\\.\pipe\dictator-desktop".to_string()
        }
        #[cfg(not(windows))]
        {
            self.data_dir.join("dictator.sock").to_string_lossy().into_owned()
        }
    }

    pub fn ensure_dirs(&self) -> Result<(), CoreError> {
        let bin = self.bin_dir();
        for dir in [&self.config_dir, &self.data_dir, &self.cache_dir, &self.models_dir, &bin] {
            ensure_private_dir(dir)?;
        }
        Ok(())
    }
}

fn ensure_private_dir(path: &Path) -> Result<(), CoreError> {
    std::fs::create_dir_all(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}
