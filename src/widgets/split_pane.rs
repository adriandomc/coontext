//! Vertical split pane for the editor + preview layout.
//!
//! Iced 0.13 doesn't ship a draggable splitter widget, so this module offers
//! two small helpers instead:
//!
//! - [`vertical_divider`] — a 1-pixel themed rule that matches the rest of
//!   the app's chrome (used between the sidebar and the editor, and between
//!   the editor and the preview pane).
//! - [`horizontal_split`] — glue that lays out two children side-by-side with
//!   a divider between them, optionally using a specific flex ratio.
//!
//! When iced gains a first-class draggable splitter, this module is the
//! single place to swap it in.

use iced::widget::{container, row, Space};
use iced::{Element, Length};

use crate::app::message::Message;

/// A 1-pixel themed vertical rule. Shared by every place in the editor view
/// that needs a subtle column separator.
pub fn vertical_divider<'a>() -> Element<'a, Message> {
    container(Space::new(Length::Fixed(1.0), Length::Fill))
        .width(Length::Fixed(1.0))
        .height(Length::Fill)
        .style(|theme: &iced::Theme| container::Style {
            background: Some(theme.extended_palette().background.strong.color.into()),
            ..Default::default()
        })
        .into()
}

/// A 1-pixel themed horizontal rule. Not currently used anywhere in the
/// editor layout but provided as a symmetric counterpart for future code
/// (e.g. a horizontal preview mode).
pub fn horizontal_divider<'a>() -> Element<'a, Message> {
    container(Space::new(Length::Fill, Length::Fixed(1.0)))
        .width(Length::Fill)
        .height(Length::Fixed(1.0))
        .style(|theme: &iced::Theme| container::Style {
            background: Some(theme.extended_palette().background.strong.color.into()),
            ..Default::default()
        })
        .into()
}

/// Lay out `left` and `right` side-by-side with a [`vertical_divider`] between
/// them.
///
/// The `ratio` argument is a `(left_parts, right_parts)` pair used as fill
/// portions — passing `(1, 1)` produces a 50/50 split, `(1, 2)` gives the
/// right pane twice the width, etc. Pass `None` to let both panes use
/// `Length::Fill` and size themselves via their content.
pub fn horizontal_split<'a>(
    left: Element<'a, Message>,
    right: Element<'a, Message>,
    ratio: Option<(u16, u16)>,
) -> Element<'a, Message> {
    let (left_portion, right_portion) = ratio.unwrap_or((1, 1));
    row![
        container(left).width(Length::FillPortion(left_portion)),
        vertical_divider(),
        container(right).width(Length::FillPortion(right_portion)),
    ]
    .height(Length::Fill)
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::widget::text;

    #[test]
    fn dividers_build() {
        let _: Element<Message> = vertical_divider();
        let _: Element<Message> = horizontal_divider();
    }

    #[test]
    fn horizontal_split_accepts_ratio_and_default() {
        // Equal split.
        let _: Element<Message> =
            horizontal_split(text("left").into(), text("right").into(), Some((1, 1)));
        // Lopsided split.
        let _: Element<Message> =
            horizontal_split(text("left").into(), text("right").into(), Some((1, 3)));
        // Default (None → 1/1).
        let _: Element<Message> = horizontal_split(text("left").into(), text("right").into(), None);
    }
}
