//! Theme selection and palette.

use serde::{Deserialize, Serialize};

/// User-selectable theme preference.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppTheme {
    #[default]
    System,
    Light,
    Dark,
    Nord,
    GithubLight,
    GithubDark,
}

impl AppTheme {
    pub fn to_iced(self) -> iced::Theme {
        match self {
            AppTheme::System => detect_system(),
            AppTheme::Light => iced::Theme::Light,
            AppTheme::Dark => iced::Theme::Dark,
            AppTheme::Nord => iced::Theme::Nord,
            AppTheme::GithubLight => iced::Theme::GruvboxLight,
            AppTheme::GithubDark => iced::Theme::GruvboxDark,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            AppTheme::System => "System",
            AppTheme::Light => "Light",
            AppTheme::Dark => "Dark",
            AppTheme::Nord => "Nord",
            AppTheme::GithubLight => "GitHub Light",
            AppTheme::GithubDark => "GitHub Dark",
        }
    }

    pub const ALL: [AppTheme; 6] = [
        AppTheme::System,
        AppTheme::Light,
        AppTheme::Dark,
        AppTheme::Nord,
        AppTheme::GithubLight,
        AppTheme::GithubDark,
    ];
}

fn detect_system() -> iced::Theme {
    // dark-light 2.0 returns `Result<Mode, Error>` (previously it returned
    // `Mode` directly with a `Default` variant for unknown). We map an error
    // (platform detection failed, sandboxed environment) or `Unspecified`
    // back to the dark theme, matching the 1.x behavior where `Mode::Default`
    // was lumped in with `Mode::Dark`.
    match dark_light::detect() {
        Ok(dark_light::Mode::Light) => iced::Theme::Light,
        Ok(dark_light::Mode::Dark) | Ok(dark_light::Mode::Unspecified) | Err(_) => {
            iced::Theme::Dark
        }
    }
}
