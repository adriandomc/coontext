//! Welcome view — project chooser and recent list.

use iced::widget::{button, column, container, row, scrollable, text, Space};
use iced::{Alignment, Element, Font, Length};

use crate::app::message::Message;
use crate::app::state::{Coontext, RecentProject};
use crate::i18n::Strings;
use crate::utils::paths::humanize_home;
use crate::utils::time;
use crate::widgets::icons::{icon_on_primary, icon_on_weak, Icon};

pub fn view(state: &Coontext) -> Element<'_, Message> {
    let s = state.strings();
    let title = text(s.app_name).size(56).font(Font::with_name("Inter"));
    let subtitle = text(s.app_tagline)
        .size(16)
        .style(|theme: &iced::Theme| text::Style {
            color: Some(
                theme
                    .extended_palette()
                    .background
                    .base
                    .text
                    .scale_alpha(0.65),
            ),
        });

    let new_btn = button(
        column![
            icon_on_primary(Icon::FolderPlus, 32.0),
            text(s.welcome_new_project).size(14),
        ]
        .spacing(8)
        .align_x(Alignment::Center),
    )
    .padding([20, 32])
    .on_press(Message::RequestCreateProject)
    .style(primary_button_style);

    let open_btn = button(
        column![
            icon_on_weak(Icon::Folder, 32.0),
            text(s.welcome_open_existing).size(14),
        ]
        .spacing(8)
        .align_x(Alignment::Center),
    )
    .padding([20, 32])
    .on_press(Message::RequestOpenProject)
    .style(secondary_button_style);

    let action_row = row![new_btn, open_btn].spacing(20);

    let recent = recent_section(&state.recent_projects, s);

    let content = column![
        Space::with_height(Length::Fill),
        title,
        subtitle,
        Space::with_height(40),
        action_row,
        Space::with_height(40),
        recent,
        Space::with_height(Length::Fill),
    ]
    .spacing(8)
    .align_x(Alignment::Center)
    .max_width(640);

    container(content)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .padding(48)
        .into()
}

fn recent_section<'a>(recent: &'a [RecentProject], s: &'a Strings) -> Element<'a, Message> {
    if recent.is_empty() {
        return Space::with_height(0).into();
    }
    let header = text(s.welcome_recent)
        .size(14)
        .style(|theme: &iced::Theme| text::Style {
            color: Some(
                theme
                    .extended_palette()
                    .background
                    .base
                    .text
                    .scale_alpha(0.6),
            ),
        });

    let mut list = column![header].spacing(8).width(Length::Fill);
    for entry in recent.iter().take(6) {
        let row = button(
            row![
                text(&entry.name).size(14).width(Length::FillPortion(3)),
                text(humanize_home(&entry.path))
                    .size(12)
                    .width(Length::FillPortion(5))
                    .style(|theme: &iced::Theme| text::Style {
                        color: Some(
                            theme
                                .extended_palette()
                                .background
                                .base
                                .text
                                .scale_alpha(0.5)
                        ),
                    }),
                text(time::relative_es(&entry.last_opened))
                    .size(12)
                    .width(Length::FillPortion(2))
                    .style(|theme: &iced::Theme| text::Style {
                        color: Some(
                            theme
                                .extended_palette()
                                .background
                                .base
                                .text
                                .scale_alpha(0.5)
                        ),
                    }),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        )
        .padding([10, 12])
        .width(Length::Fill)
        .on_press(Message::OpenRecentProject(entry.path.clone()))
        .style(recent_button_style);
        list = list.push(row);
    }

    scrollable(list).height(Length::Shrink).into()
}

fn primary_button_style(theme: &iced::Theme, status: button::Status) -> button::Style {
    let palette = theme.extended_palette();
    let base = button::Style {
        background: Some(iced::Background::Color(palette.primary.strong.color)),
        text_color: palette.primary.strong.text,
        border: iced::Border {
            radius: 12.0.into(),
            ..Default::default()
        },
        ..Default::default()
    };
    match status {
        button::Status::Hovered => button::Style {
            background: Some(iced::Background::Color(palette.primary.base.color)),
            ..base
        },
        _ => base,
    }
}

fn secondary_button_style(theme: &iced::Theme, status: button::Status) -> button::Style {
    let palette = theme.extended_palette();
    let base = button::Style {
        background: Some(iced::Background::Color(palette.background.weak.color)),
        text_color: palette.background.weak.text,
        border: iced::Border {
            radius: 12.0.into(),
            color: palette.background.strong.color,
            width: 1.0,
        },
        ..Default::default()
    };
    match status {
        button::Status::Hovered => button::Style {
            background: Some(iced::Background::Color(palette.background.strong.color)),
            ..base
        },
        _ => base,
    }
}

fn recent_button_style(theme: &iced::Theme, status: button::Status) -> button::Style {
    let palette = theme.extended_palette();
    let base = button::Style {
        background: Some(iced::Background::Color(
            palette.background.weak.color.scale_alpha(0.0),
        )),
        text_color: palette.background.base.text,
        border: iced::Border {
            radius: 8.0.into(),
            ..Default::default()
        },
        ..Default::default()
    };
    match status {
        button::Status::Hovered => button::Style {
            background: Some(iced::Background::Color(palette.background.weak.color)),
            ..base
        },
        _ => base,
    }
}
