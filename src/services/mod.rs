//! OS integration services: tray, global hotkeys, file watcher, platform specifics.
//!
//! All services share a single tokio mpsc channel whose receiver is taken on the
//! first subscription activation. Manager handles (tray icon, hotkey manager) are
//! stored in OnceLocks so they live for the duration of the process.

pub mod menu_events;
pub mod menubar;
pub mod platform;
pub mod shortcuts;
pub mod tray;
pub mod watcher;

use std::path::PathBuf;
use std::sync::OnceLock;

use parking_lot::Mutex;
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};

pub use menubar::MenuAction;
pub use shortcuts::Shortcut;
pub use tray::TrayMessage;
pub use watcher::FileEvent;

/// High-level event emitted by any service and consumed by the iced subscription.
#[derive(Debug, Clone)]
pub enum ServiceEvent {
    Shortcut(Shortcut),
    Tray(TrayMessage),
    Menu(MenuAction),
    File(FileEvent),
}

type Sender = UnboundedSender<ServiceEvent>;
type Receiver = UnboundedReceiver<ServiceEvent>;

static EVENT_SENDER: OnceLock<Sender> = OnceLock::new();
static EVENT_RECEIVER: OnceLock<Mutex<Option<Receiver>>> = OnceLock::new();

/// Initialize all services. Must be called on the main thread in `main()` before
/// the iced runtime takes over (important on macOS for tray-icon and menu-bar
/// initialization).
///
/// This loads the persisted user config (just to read the language preference)
/// so the tray menu and macOS menu bar are built in the right language. The
/// Coontext state is constructed later inside `iced::run_with` and re-loads
/// the config on its own, so this read is purely additive.
///
/// Changing the language at runtime via the settings UI does **not** rebuild
/// these native menus — the user must restart the app for menu bar / tray
/// labels to update. The settings view shows a small note about this.
pub fn initialize() {
    let (tx, rx) = mpsc::unbounded_channel::<ServiceEvent>();
    let _ = EVENT_SENDER.set(tx.clone());
    let _ = EVENT_RECEIVER.set(Mutex::new(Some(rx)));

    platform::init();

    // Resolve the active locale from the persisted config so the tray and
    // menu bar render in the user's preferred language. If the config can't
    // be loaded (first launch, IO error) we fall back to English via the
    // `Language::default()` -> `System` -> sys-locale chain.
    let language = crate::core::config::Config::load()
        .map(|c| c.language)
        .unwrap_or_default();
    let strings = language.resolve().strings();

    // Single forwarder thread that drains `MenuEvent::receiver()` and
    // dispatches events to tray and menubar handlers. Must be started before
    // either `tray::start` or `menubar::start` register their items so no
    // early clicks are dropped, but the registry itself is lazy so ordering
    // between the two builders is flexible.
    menu_events::start_forwarder(tx.clone());

    shortcuts::start(tx.clone());
    tray::start(tx.clone(), strings);
    menubar::start(tx, strings);
}

/// Retrieve the event sender so other code can forward events (e.g. the file watcher
/// started when a project is opened).
pub fn sender() -> Option<Sender> {
    EVENT_SENDER.get().cloned()
}

/// Take the event receiver exactly once. Subsequent calls return `None`.
pub fn take_receiver() -> Option<Receiver> {
    EVENT_RECEIVER.get()?.lock().take()
}

/// Start (or restart) the file watcher for a project directory. Any previous watcher
/// is dropped.
pub fn watch_project(path: PathBuf) {
    if let Some(tx) = sender() {
        watcher::watch(path, tx);
    }
}
