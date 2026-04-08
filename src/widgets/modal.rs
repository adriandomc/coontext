//! Modal dialog overlay.
//!
//! Renders a centered dismissible card over a dim backdrop. Used by the app's
//! `view()` stack whenever `Coontext::modal` is `Some(_)`.
//!
//! The variants supported match `state::Modal`:
//!
//! - `NewProject` / `NewFile` / `RenameFile` — text-input modals with a
//!   confirm + cancel action row, driven by [`Message::UpdateModalText`] +
//!   [`Message::ConfirmModal`].
//! - `Confirm` — a destructive / informational prompt with a message body.
//! - `About` — a read-only info modal with a single "OK" button.
//!
//! Styling uses the same palette tokens as the rest of the app: the card
//! background is `background.base`, its border is `background.strong`, and
//! the primary confirm button uses `primary.strong` / `primary.base` on
//! hover — matching the welcome screen's primary button.

use iced::widget::{button, column, container, mouse_area, row, stack, text, text_input, Space};
use iced::{Color, Element, Length};

use crate::app::message::Message;
use crate::app::state::Modal;
use crate::i18n::Strings;

/// Build the full-screen modal overlay (backdrop + centered card).
///
/// The backdrop is a `mouse_area` that dispatches [`Message::CloseModal`] on
/// click; the card swallows clicks so clicking inside it never dismisses.
///
/// `s` is the active localized string table — used for every label, button,
/// and placeholder so the modal follows the user's language preference.
pub fn view<'a>(modal: &'a Modal, s: &'a Strings) -> Element<'a, Message> {
    let (title, placeholder, confirm_label) = match modal {
        Modal::NewFile { .. } => (
            s.modal_new_note_title,
            s.modal_new_note_placeholder,
            s.modal_new_note_confirm,
        ),
        Modal::RenameFile { .. } => (
            s.modal_rename_note_title,
            s.modal_rename_note_placeholder,
            s.modal_rename_note_confirm,
        ),
        Modal::NewProject { .. } => (
            s.modal_new_project_title,
            s.modal_new_project_placeholder,
            s.modal_new_project_confirm,
        ),
        Modal::Confirm { title, .. } => (title.as_str(), "", s.modal_about_ok),
        Modal::About => ("", "", s.modal_about_ok),
    };

    // The About modal uses a localized title; the others picked theirs from
    // the match above. Keep the variable explicit so the column-builder reads
    // naturally.
    let title: &str = match modal {
        Modal::About => s.modal_about_title,
        _ => title,
    };

    let value = modal.text().unwrap_or("").to_string();
    let has_text_input = modal.text().is_some();

    let mut card_content = column![text(title).size(18)].spacing(14);

    if has_text_input {
        let input = text_input(placeholder, &value)
            .id(text_input::Id::new("modal-input"))
            .on_input(Message::UpdateModalText)
            .on_submit(Message::ConfirmModal)
            .padding(10)
            .size(14);
        card_content = card_content.push(input);
    }

    if let Modal::Confirm { message, .. } = modal {
        card_content = card_content.push(text(message.as_str()).size(13));
    }

    if let Modal::About = modal {
        // Minimal about block — kept inline rather than reaching into
        // views::settings so the widget has no cross-dependency on views.
        card_content =
            card_content
                .push(text(format!("{} v0.1.0", s.app_name)).size(13).style(
                    |theme: &iced::Theme| text::Style {
                        color: Some(theme.extended_palette().background.base.text),
                    },
                ))
                .push(text(s.app_tagline).size(12).style(|theme: &iced::Theme| {
                    text::Style {
                        color: Some(
                            theme
                                .extended_palette()
                                .background
                                .base
                                .text
                                .scale_alpha(0.65),
                        ),
                    }
                }));
    }

    let confirm_btn = button(text(confirm_label).size(13))
        .padding([8, 16])
        .on_press(Message::ConfirmModal)
        .style(confirm_button_style);

    let cancel_btn = button(text(s.modal_cancel).size(13))
        .padding([8, 16])
        .on_press(Message::CloseModal)
        .style(cancel_button_style);

    // "About" is single-button — everything else gets a cancel + confirm row.
    card_content = match modal {
        Modal::About => card_content.push(row![Space::with_width(Length::Fill), confirm_btn]),
        _ => card_content
            .push(row![Space::with_width(Length::Fill), cancel_btn, confirm_btn].spacing(10)),
    };

    let card = container(card_content)
        .padding(24)
        .width(Length::Fixed(440.0))
        .style(card_container_style);

    // Backdrop: dim the base view and swallow clicks outside the card.
    let backdrop = mouse_area(
        container(Space::new(Length::Fill, Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_: &iced::Theme| container::Style {
                background: Some(Color::from_rgba(0.0, 0.0, 0.0, 0.5).into()),
                ..Default::default()
            }),
    )
    .on_press(Message::CloseModal);

    // Card-on-top of backdrop, centered.
    let centered = container(card)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .width(Length::Fill)
        .height(Length::Fill);

    stack![backdrop, centered].into()
}

fn card_container_style(theme: &iced::Theme) -> container::Style {
    container::Style {
        background: Some(theme.extended_palette().background.base.color.into()),
        border: iced::Border {
            radius: 12.0.into(),
            color: theme.extended_palette().background.strong.color,
            width: 1.0,
        },
        shadow: iced::Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.4),
            offset: iced::Vector::new(0.0, 8.0),
            blur_radius: 32.0,
        },
        ..Default::default()
    }
}

fn confirm_button_style(theme: &iced::Theme, status: button::Status) -> button::Style {
    let palette = theme.extended_palette();
    let base = button::Style {
        background: Some(palette.primary.strong.color.into()),
        text_color: palette.primary.strong.text,
        border: iced::Border {
            radius: 6.0.into(),
            ..Default::default()
        },
        ..Default::default()
    };
    match status {
        button::Status::Hovered => button::Style {
            background: Some(palette.primary.base.color.into()),
            ..base
        },
        _ => base,
    }
}

fn cancel_button_style(theme: &iced::Theme, status: button::Status) -> button::Style {
    let palette = theme.extended_palette();
    let base = button::Style {
        background: Some(palette.background.weak.color.into()),
        text_color: palette.background.weak.text,
        border: iced::Border {
            radius: 6.0.into(),
            ..Default::default()
        },
        ..Default::default()
    };
    match status {
        button::Status::Hovered => button::Style {
            background: Some(palette.background.strong.color.into()),
            ..base
        },
        _ => base,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::state::{ConfirmKind, Modal};

    #[test]
    fn view_builds_for_every_variant() {
        // Smoke test: building an Element for every modal variant must not
        // panic, in both English and Spanish. Exercising both string tables
        // catches any missing translation key at compile time.
        let variants = [
            Modal::NewFile {
                name: "draft".into(),
            },
            Modal::RenameFile {
                file_id: "abc".into(),
                name: "renamed".into(),
            },
            Modal::NewProject {
                name: "proj".into(),
                path: None,
            },
            Modal::Confirm {
                title: "Delete".into(),
                message: "Are you sure?".into(),
                kind: ConfirmKind::DeleteFile("x".into()),
            },
            Modal::About,
        ];
        for m in variants.iter() {
            let _: Element<Message> = view(m, crate::i18n::Locale::English.strings());
            let _: Element<Message> = view(m, crate::i18n::Locale::Spanish.strings());
        }
    }

    #[test]
    fn text_modals_expose_editable_value() {
        // Sanity-check: text-input modals must expose their current value
        // through `modal.text()`, otherwise the view would render an empty
        // field on every keystroke.
        let m = Modal::RenameFile {
            file_id: "f1".into(),
            name: "partial".into(),
        };
        assert_eq!(m.text(), Some("partial"));
        let updated = m.with_text("partial-final".into());
        assert_eq!(updated.text(), Some("partial-final"));
    }

    #[test]
    fn non_text_modals_return_none_for_text() {
        assert!(Modal::About.text().is_none());
        assert!(Modal::Confirm {
            title: "t".into(),
            message: "m".into(),
            kind: ConfirmKind::CloseProjectUnsaved,
        }
        .text()
        .is_none());
    }
}
