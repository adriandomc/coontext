//! macOS application menu bar — the familiar menu that appears at the top of
//! the screen next to the Apple logo.
//!
//! Implemented on top of `muda` (via `tray_icon::menu`). The Menu is built on
//! the main thread during [`super::initialize`] and installed via
//! `Menu::init_for_nsapp` which tells Cocoa to use it as the application's
//! main menu. Clicks are routed through the shared `menu_events` forwarder
//! just like the tray menu — see that module for the rationale.

use std::cell::RefCell;

use tokio::sync::mpsc::UnboundedSender;
use tray_icon::menu::accelerator::{Accelerator, Code, Modifiers};
use tray_icon::menu::{AboutMetadata, Menu, MenuItem, PredefinedMenuItem, Submenu};

use super::menu_events;
use super::ServiceEvent;
use crate::i18n::Strings;

// The `Menu` type from muda is !Send because it wraps an Rc internally, so
// we can't store it in a plain `static` or `Mutex`. A thread-local on the
// main thread is sufficient — both the build step (during `initialize`) and
// the later `install_for_nsapp` call (from the iced event loop) run on the
// same OS thread.
thread_local! {
    static MAIN_MENU: RefCell<Option<Menu>> = const { RefCell::new(None) };
}

/// Application-level menu actions. Each variant corresponds to one concrete
/// menu item the user can click. The application's `update` method maps them
/// to the appropriate behavior.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    // File menu
    NewProject,
    OpenProject,
    NewFile,
    SaveFile,
    CloseProject,

    // Edit menu
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,

    // View menu
    TogglePreview,
    ToggleSidebar,
    ToggleWordWrap,

    // Capture menu
    CaptureRegion,
    CaptureFullScreen,
    CaptureWindow,

    // App menu
    Preferences,
    Quit,
}

/// Build and install the macOS application menu.
///
/// Must be called on the main thread before (or during) the iced event loop
/// takes over — `init_for_nsapp` eagerly accesses `NSApp()` and sets its
/// mainMenu. Currently called from [`super::initialize`].
///
/// `s` is the active localized string table — every menu / submenu / item
/// label is read from it. Note that this menu is built **once** at startup,
/// so changing the language at runtime via the settings UI requires an app
/// restart for the menu bar labels to update.
pub fn start(_sender: UnboundedSender<ServiceEvent>, s: &'static Strings) {
    let menu = Menu::new();

    // ---- Coontext (app) menu -----------------------------------------------
    let app_submenu = Submenu::new(s.app_name, true);
    let about_metadata = AboutMetadata {
        name: Some(s.app_name.into()),
        version: Some(env!("CARGO_PKG_VERSION").into()),
        short_version: Some(env!("CARGO_PKG_VERSION").into()),
        authors: Some(vec!["Coontext Contributors".into()]),
        comments: Some(s.app_tagline.into()),
        copyright: Some("MIT License".into()),
        license: Some("MIT".into()),
        website: Some("https://github.com/coontext/coontext".into()),
        website_label: Some("coontext".into()),
        credits: None,
        icon: None,
    };
    let about_item = PredefinedMenuItem::about(Some(s.menu_app_about), Some(about_metadata));
    let preferences_item = MenuItem::new(
        s.menu_app_preferences,
        true,
        Some(Accelerator::new(Some(Modifiers::SUPER), Code::Comma)),
    );
    let services_item = PredefinedMenuItem::services(None);
    let hide_item = PredefinedMenuItem::hide(None);
    let hide_others_item = PredefinedMenuItem::hide_others(None);
    let show_all_item = PredefinedMenuItem::show_all(None);
    let quit_item = MenuItem::new(
        s.menu_app_quit,
        true,
        Some(Accelerator::new(Some(Modifiers::SUPER), Code::KeyQ)),
    );

    let _ = app_submenu.append_items(&[
        &about_item,
        &PredefinedMenuItem::separator(),
        &preferences_item,
        &PredefinedMenuItem::separator(),
        &services_item,
        &PredefinedMenuItem::separator(),
        &hide_item,
        &hide_others_item,
        &show_all_item,
        &PredefinedMenuItem::separator(),
        &quit_item,
    ]);

    // ---- File menu ---------------------------------------------------------
    let file_submenu = Submenu::new(s.menu_file, true);
    let new_project = MenuItem::new(
        s.menu_file_new_project,
        true,
        Some(Accelerator::new(
            Some(Modifiers::SUPER | Modifiers::SHIFT),
            Code::KeyN,
        )),
    );
    let open_project = MenuItem::new(
        s.menu_file_open_project,
        true,
        Some(Accelerator::new(Some(Modifiers::SUPER), Code::KeyO)),
    );
    let new_file = MenuItem::new(
        s.menu_file_new_note,
        true,
        Some(Accelerator::new(Some(Modifiers::SUPER), Code::KeyN)),
    );
    let save_file = MenuItem::new(
        s.menu_file_save,
        true,
        Some(Accelerator::new(Some(Modifiers::SUPER), Code::KeyS)),
    );
    let close_project = MenuItem::new(
        s.menu_file_close_project,
        true,
        Some(Accelerator::new(Some(Modifiers::SUPER), Code::KeyW)),
    );
    let _ = file_submenu.append_items(&[
        &new_project,
        &open_project,
        &PredefinedMenuItem::separator(),
        &new_file,
        &save_file,
        &PredefinedMenuItem::separator(),
        &close_project,
    ]);

    // ---- Edit menu ---------------------------------------------------------
    let edit_submenu = Submenu::new(s.menu_edit, true);
    let undo_item = MenuItem::new(
        s.menu_edit_undo,
        true,
        Some(Accelerator::new(Some(Modifiers::SUPER), Code::KeyZ)),
    );
    let redo_item = MenuItem::new(
        s.menu_edit_redo,
        true,
        Some(Accelerator::new(
            Some(Modifiers::SUPER | Modifiers::SHIFT),
            Code::KeyZ,
        )),
    );
    let cut_item = MenuItem::new(
        s.menu_edit_cut,
        true,
        Some(Accelerator::new(Some(Modifiers::SUPER), Code::KeyX)),
    );
    let copy_item = MenuItem::new(
        s.menu_edit_copy,
        true,
        Some(Accelerator::new(Some(Modifiers::SUPER), Code::KeyC)),
    );
    let paste_item = MenuItem::new(
        s.menu_edit_paste,
        true,
        Some(Accelerator::new(Some(Modifiers::SUPER), Code::KeyV)),
    );
    let select_all_item = MenuItem::new(
        s.menu_edit_select_all,
        true,
        Some(Accelerator::new(Some(Modifiers::SUPER), Code::KeyA)),
    );
    let _ = edit_submenu.append_items(&[
        &undo_item,
        &redo_item,
        &PredefinedMenuItem::separator(),
        &cut_item,
        &copy_item,
        &paste_item,
        &PredefinedMenuItem::separator(),
        &select_all_item,
    ]);

    // ---- View menu ---------------------------------------------------------
    let view_submenu = Submenu::new(s.menu_view, true);
    let toggle_preview = MenuItem::new(
        s.menu_view_preview_panel,
        true,
        Some(Accelerator::new(Some(Modifiers::SUPER), Code::KeyP)),
    );
    let toggle_sidebar = MenuItem::new(
        s.menu_view_sidebar,
        true,
        Some(Accelerator::new(Some(Modifiers::SUPER), Code::KeyB)),
    );
    let toggle_wrap = MenuItem::new(
        s.menu_view_word_wrap,
        true,
        Some(Accelerator::new(
            Some(Modifiers::SUPER | Modifiers::ALT),
            Code::KeyZ,
        )),
    );
    let _ = view_submenu.append_items(&[&toggle_preview, &toggle_sidebar, &toggle_wrap]);

    // ---- Capture menu ------------------------------------------------------
    let capture_submenu = Submenu::new(s.menu_capture, true);
    let capture_region = MenuItem::new(
        s.menu_capture_region,
        true,
        Some(Accelerator::new(
            Some(Modifiers::CONTROL | Modifiers::ALT | Modifiers::SUPER),
            Code::KeyR,
        )),
    );
    let capture_full = MenuItem::new(
        s.menu_capture_screen,
        true,
        Some(Accelerator::new(
            Some(Modifiers::CONTROL | Modifiers::ALT | Modifiers::SUPER),
            Code::KeyF,
        )),
    );
    let capture_window = MenuItem::new(
        s.menu_capture_window,
        true,
        Some(Accelerator::new(
            Some(Modifiers::CONTROL | Modifiers::ALT | Modifiers::SUPER),
            Code::KeyW,
        )),
    );
    let _ = capture_submenu.append_items(&[&capture_region, &capture_full, &capture_window]);

    // ---- Window menu -------------------------------------------------------
    // Standard macOS Window menu with minimize/zoom/fullscreen support.
    let window_submenu = Submenu::new(s.menu_window, true);
    let _ = window_submenu.append_items(&[
        &PredefinedMenuItem::minimize(None),
        &PredefinedMenuItem::maximize(None),
        &PredefinedMenuItem::separator(),
        &PredefinedMenuItem::bring_all_to_front(None),
        &PredefinedMenuItem::fullscreen(None),
    ]);

    // ---- Assemble top-level menu ------------------------------------------
    let _ = menu.append_items(&[
        &app_submenu,
        &file_submenu,
        &edit_submenu,
        &view_submenu,
        &capture_submenu,
        &window_submenu,
    ]);

    // Register click handlers for all our custom items. Predefined items
    // (About, Services, Hide, Minimize, Fullscreen, etc.) are handled by
    // AppKit automatically — we don't need to register them.
    menu_events::register(preferences_item.id().clone(), || {
        ServiceEvent::Menu(MenuAction::Preferences)
    });
    menu_events::register(quit_item.id().clone(), || {
        ServiceEvent::Menu(MenuAction::Quit)
    });
    menu_events::register(new_project.id().clone(), || {
        ServiceEvent::Menu(MenuAction::NewProject)
    });
    menu_events::register(open_project.id().clone(), || {
        ServiceEvent::Menu(MenuAction::OpenProject)
    });
    menu_events::register(new_file.id().clone(), || {
        ServiceEvent::Menu(MenuAction::NewFile)
    });
    menu_events::register(save_file.id().clone(), || {
        ServiceEvent::Menu(MenuAction::SaveFile)
    });
    menu_events::register(close_project.id().clone(), || {
        ServiceEvent::Menu(MenuAction::CloseProject)
    });
    menu_events::register(undo_item.id().clone(), || {
        ServiceEvent::Menu(MenuAction::Undo)
    });
    menu_events::register(redo_item.id().clone(), || {
        ServiceEvent::Menu(MenuAction::Redo)
    });
    menu_events::register(cut_item.id().clone(), || {
        ServiceEvent::Menu(MenuAction::Cut)
    });
    menu_events::register(copy_item.id().clone(), || {
        ServiceEvent::Menu(MenuAction::Copy)
    });
    menu_events::register(paste_item.id().clone(), || {
        ServiceEvent::Menu(MenuAction::Paste)
    });
    menu_events::register(select_all_item.id().clone(), || {
        ServiceEvent::Menu(MenuAction::SelectAll)
    });
    menu_events::register(toggle_preview.id().clone(), || {
        ServiceEvent::Menu(MenuAction::TogglePreview)
    });
    menu_events::register(toggle_sidebar.id().clone(), || {
        ServiceEvent::Menu(MenuAction::ToggleSidebar)
    });
    menu_events::register(toggle_wrap.id().clone(), || {
        ServiceEvent::Menu(MenuAction::ToggleWordWrap)
    });
    menu_events::register(capture_region.id().clone(), || {
        ServiceEvent::Menu(MenuAction::CaptureRegion)
    });
    menu_events::register(capture_full.id().clone(), || {
        ServiceEvent::Menu(MenuAction::CaptureFullScreen)
    });
    menu_events::register(capture_window.id().clone(), || {
        ServiceEvent::Menu(MenuAction::CaptureWindow)
    });

    // Stash the menu in a thread-local so `install_for_nsapp` can reach it
    // later from the iced event loop. We defer the actual installation
    // because `Menu::init_for_nsapp` only takes effect once the Cocoa
    // NSApplication is fully initialized — doing it before `iced::run_with`
    // would silently leave the main menu empty.
    MAIN_MENU.with(|cell| {
        *cell.borrow_mut() = Some(menu);
    });
}

/// Install the pre-built application menu as the macOS NSApp main menu.
///
/// Must be called on the main thread, after iced's event loop has taken
/// over. Currently invoked from the initial `Task` returned by `run_with`.
/// On non-macOS platforms this is a no-op.
pub fn install_for_nsapp() {
    #[cfg(target_os = "macos")]
    MAIN_MENU.with(|cell| {
        if let Some(menu) = cell.borrow().as_ref() {
            menu.init_for_nsapp();
            tracing::info!("macOS application menu installed via init_for_nsapp");
        } else {
            tracing::warn!("install_for_nsapp called but menu not built yet");
        }
    });
}
