//! Application state.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use chrono::{DateTime, Utc};

use crate::app::theme::AppTheme;
use crate::core::project::Project;
use crate::i18n::{Language, Locale, Strings};
use crate::widgets::markdown_editor::EditorState;

/// Top-level application state.
#[derive(Debug)]
pub struct Coontext {
    pub view: View,
    pub project: Option<Project>,
    pub recent_projects: Vec<RecentProject>,
    pub editor: EditorState,
    pub current_file_id: Option<String>,
    pub is_dirty: bool,
    pub sidebar_width: f32,
    pub preview_visible: bool,
    pub theme: AppTheme,
    /// User-selected language preference (persisted in config). `System`
    /// resolves to whatever the OS locale prefers; explicit variants override.
    pub language: Language,
    /// Resolved locale derived from `language`. Updated whenever `language`
    /// changes via `Message::SetLanguage`. The view layer reads strings from
    /// `self.strings()` rather than touching this directly.
    pub locale: Locale,
    pub tray_active: bool,
    pub shortcuts_registered: bool,
    pub modal: Option<Modal>,
    pub toast: Option<Toast>,
    pub last_error: Option<Arc<String>>,
    pub last_autosave: Instant,
    /// Most recent absolute Y scroll offset of the editor scrollable, in pixels.
    pub editor_scroll_y: f32,
    /// Most recent visible viewport height of the editor scrollable, in pixels.
    pub editor_viewport_h: f32,
    /// Screen position to render the editor's right-click context menu, if it
    /// is currently open.
    pub context_menu: Option<iced::Point>,
}

impl Default for Coontext {
    fn default() -> Self {
        let language = Language::default();
        let locale = language.resolve();
        Self {
            view: View::default(),
            project: None,
            recent_projects: Vec::new(),
            editor: EditorState::default(),
            current_file_id: None,
            is_dirty: false,
            sidebar_width: 0.0,
            preview_visible: false,
            theme: AppTheme::default(),
            language,
            locale,
            tray_active: false,
            shortcuts_registered: false,
            modal: None,
            toast: None,
            last_error: None,
            last_autosave: Instant::now(),
            editor_scroll_y: 0.0,
            editor_viewport_h: 0.0,
            context_menu: None,
        }
    }
}

/// Which top-level view is showing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Welcome,
    Editor,
    Settings,
}

/// Entry in the recent-projects list.
#[derive(Debug, Clone)]
pub struct RecentProject {
    pub name: String,
    pub path: PathBuf,
    pub last_opened: DateTime<Utc>,
}

/// A modal dialog currently displayed, if any.
#[derive(Debug, Clone)]
pub enum Modal {
    NewProject {
        name: String,
        path: Option<PathBuf>,
    },
    NewFile {
        name: String,
    },
    RenameFile {
        file_id: String,
        name: String,
    },
    Confirm {
        title: String,
        message: String,
        kind: ConfirmKind,
    },
    About,
}

impl Modal {
    /// Get the current text input value for modals that have one.
    pub fn text(&self) -> Option<&str> {
        match self {
            Modal::NewProject { name, .. } => Some(name),
            Modal::NewFile { name } => Some(name),
            Modal::RenameFile { name, .. } => Some(name),
            _ => None,
        }
    }

    /// Produce a copy of this modal with the text field replaced.
    pub fn with_text(&self, new_text: String) -> Self {
        match self {
            Modal::NewProject { path, .. } => Modal::NewProject {
                name: new_text,
                path: path.clone(),
            },
            Modal::NewFile { .. } => Modal::NewFile { name: new_text },
            Modal::RenameFile { file_id, .. } => Modal::RenameFile {
                file_id: file_id.clone(),
                name: new_text,
            },
            other => other.clone(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum ConfirmKind {
    DeleteFile(String),
    CloseProjectUnsaved,
}

/// Transient toast notification.
#[derive(Debug, Clone)]
pub struct Toast {
    pub message: String,
    pub kind: ToastKind,
    pub shown_at: std::time::Instant,
}

#[derive(Debug, Clone, Copy)]
pub enum ToastKind {
    Info,
    Success,
    Warning,
    Error,
}

impl Coontext {
    pub fn sidebar_width_or_default(&self) -> f32 {
        if self.sidebar_width > 0.0 {
            self.sidebar_width
        } else {
            220.0
        }
    }

    /// Look up the active string table for the current locale. This is the
    /// canonical accessor used by every view and widget — `state.strings().foo`
    /// is cheap (one enum match) and always reflects the latest language.
    pub fn strings(&self) -> &'static Strings {
        self.locale.strings()
    }
}
