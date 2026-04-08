//! Coontext binary entry point.

use iced::window;
use iced::{Font, Size, Task};

use coontext::app::{Coontext, Message};

const INTER_BYTES: &[u8] = include_bytes!("../assets/fonts/InterVariable.ttf");
const JETBRAINS_MONO_BYTES: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf");
const JETBRAINS_MONO_BOLD_BYTES: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Bold.ttf");

fn main() -> iced::Result {
    // Initialize tracing
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    tracing::info!("starting coontext");

    // Must happen on the main thread before iced takes over.
    coontext::services::initialize();

    iced::application(Coontext::title, Coontext::update, Coontext::view)
        .window(window::Settings {
            size: Size::new(1200.0, 800.0),
            min_size: Some(Size::new(800.0, 600.0)),
            position: window::Position::Centered,
            visible: true,
            resizable: true,
            decorations: true,
            ..Default::default()
        })
        .theme(Coontext::theme)
        .subscription(Coontext::subscription)
        .font(INTER_BYTES)
        .font(JETBRAINS_MONO_BYTES)
        .font(JETBRAINS_MONO_BOLD_BYTES)
        .default_font(Font::with_name("Inter"))
        .antialiasing(true)
        .run_with(|| (Coontext::new(), Task::done(Message::InstallMenuBar)))
}

// Keep `Message` in scope so imports are used.
#[allow(dead_code)]
const _MSG_CHECK: Option<Message> = None;
