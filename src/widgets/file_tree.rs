//! Project file list widget.
//!
//! Renders the list of markdown files in the currently open project plus a
//! screenshot gallery for the active file. Used by [`super::sidebar`] as the
//! middle section between the header and the "Close project" button.
//!
//! The tree uses a single flat layout (no nesting) because Coontext projects
//! are intentionally flat: one directory holds every `.md` file plus one
//! image subfolder per file. If we ever grow nested folders, this module is
//! where tree nesting would land — the caller already passes the full
//! `Project` so sub-trees would be a local refactor.

use std::path::{Path, PathBuf};

use iced::widget::{button, column, container, image, row, text, Space};
use iced::{Alignment, Color, Element, Length};

use crate::app::message::Message;
use crate::app::state::Coontext;
use crate::core::markdown;
use crate::core::project::Project;
use crate::widgets::icons::{icon_muted, Icon};

/// Build the vertical file list for a project.
///
/// Each entry is a row of `[ open-button | rename-button ]` — clicking the
/// open button activates the file, and the `…` button opens the rename
/// modal. The active file is highlighted with the app's accent color.
pub fn file_list<'a>(project: &'a Project) -> Element<'a, Message> {
    let mut list = column![].spacing(2).padding([0, 8]);
    for f in &project.files {
        let active = f.is_active;
        let id = f.id.clone();
        let label = row![
            text(if active { "▶" } else { " " }).size(12),
            text(&f.name).size(13).width(Length::Fill),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        let open_btn = button(label)
            .padding([6, 8])
            .width(Length::Fill)
            .on_press(Message::OpenFile(id.clone()))
            .style(move |theme: &iced::Theme, status: button::Status| {
                file_btn_style(theme, status, active)
            });

        let rename_btn = button(icon_muted(Icon::More, 14.0))
            .padding([4, 6])
            .on_press(Message::OpenRenameModal(id))
            .style(icon_btn_style);

        list = list.push(
            row![open_btn, rename_btn]
                .spacing(4)
                .align_y(Alignment::Center),
        );
    }
    list.into()
}

/// Build the screenshot thumbnail gallery for the active file.
///
/// Pulls image references straight from the current editor buffer (not the
/// on-disk file) so the gallery updates live as the user edits. Images that
/// can't be resolved to an existing file on disk are silently skipped.
pub fn image_gallery<'a>(project: &'a Project, state: &'a Coontext) -> Element<'a, Message> {
    let refs = markdown::image_refs(&state.editor.content());
    if refs.is_empty() {
        return Space::with_height(0).into();
    }
    let header = row![
        icon_muted(Icon::Camera, 12.0),
        text(state.strings().sidebar_screenshots_section)
            .size(12)
            .style(|theme: &iced::Theme| text::Style {
                color: Some(
                    theme
                        .extended_palette()
                        .background
                        .weak
                        .text
                        .scale_alpha(0.6),
                ),
            }),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let mut gallery = column![header]
        .spacing(6)
        .padding([0, 8])
        .width(Length::Fill);
    for r in refs.iter().take(20) {
        let abs_path = resolve_relative(&project.path, &r.path);
        if abs_path.exists() {
            let thumb = image(image::Handle::from_path(&abs_path))
                .width(Length::Fill)
                .height(Length::Fixed(80.0))
                .content_fit(iced::ContentFit::Cover);
            let caption = text(filename_of(&r.path))
                .size(10)
                .style(|theme: &iced::Theme| text::Style {
                    color: Some(
                        theme
                            .extended_palette()
                            .background
                            .weak
                            .text
                            .scale_alpha(0.7),
                    ),
                });
            let item = container(column![thumb, caption].spacing(2).width(Length::Fill))
                .width(Length::Fill)
                .style(|theme: &iced::Theme| container::Style {
                    background: Some(
                        theme
                            .extended_palette()
                            .background
                            .base
                            .color
                            .scale_alpha(0.3)
                            .into(),
                    ),
                    border: iced::Border {
                        radius: 4.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                });
            gallery = gallery.push(item);
        }
    }
    gallery.into()
}

/// Resolve a markdown-relative image path against the project root.
///
/// `./foo/bar.png` and `foo/bar.png` both resolve to `<project>/foo/bar.png`.
pub fn resolve_relative(project_path: &Path, rel: &str) -> PathBuf {
    let rel = rel.strip_prefix("./").unwrap_or(rel);
    project_path.join(rel)
}

/// Strip the directory components of a path, keeping just the filename for
/// display. Falls back to the full path if the input has no final component.
pub fn filename_of(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string())
}

fn file_btn_style(theme: &iced::Theme, status: button::Status, active: bool) -> button::Style {
    let palette = theme.extended_palette();
    let bg = if active {
        palette.primary.weak.color
    } else {
        Color::TRANSPARENT
    };
    let base = button::Style {
        background: Some(bg.into()),
        text_color: if active {
            palette.primary.weak.text
        } else {
            palette.background.base.text
        },
        border: iced::Border {
            radius: 6.0.into(),
            ..Default::default()
        },
        ..Default::default()
    };
    match status {
        button::Status::Hovered if !active => button::Style {
            background: Some(palette.background.strong.color.into()),
            ..base
        },
        _ => base,
    }
}

fn icon_btn_style(theme: &iced::Theme, status: button::Status) -> button::Style {
    let palette = theme.extended_palette();
    let base = button::Style {
        background: Some(Color::TRANSPARENT.into()),
        text_color: palette.background.base.text.scale_alpha(0.6),
        border: iced::Border {
            radius: 4.0.into(),
            ..Default::default()
        },
        ..Default::default()
    };
    match status {
        button::Status::Hovered => button::Style {
            background: Some(palette.background.strong.color.into()),
            text_color: palette.background.base.text,
            ..base
        },
        _ => base,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn resolve_relative_strips_dot_slash_prefix() {
        let project = PathBuf::from("/tmp/proj");
        assert_eq!(
            resolve_relative(&project, "./debug/001.png"),
            PathBuf::from("/tmp/proj/debug/001.png")
        );
    }

    #[test]
    fn resolve_relative_passes_through_bare_relative_path() {
        let project = PathBuf::from("/tmp/proj");
        assert_eq!(
            resolve_relative(&project, "debug/002.png"),
            PathBuf::from("/tmp/proj/debug/002.png")
        );
    }

    #[test]
    fn filename_of_extracts_leaf() {
        assert_eq!(filename_of("./debug/001.png"), "001.png");
        assert_eq!(filename_of("001.png"), "001.png");
        assert_eq!(filename_of("/abs/path/to/file.png"), "file.png");
    }

    #[test]
    fn filename_of_handles_trailing_slash() {
        // Trailing slashes produce a path whose `file_name()` is the last
        // non-empty segment.
        assert_eq!(filename_of("/abs/dir/"), "dir");
    }

    #[test]
    fn file_list_builds_for_empty_project() {
        use crate::core::project::Project;
        // Build an in-memory Project with zero files — the renderer must
        // handle that without panicking or emitting a non-column root.
        let p = Project::default();
        let _: Element<Message> = file_list(&p);
    }
}
