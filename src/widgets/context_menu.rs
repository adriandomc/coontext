//! Right-click context menu for the editor.
//!
//! Renders a floating card anchored at the point of the originating
//! right-click. The menu is overlaid by the app's `view()` stack whenever
//! `Coontext::context_menu` is `Some(point)`.
//!
//! Clicks outside the card fall through to a full-screen transparent
//! `mouse_area` that dispatches [`Message::CloseEditorContextMenu`], so the
//! menu dismisses itself exactly like a native OS context menu.
//!
//! Items that require a selection (Copy/Cut) gray out when `has_selection`
//! is false — the behavior is implemented in the item's own button style so
//! it stays consistent with the rest of the app's disabled-button look.

use iced::widget::{button, column, container, mouse_area, row, stack, text, Space};
use iced::{Alignment, Color, Element, Length};

use crate::app::message::Message;
use crate::i18n::Strings;

/// Build the full-screen context-menu overlay anchored at `point`.
///
/// `has_selection` controls whether Copy / Cut items are enabled — the menu
/// always shows them so users know the items exist, but disables them when
/// there's nothing to copy/cut.
///
/// `s` is the active localized string table — used for every item label so
/// the menu follows the user's language preference.
pub fn view(
    point: iced::Point,
    has_selection: bool,
    s: &'static Strings,
) -> Element<'static, Message> {
    let items = column![
        menu_item(s.context_copy, "⌘C", Message::EditorMenuCopy, has_selection),
        menu_item(s.context_cut, "⌘X", Message::EditorMenuCut, has_selection),
        menu_item(s.context_paste, "⌘V", Message::EditorMenuPaste, true),
        separator(),
        menu_item(
            s.context_select_all,
            "⌘A",
            Message::EditorMenuSelectAll,
            true
        ),
    ]
    .spacing(2)
    .padding(4);

    let card = container(items).style(card_style);

    // Position the card by padding a fill-size container — keeps the menu
    // anchored to the (x, y) of the right-click without needing absolute
    // positioning APIs that iced doesn't expose.
    let positioned = container(card)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(iced::Padding {
            top: point.y.max(0.0),
            left: point.x.max(0.0),
            right: 0.0,
            bottom: 0.0,
        });

    // Backdrop catches any click outside the card to dismiss the menu.
    // We convert to `Element` up-front so the `mouse_area` closure inference
    // picks the same Renderer as the rest of the tree (otherwise the type
    // parameter is ambiguous at the `into()` call site).
    let backdrop: Element<'static, Message> = mouse_area(
        container(Space::new(Length::Fill, Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .on_press(Message::CloseEditorContextMenu)
    .into();

    let positioned: Element<'static, Message> = positioned.into();
    stack![backdrop, positioned].into()
}

fn menu_item(
    label: &'static str,
    shortcut: &'static str,
    msg: Message,
    enabled: bool,
) -> Element<'static, Message> {
    let content = row![
        text(label).size(13),
        Space::with_width(Length::Fill),
        text(shortcut)
            .size(11)
            .style(|theme: &iced::Theme| text::Style {
                color: Some(
                    theme
                        .extended_palette()
                        .background
                        .base
                        .text
                        .scale_alpha(0.55),
                ),
            }),
    ]
    .spacing(24)
    .align_y(Alignment::Center);

    let mut btn = button(content)
        .padding([6, 12])
        .width(Length::Fixed(220.0))
        .style(move |theme: &iced::Theme, status: button::Status| {
            item_style(theme, status, enabled)
        });
    if enabled {
        btn = btn.on_press(msg);
    }
    btn.into()
}

fn item_style(theme: &iced::Theme, status: button::Status, enabled: bool) -> button::Style {
    let palette = theme.extended_palette();
    let text_color = if enabled {
        palette.background.base.text
    } else {
        palette.background.base.text.scale_alpha(0.4)
    };
    let bg = match (enabled, status) {
        (true, button::Status::Hovered) => palette.primary.weak.color,
        _ => Color::TRANSPARENT,
    };
    let text_color = if enabled && matches!(status, button::Status::Hovered) {
        palette.primary.weak.text
    } else {
        text_color
    };
    button::Style {
        background: Some(bg.into()),
        text_color,
        border: iced::Border {
            radius: 4.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

fn separator() -> Element<'static, Message> {
    container(Space::new(Length::Fill, Length::Fixed(1.0)))
        .width(Length::Fill)
        .height(Length::Fixed(1.0))
        .style(|theme: &iced::Theme| container::Style {
            background: Some(theme.extended_palette().background.strong.color.into()),
            ..Default::default()
        })
        .into()
}

fn card_style(theme: &iced::Theme) -> container::Style {
    container::Style {
        background: Some(theme.extended_palette().background.base.color.into()),
        border: iced::Border {
            radius: 8.0.into(),
            color: theme.extended_palette().background.strong.color,
            width: 1.0,
        },
        shadow: iced::Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.35),
            offset: iced::Vector::new(0.0, 6.0),
            blur_radius: 18.0,
        },
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn view_builds_enabled_and_disabled() {
        // Smoke test: both branches (with and without selection) must build
        // without panicking so refactors can't accidentally break one arm.
        let s = crate::i18n::Locale::English.strings();
        let _: Element<Message> = view(iced::Point { x: 100.0, y: 80.0 }, true, s);
        let _: Element<Message> = view(iced::Point { x: 100.0, y: 80.0 }, false, s);
        // Also try Spanish to make sure both translation tables are wired in.
        let es = crate::i18n::Locale::Spanish.strings();
        let _: Element<Message> = view(iced::Point { x: 100.0, y: 80.0 }, true, es);
    }

    #[test]
    fn view_clamps_negative_point_to_zero() {
        // Negative coordinates can happen if the window is scrolled or the
        // event comes from an unusual input device. We should build a valid
        // element instead of panicking on a negative `padding` value.
        let s = crate::i18n::Locale::English.strings();
        let _: Element<Message> = view(iced::Point { x: -50.0, y: -10.0 }, true, s);
    }
}
