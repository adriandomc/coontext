//! Bottom status bar.
//!
//! Compact one-line readout of the editor state plus a few quick controls:
//!
//! ```text
//! Ln 12, Col 4 │ UTF-8 │ MD │ ● debug.md      Wrap: on │ Indent: [ 4 ▾ ] │ Screenshots: 3
//! ```
//!
//! Left side is informational (cursor position, encoding, file type, dirty
//! indicator, active file name). Right side has interactive controls for
//! word-wrap toggle, indentation picker, and a count of screenshots taken
//! for the active file.
//!
//! The status bar borrows both `Coontext` (for editor state) and `Project`
//! (for the active file's name and screenshot count) so the render is a
//! single atomic snapshot.

use iced::widget::{button, container, pick_list, row, text, Space};
use iced::{Alignment, Element, Length};

use crate::app::message::Message;
use crate::app::state::Coontext;
use crate::core::project::Project;

/// Options offered in the status-bar indentation picker.
const INDENT_CHOICES: &[u8] = &[2, 4, 8];

/// Build the full status bar row.
pub fn view<'a>(state: &'a Coontext, project: &'a Project) -> Element<'a, Message> {
    let s = state.strings();
    let pos = state.editor.cursor.position();
    let dirty = if state.is_dirty { "●" } else { "✓" };
    let active_file_name = project
        .active_file()
        .map(|f| f.name.as_str())
        .unwrap_or("—");
    let shots = project
        .active_file()
        .map(|f| f.screenshot_count)
        .unwrap_or(0);

    let indent_picker = pick_list(
        INDENT_CHOICES,
        Some(state.editor.indent_spaces),
        Message::SetIndentSpaces,
    )
    .text_size(11)
    .padding([2, 6])
    .width(Length::Shrink);

    let wrap_btn = button(
        text(if state.editor.word_wrap {
            s.status_wrap_on
        } else {
            s.status_wrap_off
        })
        .size(11),
    )
    .padding([2, 8])
    .on_press(Message::ToggleWordWrap)
    .style(status_btn_style);

    let content = row![
        text(s.cursor_position(pos.line + 1, pos.column + 1)).size(12),
        divider_dot(),
        text(s.status_encoding).size(12),
        divider_dot(),
        text(s.status_filetype).size(12),
        divider_dot(),
        text(format!("{} {}", dirty, active_file_name)).size(12),
        Space::with_width(Length::Fill),
        wrap_btn,
        divider_dot(),
        text(s.status_indent).size(12),
        indent_picker,
        divider_dot(),
        text(s.screenshots_count(shots as usize)).size(12),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    container(content)
        .width(Length::Fill)
        .padding([6, 12])
        .style(|theme: &iced::Theme| container::Style {
            background: Some(theme.extended_palette().background.strong.color.into()),
            text_color: Some(theme.extended_palette().background.strong.text),
            ..Default::default()
        })
        .into()
}

/// Small vertical bar rendered at 50% alpha — used to group related info
/// segments in the bar without adding visual weight.
fn divider_dot<'a>() -> Element<'a, Message> {
    text("│")
        .size(12)
        .style(|theme: &iced::Theme| text::Style {
            color: Some(
                theme
                    .extended_palette()
                    .background
                    .strong
                    .text
                    .scale_alpha(0.5),
            ),
        })
        .into()
}

fn status_btn_style(theme: &iced::Theme, status: button::Status) -> button::Style {
    let palette = theme.extended_palette();
    let base = button::Style {
        background: Some(palette.background.weak.color.into()),
        text_color: palette.background.strong.text,
        border: iced::Border {
            radius: 4.0.into(),
            ..Default::default()
        },
        ..Default::default()
    };
    match status {
        button::Status::Hovered => button::Style {
            background: Some(palette.primary.weak.color.into()),
            text_color: palette.primary.weak.text,
            ..base
        },
        _ => base,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::project::Project;

    #[test]
    fn view_builds_for_empty_project() {
        // No active file → status bar must show "—" without panicking.
        let project = Project::default();
        let state = Coontext::default();
        let _: Element<Message> = view(&state, &project);
    }

    #[test]
    fn indent_choices_match_config_range() {
        // The `Config::indent_spaces` field is clamped to 1..=16 in
        // `Coontext::new`, but the picker only offers a short list of
        // common values. If a future change widens the picker, the
        // contract still has to include 4 (the default) and must stay
        // monotonic so the pick-list renders in a sensible order.
        assert!(INDENT_CHOICES.contains(&4));
        assert!(INDENT_CHOICES.windows(2).all(|w| w[0] < w[1]));
        for &n in INDENT_CHOICES {
            assert!((1..=16).contains(&n));
        }
    }
}
