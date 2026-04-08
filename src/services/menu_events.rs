//! Shared dispatcher for `muda::MenuEvent` receivers.
//!
//! Both the system tray menu and the macOS application menu bar live inside
//! the same crate (`muda`, re-exported via `tray_icon::menu`) and share a
//! single global `MenuEvent::receiver()`. If two independent threads both
//! called `recv()` on that receiver, each fired event would only reach one of
//! them — so tray clicks would randomly fall through to the menubar handler
//! and vice versa.
//!
//! To avoid that, tray and menubar modules register their menu-item IDs here
//! (via [`register`]), and this module owns the one and only forwarder thread
//! that reads the shared receiver and dispatches each event to the correct
//! registered handler. The handler's return value is sent over the services
//! mpsc channel as a [`ServiceEvent`].

use std::collections::HashMap;
use std::sync::OnceLock;
use std::thread;
use std::time::Duration;

use parking_lot::Mutex;
use tokio::sync::mpsc::UnboundedSender;
use tray_icon::menu::{MenuEvent, MenuId};

use super::ServiceEvent;

type Handler = Box<dyn Fn() -> ServiceEvent + Send + Sync>;

static HANDLERS: OnceLock<Mutex<HashMap<MenuId, Handler>>> = OnceLock::new();

fn handlers() -> &'static Mutex<HashMap<MenuId, Handler>> {
    HANDLERS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Register a handler for a menu-item id. When a `MenuEvent` with the given
/// id fires, the closure is invoked and its returned `ServiceEvent` is sent
/// on the services channel. Can be called from any module (tray, menubar,
/// future custom menus) at any time, including after the forwarder thread
/// has started.
pub fn register(id: MenuId, f: impl Fn() -> ServiceEvent + Send + Sync + 'static) {
    handlers().lock().insert(id, Box::new(f));
}

/// Spawn the single forwarder thread that reads `MenuEvent::receiver()` and
/// dispatches each event to the registered handler (if any). Call this once
/// during service initialization.
pub(crate) fn start_forwarder(sender: UnboundedSender<ServiceEvent>) {
    thread::spawn(move || {
        let receiver = MenuEvent::receiver();
        loop {
            match receiver.recv_timeout(Duration::from_millis(500)) {
                Ok(event) => {
                    // Look up the handler, compute the ServiceEvent, then
                    // release the lock before sending so a slow channel
                    // doesn't block other registrations.
                    let svc_event = {
                        let map = handlers().lock();
                        map.get(&event.id).map(|h| h())
                    };
                    if let Some(svc_event) = svc_event {
                        if sender.send(svc_event).is_err() {
                            break;
                        }
                    }
                }
                Err(err) => {
                    // Both crossbeam and std mpsc label timeouts with "Timeout".
                    if format!("{err:?}").contains("Timeout") {
                        continue;
                    }
                    break;
                }
            }
        }
    });
}
