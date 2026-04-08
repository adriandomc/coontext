//! Transient toast notification.
//!
//! A single toast is anchored to the bottom-right corner of the window and
//! swallowed by the app's view-layer `stack!` when `Coontext::toast` is
//! `Some(_)`. Each [`ToastKind`] resolves to a themed background + border
//! pair so success / warning / error messages are immediately distinguishable
//! without reading the text.
//!
//! The app's `update()` is responsible for dismissing toasts on a timer via
//! [`Message::DismissToast`]; this widget has no animation or lifecycle of
//! its own.

use iced::widget::{column, container, row, text, Space};
use iced::{Alignment, Color, Element, Length};

use crate::app::message::Message;
use crate::app::state::{Toast, ToastKind};

/// Build the full-screen overlay containing a single bottom-right toast.
///
/// The overlay itself fills the viewport but is transparent everywhere
/// except inside the toast "chip" so it does not block pointer events on
/// the underlying view.
pub fn view(toast: &Toast) -> Element<'_, Message> {
    let (bg, border) = colors_for(toast.kind);

    let toast_box = container(
        text(&toast.message)
            .size(14)
            .style(|_: &iced::Theme| text::Style {
                color: Some(Color::WHITE),
            }),
    )
    .padding([10, 16])
    .style(move |_: &iced::Theme| container::Style {
        background: Some(bg.into()),
        border: iced::Border {
            radius: 8.0.into(),
            color: border,
            width: 1.0,
        },
        ..Default::default()
    });

    container(
        column![
            Space::with_height(Length::Fill),
            row![
                Space::with_width(Length::Fill),
                toast_box,
                Space::with_width(Length::Fixed(20.0)),
            ]
            .align_y(Alignment::End),
            Space::with_height(Length::Fixed(30.0)),
        ]
        .align_x(Alignment::End),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

/// Return (background, border) colors for a toast kind.
///
/// These are the same constants the original inline overlay used. They are
/// intentionally not theme-derived because a toast that blends into the
/// background would be useless — the whole point is to be visually distinct.
pub fn colors_for(kind: ToastKind) -> (Color, Color) {
    match kind {
        ToastKind::Info => (
            Color::from_rgba(0.2, 0.4, 0.8, 0.95),
            Color::from_rgba(0.3, 0.5, 0.9, 1.0),
        ),
        ToastKind::Success => (
            Color::from_rgba(0.15, 0.55, 0.3, 0.95),
            Color::from_rgba(0.25, 0.65, 0.4, 1.0),
        ),
        ToastKind::Warning => (
            Color::from_rgba(0.8, 0.55, 0.1, 0.95),
            Color::from_rgba(0.9, 0.65, 0.2, 1.0),
        ),
        ToastKind::Error => (
            Color::from_rgba(0.75, 0.2, 0.2, 0.95),
            Color::from_rgba(0.85, 0.3, 0.3, 1.0),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_distinct_colors() {
        // Regression check: if a future refactor accidentally aliases two
        // kinds to the same palette, users would lose the visual
        // success/warning/error distinction.
        let info = colors_for(ToastKind::Info);
        let success = colors_for(ToastKind::Success);
        let warning = colors_for(ToastKind::Warning);
        let error = colors_for(ToastKind::Error);

        let all = [info, success, warning, error];
        for (i, a) in all.iter().enumerate() {
            for (j, b) in all.iter().enumerate().skip(i + 1) {
                assert_ne!(a.0, b.0, "variants {i} and {j} share a background color");
                assert_ne!(a.1, b.1, "variants {i} and {j} share a border color");
            }
        }
    }

    #[test]
    fn error_and_warning_use_warm_colors() {
        // Red and orange channels should dominate for error/warning so the
        // colors read as "alert" even for colorblind users who see the UI
        // through a simulation filter.
        let (error_bg, _) = colors_for(ToastKind::Error);
        assert!(
            error_bg.r > error_bg.g && error_bg.r > error_bg.b,
            "error background should be red-dominant"
        );

        let (warn_bg, _) = colors_for(ToastKind::Warning);
        assert!(
            warn_bg.r > warn_bg.b,
            "warning background should lean warm (red > blue)"
        );
    }

    #[test]
    fn view_builds_without_panic() {
        let toast = Toast {
            message: "guardado".into(),
            kind: ToastKind::Success,
            shown_at: std::time::Instant::now(),
        };
        let _: Element<Message> = view(&toast);
    }
}
