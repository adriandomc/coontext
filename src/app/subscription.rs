//! Global iced subscription: timers + service event channels + global shortcuts.

use iced::futures::SinkExt;
use iced::keyboard::{self, key::Named, Key};
use iced::{stream, Subscription};
use std::time::Duration;

use crate::app::message::Message;
use crate::app::state::Coontext;
use crate::services::{self, ServiceEvent, TrayMessage};

/// Combine all global event sources into a single subscription.
pub fn global(_state: &Coontext) -> Subscription<Message> {
    // Periodic tick for auto-save, cursor blink, toast expiry.
    let tick = iced::time::every(Duration::from_millis(500)).map(|_| Message::Tick);

    // Services — single subscription with a stable ID so iced only instantiates
    // the stream once for the lifetime of the app.
    let svc = Subscription::run_with_id(
        "coontext/services",
        stream::channel(64, |mut output| async move {
            let Some(mut rx) = services::take_receiver() else {
                // Already taken — nothing to do.
                futures_util::future::pending::<()>().await;
                return;
            };
            while let Some(event) = rx.recv().await {
                let msg = match event {
                    ServiceEvent::Shortcut(s) => Message::Shortcut(s),
                    ServiceEvent::Tray(t) => match t {
                        TrayMessage::Open => Message::TrayOpen,
                        TrayMessage::CaptureRegion => {
                            Message::TriggerCapture(crate::app::CaptureMode::Region)
                        }
                        TrayMessage::CaptureFullScreen => {
                            Message::TriggerCapture(crate::app::CaptureMode::FullScreen)
                        }
                        TrayMessage::OpenSettings => {
                            Message::NavigateTo(crate::app::state::View::Settings)
                        }
                        TrayMessage::Quit => Message::TrayQuit,
                    },
                    ServiceEvent::Menu(action) => Message::Menu(action),
                    ServiceEvent::File(ev) => match ev {
                        crate::services::FileEvent::Modified(p)
                        | crate::services::FileEvent::Created(p)
                        | crate::services::FileEvent::Removed(p) => {
                            Message::FileChangedExternally(p)
                        }
                    },
                };
                if output.send(msg).await.is_err() {
                    break;
                }
            }
        }),
    );

    // App-level keyboard shortcuts (Cmd+S save, etc.)
    let keys = keyboard::on_key_press(|key, modifiers| match (key, modifiers) {
        (Key::Character(c), m) if m.command() && (c == "s" || c == "S") => Some(Message::SaveFile),
        (Key::Character(c), m) if m.command() && (c == "p" || c == "P") => {
            Some(Message::TogglePreview)
        }
        (Key::Character(c), m) if m.command() && (c == "b" || c == "B") => {
            Some(Message::ToggleSidebar)
        }
        (Key::Named(Named::Escape), _) => Some(Message::Escape),
        _ => None,
    });

    Subscription::batch([tick, svc, keys])
}
