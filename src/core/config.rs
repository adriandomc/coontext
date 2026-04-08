//! Global application config persisted in the OS config directory.

use std::path::PathBuf;

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

use crate::app::theme::AppTheme;
use crate::i18n::Language;

/// Persisted app-wide settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub theme: AppTheme,
    /// User-selected language. `Language::System` (the default) follows the
    /// OS locale; explicit variants override it.
    #[serde(default)]
    pub language: Language,
    pub last_project: Option<PathBuf>,
    pub preview_visible: bool,
    pub sidebar_width: f32,
    pub show_line_numbers: bool,
    pub show_inline_images: bool,
    pub word_wrap: bool,
    pub editor_font_size: f32,
    pub ui_font_size: f32,
    /// Number of spaces inserted when Tab is pressed in the editor.
    #[serde(default = "default_indent_spaces")]
    pub indent_spaces: u8,
}

fn default_indent_spaces() -> u8 {
    4
}

impl Default for Config {
    fn default() -> Self {
        Self {
            theme: AppTheme::System,
            language: Language::default(),
            last_project: None,
            preview_visible: false,
            sidebar_width: 220.0,
            show_line_numbers: true,
            show_inline_images: true,
            word_wrap: true,
            editor_font_size: 14.0,
            ui_font_size: 14.0,
            indent_spaces: default_indent_spaces(),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("cannot locate config directory")]
    NoDir,
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
}

impl Config {
    pub fn path() -> Result<PathBuf, ConfigError> {
        let dirs = ProjectDirs::from("dev", "coontext", "coontext").ok_or(ConfigError::NoDir)?;
        Ok(dirs.config_dir().join("config.json"))
    }

    pub fn load() -> Result<Self, ConfigError> {
        let path = Self::path()?;
        if !path.exists() {
            return Ok(Self::default());
        }
        let content = std::fs::read_to_string(&path)?;
        match serde_json::from_str::<Self>(&content) {
            Ok(config) => Ok(config),
            Err(e) => {
                // The on-disk config is corrupt (e.g. truncated by a crash mid-write
                // or hand-edited into an invalid state). Preserve the original file
                // by renaming it to `.bak` so the user can recover it manually,
                // log a warning so the regression is visible, and fall back to
                // defaults instead of silently overwriting the user's settings.
                tracing::warn!(
                    "config parse error at {}: {e}; preserving as .bak and using defaults",
                    path.display()
                );
                let backup = path.with_extension("json.bak");
                if let Err(rename_err) = std::fs::rename(&path, &backup) {
                    tracing::warn!(
                        "failed to back up corrupt config to {}: {rename_err}",
                        backup.display()
                    );
                } else {
                    tracing::info!("corrupt config preserved at {}", backup.display());
                }
                Ok(Self::default())
            }
        }
    }

    pub fn save(&self) -> Result<(), ConfigError> {
        let path = Self::path()?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let content = serde_json::to_string_pretty(self)?;
        std::fs::write(&path, content)?;
        Ok(())
    }
}
