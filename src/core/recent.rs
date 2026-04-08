//! Recent projects list, persisted alongside the app config.

use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

const MAX_RECENT: usize = 10;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecentEntry {
    pub name: String,
    pub path: PathBuf,
    pub last_opened: DateTime<Utc>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RecentProjects {
    pub entries: Vec<RecentEntry>,
}

#[derive(Debug, thiserror::Error)]
pub enum RecentError {
    #[error("cannot locate config directory")]
    NoDir,
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
}

impl RecentProjects {
    fn path() -> Result<PathBuf, RecentError> {
        let dirs = ProjectDirs::from("dev", "coontext", "coontext").ok_or(RecentError::NoDir)?;
        Ok(dirs.data_dir().join("recent.json"))
    }

    pub fn load() -> Result<Self, RecentError> {
        let path = Self::path()?;
        if !path.exists() {
            return Ok(Self::default());
        }
        let content = std::fs::read_to_string(&path)?;
        match serde_json::from_str::<Self>(&content) {
            Ok(recent) => Ok(recent),
            Err(e) => {
                // Recent-projects file is corrupt. Preserve it as `.bak` so the
                // user can recover it manually, warn loudly, and fall back to an
                // empty list instead of silently wiping the user's history.
                tracing::warn!(
                    "recent projects parse error at {}: {e}; preserving as .bak and using defaults",
                    path.display()
                );
                let backup = path.with_extension("json.bak");
                if let Err(rename_err) = std::fs::rename(&path, &backup) {
                    tracing::warn!(
                        "failed to back up corrupt recent file to {}: {rename_err}",
                        backup.display()
                    );
                } else {
                    tracing::info!("corrupt recent file preserved at {}", backup.display());
                }
                Ok(Self::default())
            }
        }
    }

    pub fn save(&self) -> Result<(), RecentError> {
        let path = Self::path()?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let content = serde_json::to_string_pretty(self)?;
        std::fs::write(&path, content)?;
        Ok(())
    }

    pub fn touch(&mut self, name: &str, path: &Path) {
        let path = path.to_path_buf();
        self.entries.retain(|e| e.path != path);
        self.entries.insert(
            0,
            RecentEntry {
                name: name.to_string(),
                path,
                last_opened: Utc::now(),
            },
        );
        self.entries.truncate(MAX_RECENT);
    }

    pub fn remove(&mut self, path: &Path) {
        self.entries.retain(|e| e.path != path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn touch_moves_to_front_and_dedups() {
        let mut r = RecentProjects::default();
        let p1 = PathBuf::from("/a");
        let p2 = PathBuf::from("/b");
        r.touch("a", &p1);
        r.touch("b", &p2);
        r.touch("a-again", &p1);
        assert_eq!(r.entries.len(), 2);
        assert_eq!(r.entries[0].path, p1);
        assert_eq!(r.entries[0].name, "a-again");
    }
}
