//! Left sidebar with project file tree and actions.
//!
//! Layout, top to bottom:
//!
//! ```text
//! ┌──────────────────────────┐
//! │ <project name>      [ + ]│ ← header
//! ├──────────────────────────┤
//! │ ▶ debug.md       [ ... ] │ ← file_tree::file_list
//! │   notes.md       [ ... ] │
//! │                          │
//! │  📷 Capturas             │ ← file_tree::image_gallery
//! │  [thumb 001.png]         │
//! ├──────────────────────────┤
//! │ ‹ Cerrar proyecto        │ ← close-project link button
//! └──────────────────────────┘
//! ```
//!
//! The file list + gallery are delegated to [`super::file_tree`] so future
//! work can build alternate sidebars (e.g. a bookmarks pane) without
//! duplicating the list rendering.

use iced::widget::{button, column, container, row, scrollable, text};
use iced::{Alignment, Element, Font, Length};

use crate::app::message::Message;
use crate::app::state::Coontext;
use crate::core::project::Project;
use crate::widgets::file_tree;
use crate::widgets::icons::{icon_muted, icon_on_strong, Icon};

/// Build the complete left sidebar for the editor view.
pub fn view<'a>(project: &'a Project, state: &'a Coontext) -> Element<'a, Message> {
    let header = row![
        text(&project.name)
            .size(14)
            .font(Font::with_name("Inter"))
            .width(Length::Fill),
        button(icon_on_strong(Icon::Plus, 14.0))
            .padding([4, 8])
            .on_press(Message::RequestNewFile)
            .style(new_file_btn_style),
    ]
    .align_y(Alignment::Center)
    .padding([8, 8]);

    let files = file_tree::file_list(project);
    let gallery = file_tree::image_gallery(project, state);

    let close = button(
        row![
            icon_muted(Icon::ChevronLeft, 12.0),
            text(state.strings().sidebar_close_project).size(12),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .padding([6, 8])
    .on_press(Message::CloseProject)
    .style(link_button_style);

    let content = column![
        header,
        scrollable(column![files, gallery].spacing(12).width(Length::Fill))
            .height(Length::Fill)
            .width(Length::Fill),
        close,
    ]
    .spacing(8);

    container(content)
        .width(Length::Fixed(state.sidebar_width_or_default()))
        .height(Length::Fill)
        .style(|theme: &iced::Theme| container::Style {
            background: Some(theme.extended_palette().background.weak.color.into()),
            ..Default::default()
        })
        .into()
}

fn new_file_btn_style(theme: &iced::Theme, status: button::Status) -> button::Style {
    let palette = theme.extended_palette();
    let base = button::Style {
        background: Some(palette.background.strong.color.into()),
        text_color: palette.background.strong.text,
        border: iced::Border {
            radius: 6.0.into(),
            ..Default::default()
        },
        ..Default::default()
    };
    match status {
        button::Status::Hovered => button::Style {
            background: Some(palette.primary.base.color.into()),
            text_color: palette.primary.base.text,
            ..base
        },
        _ => base,
    }
}

fn link_button_style(theme: &iced::Theme, status: button::Status) -> button::Style {
    let palette = theme.extended_palette();
    let base = button::Style {
        background: None,
        text_color: palette.background.base.text.scale_alpha(0.7),
        border: iced::Border::default(),
        ..Default::default()
    };
    match status {
        button::Status::Hovered => button::Style {
            text_color: palette.background.base.text,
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
        // A just-created project has zero files — the sidebar must still
        // build the header + empty list + close button without panicking.
        let project = Project::default();
        let state = Coontext::default();
        let _: Element<Message> = view(&project, &state);
    }

    #[test]
    fn view_uses_default_sidebar_width_when_state_width_is_zero() {
        // `Coontext::default` leaves `sidebar_width` at 0.0 so the view
        // would have to fall back on `sidebar_width_or_default()`. This test
        // exercises that branch and guards against a regression where the
        // sidebar collapses to 0 px when the config hasn't been persisted
        // yet.
        let project = Project::default();
        let state = Coontext::default();
        assert_eq!(state.sidebar_width_or_default(), 220.0);
        let _: Element<Message> = view(&project, &state);
    }
}
