//! Global keyboard shortcuts using `global-hotkey`.
//!
//! The `GlobalHotKeyManager` must outlive the process — dropping it would
//! unregister all the hotkeys. We keep it alive by leaking a box.
//!
//! We intentionally do NOT stash the manager in a `static`. On Windows the
//! underlying `GlobalHotKeyManager` holds a raw HWND (`*mut c_void`), so it's
//! `!Send` and `!Sync`; a shared static would fail to compile there. The
//! manager is write-once anyway — the forwarder thread below only reads
//! events from the `GlobalHotKeyEvent` global crossbeam channel, never the
//! manager itself — so `Box::leak` is the simplest portable fix.
//!
//! Events are polled on a dedicated thread and forwarded to the shared
//! service channel.

use std::collections::HashMap;
use std::thread;
use std::time::Duration;

use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager};
use tokio::sync::mpsc::UnboundedSender;

use super::ServiceEvent;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shortcut {
    CaptureRegion,
    CaptureFullScreen,
    CaptureWindow,
    ToggleApp,
    QuickNote,
}

impl Shortcut {
    pub fn label(self) -> &'static str {
        // These labels are not currently rendered anywhere in the UI — the
        // tray, menu bar, and toolbar all build their own localized strings
        // via `crate::i18n::Strings`. They're kept here as English defaults
        // for any future "customize shortcuts" view; if such a view ships,
        // these need to move into the `Strings` table.
        match self {
            Shortcut::CaptureRegion => "Capture Region",
            Shortcut::CaptureFullScreen => "Capture Screen",
            Shortcut::CaptureWindow => "Capture Window",
            Shortcut::ToggleApp => "Show / Hide",
            Shortcut::QuickNote => "Quick Note",
        }
    }

    /// Human-readable default accelerator.
    ///
    /// These intentionally avoid `Cmd+Shift+3/4/5` because macOS reserves those
    /// for its own Screenshot.app service and will not let any third-party
    /// application receive them via `global-hotkey`.
    pub fn default_accelerator(self) -> &'static str {
        match self {
            Shortcut::CaptureRegion => "⌃⌥⌘R",
            Shortcut::CaptureFullScreen => "⌃⌥⌘F",
            Shortcut::CaptureWindow => "⌃⌥⌘W",
            Shortcut::ToggleApp => "⌃⌥⌘O",
            Shortcut::QuickNote => "⌃⌥⌘N",
        }
    }
}

/// Register the default shortcut set and spawn a forwarding thread.
pub fn start(sender: UnboundedSender<ServiceEvent>) {
    let manager = match GlobalHotKeyManager::new() {
        Ok(m) => m,
        Err(e) => {
            tracing::warn!("global hotkey manager init failed: {e}");
            return;
        }
    };

    // Default binding: Ctrl+Opt+Cmd (Control+Alt+Super) + letter.
    //
    // macOS reserves Cmd+Shift+3/4/5 for Screenshot.app and these cannot be
    // overridden from user space, so we pick a modifier combo that's unused
    // by the OS and common apps. The four modifiers are distinctive enough
    // to avoid collisions with almost any editor or browser shortcut.
    let mods = Modifiers::CONTROL | Modifiers::ALT | Modifiers::SUPER;
    let bindings: Vec<(HotKey, Shortcut)> = vec![
        (HotKey::new(Some(mods), Code::KeyR), Shortcut::CaptureRegion),
        (
            HotKey::new(Some(mods), Code::KeyF),
            Shortcut::CaptureFullScreen,
        ),
        (HotKey::new(Some(mods), Code::KeyW), Shortcut::CaptureWindow),
        (HotKey::new(Some(mods), Code::KeyO), Shortcut::ToggleApp),
        (HotKey::new(Some(mods), Code::KeyN), Shortcut::QuickNote),
    ];

    let mut id_map: HashMap<u32, Shortcut> = HashMap::new();
    for (hotkey, shortcut) in &bindings {
        if let Err(e) = manager.register(*hotkey) {
            tracing::warn!("failed to register hotkey for {:?}: {e}", shortcut);
            continue;
        }
        tracing::info!(
            "registered global hotkey for {:?} ({})",
            shortcut,
            shortcut.default_accelerator()
        );
        id_map.insert(hotkey.id(), *shortcut);
    }

    // Keep the manager alive for the lifetime of the process. See the module
    // doc for why this isn't a `static` — on Windows `GlobalHotKeyManager` is
    // `!Send + !Sync` and would fail to compile there.
    let _: &'static mut GlobalHotKeyManager = Box::leak(Box::new(manager));

    // Forwarder thread — global_hotkey uses a global crossbeam channel.
    thread::spawn(move || {
        let receiver = GlobalHotKeyEvent::receiver();
        loop {
            match receiver.recv_timeout(Duration::from_millis(500)) {
                Ok(event) => {
                    if let Some(shortcut) = id_map.get(&event.id) {
                        tracing::info!("global hotkey fired: {:?}", shortcut);
                        if sender.send(ServiceEvent::Shortcut(*shortcut)).is_err() {
                            break;
                        }
                    } else {
                        tracing::debug!("unknown hotkey id: {}", event.id);
                    }
                }
                Err(err) => {
                    // Both crossbeam and std::mpsc label timeouts with "Timeout".
                    if format!("{err:?}").contains("Timeout") {
                        continue;
                    }
                    break;
                }
            }
        }
    });
}
