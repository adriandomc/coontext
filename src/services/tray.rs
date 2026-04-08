//! System tray integration using `tray-icon`.
//!
//! Menu events are NOT handled here directly — they share a single global
//! `MenuEvent::receiver()` with the macOS application menu bar. We register
//! each tray item's handler with [`super::menu_events::register`] and let
//! the shared forwarder thread route events to the service channel.

use tokio::sync::mpsc::UnboundedSender;
use tray_icon::menu::{Menu, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIconBuilder};

use super::menu_events;
use super::ServiceEvent;
use crate::i18n::Strings;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayMessage {
    Open,
    CaptureRegion,
    CaptureFullScreen,
    OpenSettings,
    Quit,
}

const TRAY_ICON_BYTES: &[u8] = include_bytes!("../../assets/icons/tray-icon.png");

pub fn start(_sender: UnboundedSender<ServiceEvent>, s: &'static Strings) {
    let icon = match load_icon() {
        Ok(i) => i,
        Err(e) => {
            tracing::warn!("tray icon load failed: {e}");
            return;
        }
    };

    let menu = Menu::new();
    let open_item = MenuItem::new(s.tray_open, true, None);
    let capture_region = MenuItem::new(s.tray_capture_region, true, None);
    let capture_full = MenuItem::new(s.tray_capture_screen, true, None);
    let settings_item = MenuItem::new(s.tray_settings, true, None);
    let quit_item = MenuItem::new(s.tray_quit, true, None);

    let separator1 = PredefinedMenuItem::separator();
    let separator2 = PredefinedMenuItem::separator();

    if let Err(e) = menu.append(&open_item) {
        tracing::warn!("menu append: {e}");
    }
    let _ = menu.append(&separator1);
    let _ = menu.append(&capture_region);
    let _ = menu.append(&capture_full);
    let _ = menu.append(&separator2);
    let _ = menu.append(&settings_item);
    let _ = menu.append(&quit_item);

    // Route each tray item's clicks to a ServiceEvent::Tray(...) via the
    // shared menu-events forwarder.
    menu_events::register(open_item.id().clone(), || {
        ServiceEvent::Tray(TrayMessage::Open)
    });
    menu_events::register(capture_region.id().clone(), || {
        ServiceEvent::Tray(TrayMessage::CaptureRegion)
    });
    menu_events::register(capture_full.id().clone(), || {
        ServiceEvent::Tray(TrayMessage::CaptureFullScreen)
    });
    menu_events::register(settings_item.id().clone(), || {
        ServiceEvent::Tray(TrayMessage::OpenSettings)
    });
    menu_events::register(quit_item.id().clone(), || {
        ServiceEvent::Tray(TrayMessage::Quit)
    });

    // On macOS, mark the icon as a template so AppKit auto-tints it to match
    // the menu bar appearance (dark glyph on light bars, light glyph on dark
    // bars). The source PNG is solid black with an alpha mask — `setTemplate`
    // ignores the RGB and renders the silhouette in the system foreground.
    // The flag is a no-op on Windows and Linux.
    let tray = match TrayIconBuilder::new()
        .with_tooltip(s.app_name)
        .with_icon(icon)
        .with_icon_as_template(true)
        .with_menu(Box::new(menu))
        .build()
    {
        Ok(t) => t,
        Err(e) => {
            tracing::warn!("tray build failed: {e}");
            return;
        }
    };
    // TrayIcon is !Send (uses Rc internally) so we can't store it in a static
    // Mutex. Instead, leak it so it lives for the full lifetime of the process.
    // This is safe because the main thread owns it until process exit.
    Box::leak(Box::new(tray));
}

fn load_icon() -> Result<Icon, Box<dyn std::error::Error>> {
    let img = image::load_from_memory(TRAY_ICON_BYTES)?;
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    Ok(Icon::from_rgba(rgba.into_raw(), w, h)?)
}
