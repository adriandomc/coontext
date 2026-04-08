//! File system watcher using `notify`.
//!
//! A single watcher is kept per session, replaced whenever the project root changes.

use std::path::PathBuf;
use std::sync::OnceLock;

use notify::event::EventKind;
use notify::{Config, RecommendedWatcher, RecursiveMode, Watcher};
use parking_lot::Mutex;
use tokio::sync::mpsc::UnboundedSender;

use super::ServiceEvent;

#[derive(Debug, Clone)]
pub enum FileEvent {
    Modified(PathBuf),
    Created(PathBuf),
    Removed(PathBuf),
}

static WATCHER: OnceLock<Mutex<Option<RecommendedWatcher>>> = OnceLock::new();

/// Start watching a project directory. Replaces any previous watcher.
pub fn watch(path: PathBuf, sender: UnboundedSender<ServiceEvent>) {
    let slot = WATCHER.get_or_init(|| Mutex::new(None));

    let sender_clone = sender.clone();
    let handler = move |res: notify::Result<notify::Event>| match res {
        Ok(event) => {
            let kind = match event.kind {
                EventKind::Modify(_) => Some("m"),
                EventKind::Create(_) => Some("c"),
                EventKind::Remove(_) => Some("r"),
                _ => None,
            };
            if kind.is_none() {
                return;
            }
            for path in event.paths {
                let fe = match kind.unwrap() {
                    "m" => FileEvent::Modified(path),
                    "c" => FileEvent::Created(path),
                    "r" => FileEvent::Removed(path),
                    _ => continue,
                };
                let _ = sender_clone.send(ServiceEvent::File(fe));
            }
        }
        Err(e) => tracing::warn!("watcher error: {e}"),
    };

    match RecommendedWatcher::new(handler, Config::default()) {
        Ok(mut watcher) => {
            if let Err(e) = watcher.watch(&path, RecursiveMode::Recursive) {
                tracing::warn!("watcher start failed: {e}");
            }
            *slot.lock() = Some(watcher);
        }
        Err(e) => {
            tracing::warn!("watcher creation failed: {e}");
        }
    }
}
