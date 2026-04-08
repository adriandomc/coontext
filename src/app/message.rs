//! Iced message type for Coontext.

use std::path::PathBuf;
use std::sync::Arc;

use crate::app::state::{Modal, Toast, View};
use crate::app::theme::AppTheme;
use crate::core::project::Project;
use crate::core::screenshot::CaptureResult;
use crate::i18n::Language;
use crate::services::shortcuts::Shortcut;
use crate::widgets::markdown_editor::EditorAction;

/// All messages the Iced runtime can deliver to `Coontext::update`.
#[derive(Debug, Clone)]
pub enum Message {
    // Navigation
    NavigateTo(View),

    // Project management
    RequestCreateProject,
    RequestOpenProject,
    OpenRecentProject(PathBuf),
    ProjectCreated(Result<Project, Arc<String>>),
    ProjectOpened(Result<Project, Arc<String>>),
    CloseProject,

    // File operations
    RequestNewFile,
    CreateFile(String),
    OpenFile(String),
    SaveFile,
    FileSaved(Result<String, Arc<String>>),
    FileLoaded(Result<(String, String), Arc<String>>), // (file_id, content)
    DeleteFile(String),
    RenameFile {
        file_id: String,
        new_name: String,
    },

    // Editor
    Editor(EditorAction),
    ContentChanged,

    // Screenshot
    TriggerCapture(CaptureMode),
    CaptureCompleted(Result<CaptureResult, Arc<String>>),

    // UI
    TogglePreview,
    ToggleSidebar,
    ResizeSidebar(f32),
    SetTheme(AppTheme),
    SetLanguage(Language),
    SetIndentSpaces(u8),
    ToggleWordWrap,
    EditorScrolled(iced::widget::scrollable::Viewport),

    // Editor context menu
    ShowEditorContextMenu(iced::Point),
    CloseEditorContextMenu,
    EditorMenuCopy,
    EditorMenuCut,
    EditorMenuPaste,
    EditorMenuPasteText(Option<String>),
    EditorMenuSelectAll,

    /// Generic "dismiss any open overlay" — closes the context menu first if
    /// it's open, then the modal. Bound to the Escape key.
    Escape,

    /// One-shot message dispatched at startup to install the macOS menu bar
    /// after iced's event loop has started (`Menu::init_for_nsapp` is a
    /// no-op if called before the NSApplication is fully initialized).
    InstallMenuBar,
    ShowModal(Modal),
    UpdateModal(Modal),
    UpdateModalText(String),
    ConfirmModal,
    OpenRenameModal(String),
    CloseModal,
    ShowToast(Toast),
    DismissToast,

    // System
    Shortcut(Shortcut),
    TrayOpen,
    TrayQuit,
    Menu(crate::services::MenuAction),
    FileChangedExternally(PathBuf),
    WindowFocused,
    WindowUnfocused,

    // Time
    Tick,

    // No-op
    None,
}

#[derive(Debug, Clone, Copy)]
pub enum CaptureMode {
    FullScreen,
    Region,
    Window,
    AllScreens,
}
