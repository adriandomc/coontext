//! Editor view — sidebar + custom markdown editor + status bar.
//!
//! This view is a thin composition layer: every section is delegated to a
//! dedicated widget module under [`crate::widgets`]. The heavy lifting —
//! styling, state, geometry — lives in those modules so the editor view
//! stays readable and the components can be reused (or unit-tested) in
//! isolation.

use std::sync::LazyLock;

use iced::widget::scrollable::{self, Direction, Scrollbar};
use iced::widget::{column, container, row};
use iced::{Element, Length};

/// Stable id of the editor scrollable so we can drive it from `update()`
/// (e.g. to scroll the cursor into view).
pub static EDITOR_SCROLL_ID: LazyLock<scrollable::Id> =
    LazyLock::new(|| scrollable::Id::new("coontext-editor-scroll"));

use crate::app::message::Message;
use crate::app::state::Coontext;
use crate::core::project::Project;
use crate::widgets::markdown_editor::MarkdownEditor;
use crate::widgets::split_pane::{horizontal_split, vertical_divider};
use crate::widgets::{markdown_preview, sidebar, status_bar, toolbar};
use iced::widget::text;

pub fn view(state: &Coontext) -> Element<'_, Message> {
    let Some(project) = state.project.as_ref() else {
        return container(text("No project loaded")).into();
    };

    let sidebar = sidebar::view(project, state);
    let editor = editor_pane(state);
    let toolbar = toolbar::view(state.strings());
    let status = status_bar::view(state, project);

    let editor_area: Element<Message> = if state.preview_visible {
        let preview = preview_pane(state, project);
        horizontal_split(editor, preview, Some((1, 1)))
    } else {
        editor
    };

    let main = row![sidebar, vertical_divider(), editor_area].height(Length::Fill);

    column![toolbar, main, status].into()
}

fn preview_pane<'a>(state: &'a Coontext, project: &'a Project) -> Element<'a, Message> {
    let content = state.editor.content();
    let preview: Element<Message> = markdown_preview::view(&content, Some(project.path.clone()));
    container(preview)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|theme: &iced::Theme| container::Style {
            background: Some(theme.extended_palette().background.base.color.into()),
            ..Default::default()
        })
        .into()
}

fn editor_pane<'a>(state: &'a Coontext) -> Element<'a, Message> {
    let editor: Element<Message> = MarkdownEditor::new(&state.editor, Message::Editor)
        .on_context_menu(Message::ShowEditorContextMenu)
        .into();

    // When word wrap is on, we only need vertical scroll because lines reflow
    // to the visible width. When it's off, we need both because long lines
    // overflow horizontally.
    let direction = if state.editor.word_wrap {
        Direction::Vertical(Scrollbar::default())
    } else {
        Direction::Both {
            vertical: Scrollbar::default(),
            horizontal: Scrollbar::default(),
        }
    };

    let scroller = scrollable::Scrollable::with_direction(editor, direction)
        .id(EDITOR_SCROLL_ID.clone())
        .on_scroll(Message::EditorScrolled)
        .width(Length::Fill)
        .height(Length::Fill);

    // Small left padding so the sidebar's vertical scrollbar (which sits at
    // the right edge of the sidebar) doesn't kiss the editor's line-number
    // gutter. The container background extends through the padding so it
    // looks visually continuous with the editor.
    container(scroller)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(iced::Padding {
            top: 0.0,
            right: 0.0,
            bottom: 0.0,
            left: 2.0,
        })
        .style(|theme: &iced::Theme| container::Style {
            background: Some(theme.extended_palette().background.base.color.into()),
            ..Default::default()
        })
        .into()
}
