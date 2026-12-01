use iced::font::Weight;
use iced::theme::Palette;
use iced::widget::{button, checkbox, container, pick_list, rule, text_editor, text_input};
use iced::{Background, Border, Color, Font, Shadow, Theme, Vector};

pub const MEDIUM: Font = Font {
    weight: Weight::Medium,
    ..Font::DEFAULT
};
pub const SEMIBOLD: Font = Font {
    weight: Weight::Semibold,
    ..Font::DEFAULT
};
pub const MONO: Font = Font::MONOSPACE;

pub const APP_BG: Color = Color::from_rgb8(11, 13, 18);
pub const SIDEBAR_BG: Color = Color::from_rgb8(15, 18, 25);
pub const SURFACE: Color = Color::from_rgb8(19, 23, 32);
pub const SURFACE_RAISED: Color = Color::from_rgb8(25, 30, 41);
pub const SURFACE_HOVER: Color = Color::from_rgb8(31, 37, 50);
pub const BORDER: Color = Color::from_rgb8(41, 48, 64);
pub const BORDER_STRONG: Color = Color::from_rgb8(58, 67, 87);
pub const TEXT: Color = Color::from_rgb8(239, 242, 248);
pub const TEXT_MUTED: Color = Color::from_rgb8(139, 149, 168);
pub const TEXT_FAINT: Color = Color::from_rgb8(93, 103, 122);
pub const ACCENT: Color = Color::from_rgb8(124, 92, 252);
pub const ACCENT_HOVER: Color = Color::from_rgb8(142, 116, 255);
pub const ACCENT_DARK: Color = Color::from_rgb8(79, 58, 176);
pub const GREEN: Color = Color::from_rgb8(62, 207, 142);
pub const AMBER: Color = Color::from_rgb8(245, 180, 62);
pub const RED: Color = Color::from_rgb8(255, 91, 124);
pub const BLUE: Color = Color::from_rgb8(82, 166, 255);
pub const CYAN: Color = Color::from_rgb8(70, 207, 226);

pub fn theme() -> Theme {
    Theme::custom(
        "Oxide Graphite",
        Palette {
            background: APP_BG,
            text: TEXT,
            primary: ACCENT,
            success: GREEN,
            warning: AMBER,
            danger: RED,
        },
    )
}

fn border(color: Color, width: f32, radius: f32) -> Border {
    Border {
        color,
        width,
        radius: radius.into(),
    }
}

fn shadow() -> Shadow {
    Shadow {
        color: Color::from_rgba8(0, 0, 0, 0.28),
        offset: Vector::new(0.0, 5.0),
        blur_radius: 18.0,
    }
}

pub fn app_background(_: &Theme) -> container::Style {
    container::Style::default().background(APP_BG).color(TEXT)
}

pub fn sidebar(_: &Theme) -> container::Style {
    container::Style {
        background: Some(SIDEBAR_BG.into()),
        text_color: Some(TEXT),
        border: Border {
            color: BORDER,
            width: 0.0,
            radius: 14.0.into(),
        },
        shadow: shadow(),
        ..container::Style::default()
    }
}

pub fn panel(_: &Theme) -> container::Style {
    container::Style {
        background: Some(SURFACE.into()),
        text_color: Some(TEXT),
        border: border(BORDER, 1.0, 12.0),
        ..container::Style::default()
    }
}

pub fn toolbar(_: &Theme) -> container::Style {
    container::Style {
        background: Some(SURFACE.into()),
        text_color: Some(TEXT),
        border: border(BORDER, 1.0, 10.0),
        shadow: Shadow {
            color: Color::from_rgba8(0, 0, 0, 0.18),
            offset: Vector::new(0.0, 3.0),
            blur_radius: 12.0,
        },
        ..container::Style::default()
    }
}

pub fn inset(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Color::from_rgb8(14, 17, 24).into()),
        text_color: Some(TEXT),
        border: border(BORDER, 1.0, 9.0),
        ..container::Style::default()
    }
}

pub fn badge(_: &Theme) -> container::Style {
    container::Style {
        background: Some(SURFACE_RAISED.into()),
        text_color: Some(TEXT_MUTED),
        border: border(BORDER, 1.0, 20.0),
        ..container::Style::default()
    }
}

pub fn accent_badge(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Color::from_rgba8(124, 92, 252, 0.16).into()),
        text_color: Some(ACCENT_HOVER),
        border: border(Color::from_rgba8(124, 92, 252, 0.35), 1.0, 20.0),
        ..container::Style::default()
    }
}

pub fn notice(_: &Theme) -> container::Style {
    container::Style {
        background: Some(SURFACE_RAISED.into()),
        text_color: Some(TEXT_MUTED),
        border: border(BORDER, 1.0, 8.0),
        ..container::Style::default()
    }
}

pub fn method_badge(color: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(color.scale_alpha(0.14).into()),
        text_color: Some(color),
        border: border(color.scale_alpha(0.34), 1.0, 5.0),
        ..container::Style::default()
    }
}

pub fn status_badge(color: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(color.scale_alpha(0.13).into()),
        text_color: Some(color),
        border: border(color.scale_alpha(0.28), 1.0, 18.0),
        ..container::Style::default()
    }
}

fn button_base(background: Option<Color>, text_color: Color, border_color: Color) -> button::Style {
    button::Style {
        background: background.map(Background::Color),
        text_color,
        border: border(border_color, 1.0, 7.0),
        shadow: Shadow::default(),
        ..button::Style::default()
    }
}

pub fn primary_button(_: &Theme, status: button::Status) -> button::Style {
    match status {
        button::Status::Active => button_base(Some(ACCENT), Color::WHITE, ACCENT),
        button::Status::Hovered => button_base(Some(ACCENT_HOVER), Color::WHITE, ACCENT_HOVER),
        button::Status::Pressed => button_base(Some(ACCENT_DARK), Color::WHITE, ACCENT_DARK),
        button::Status::Disabled => button_base(
            Some(ACCENT.scale_alpha(0.35)),
            Color::WHITE.scale_alpha(0.5),
            ACCENT.scale_alpha(0.2),
        ),
    }
}

pub fn danger_button(_: &Theme, status: button::Status) -> button::Style {
    match status {
        button::Status::Active => {
            button_base(Some(RED.scale_alpha(0.13)), RED, RED.scale_alpha(0.25))
        }
        button::Status::Hovered => {
            button_base(Some(RED.scale_alpha(0.22)), RED, RED.scale_alpha(0.45))
        }
        button::Status::Pressed => {
            button_base(Some(RED.scale_alpha(0.3)), RED, RED.scale_alpha(0.55))
        }
        button::Status::Disabled => button_base(None, TEXT_FAINT, Color::TRANSPARENT),
    }
}

pub fn secondary_button(_: &Theme, status: button::Status) -> button::Style {
    match status {
        button::Status::Active => button_base(Some(SURFACE_RAISED), TEXT_MUTED, BORDER),
        button::Status::Hovered => button_base(Some(SURFACE_HOVER), TEXT, BORDER_STRONG),
        button::Status::Pressed => button_base(Some(SURFACE), TEXT, BORDER_STRONG),
        button::Status::Disabled => button_base(Some(SURFACE), TEXT_FAINT, BORDER.scale_alpha(0.5)),
    }
}

pub fn ghost_button(_: &Theme, status: button::Status) -> button::Style {
    match status {
        button::Status::Active => button_base(None, TEXT_MUTED, Color::TRANSPARENT),
        button::Status::Hovered => button_base(Some(SURFACE_HOVER), TEXT, Color::TRANSPARENT),
        button::Status::Pressed => button_base(Some(SURFACE_RAISED), TEXT, Color::TRANSPARENT),
        button::Status::Disabled => button_base(None, TEXT_FAINT, Color::TRANSPARENT),
    }
}

pub fn active_tab(_: &Theme, status: button::Status) -> button::Style {
    match status {
        button::Status::Active => button_base(Some(SURFACE_RAISED), TEXT, BORDER_STRONG),
        button::Status::Hovered => button_base(Some(SURFACE_HOVER), TEXT, ACCENT.scale_alpha(0.5)),
        button::Status::Pressed => button_base(Some(SURFACE), TEXT, ACCENT),
        button::Status::Disabled => button_base(Some(SURFACE), TEXT_FAINT, BORDER),
    }
}

pub fn inactive_tab(_: &Theme, status: button::Status) -> button::Style {
    match status {
        button::Status::Active => button_base(None, TEXT_MUTED, Color::TRANSPARENT),
        button::Status::Hovered => button_base(Some(SURFACE_RAISED), TEXT, BORDER),
        button::Status::Pressed => button_base(Some(SURFACE), TEXT, BORDER),
        button::Status::Disabled => button_base(None, TEXT_FAINT, Color::TRANSPARENT),
    }
}

pub fn active_segment(_: &Theme, status: button::Status) -> button::Style {
    match status {
        button::Status::Active => button_base(
            Some(ACCENT.scale_alpha(0.14)),
            ACCENT_HOVER,
            ACCENT.scale_alpha(0.28),
        ),
        button::Status::Hovered => button_base(
            Some(ACCENT.scale_alpha(0.2)),
            ACCENT_HOVER,
            ACCENT.scale_alpha(0.45),
        ),
        button::Status::Pressed => {
            button_base(Some(ACCENT.scale_alpha(0.25)), Color::WHITE, ACCENT)
        }
        button::Status::Disabled => button_base(None, TEXT_FAINT, Color::TRANSPARENT),
    }
}

pub fn history_button(_: &Theme, status: button::Status) -> button::Style {
    match status {
        button::Status::Active => button_base(None, TEXT, Color::TRANSPARENT),
        button::Status::Hovered => button_base(Some(SURFACE_RAISED), TEXT, BORDER),
        button::Status::Pressed => button_base(Some(SURFACE_HOVER), TEXT, BORDER_STRONG),
        button::Status::Disabled => button_base(None, TEXT_FAINT, Color::TRANSPARENT),
    }
}

pub fn input(_: &Theme, status: text_input::Status) -> text_input::Style {
    let border_color = match status {
        text_input::Status::Focused { .. } => ACCENT,
        text_input::Status::Hovered => BORDER_STRONG,
        text_input::Status::Active | text_input::Status::Disabled => BORDER,
    };
    text_input::Style {
        background: Background::Color(Color::from_rgb8(13, 16, 23)),
        border: border(border_color, 1.0, 7.0),
        icon: TEXT_MUTED,
        placeholder: TEXT_FAINT,
        value: match status {
            text_input::Status::Disabled => TEXT_FAINT,
            _ => TEXT,
        },
        selection: ACCENT.scale_alpha(0.45),
    }
}

pub fn picker(_: &Theme, status: pick_list::Status) -> pick_list::Style {
    let border_color = match status {
        pick_list::Status::Hovered | pick_list::Status::Opened { .. } => BORDER_STRONG,
        pick_list::Status::Active => BORDER,
    };
    pick_list::Style {
        text_color: TEXT,
        placeholder_color: TEXT_FAINT,
        handle_color: TEXT_MUTED,
        background: Background::Color(Color::from_rgb8(13, 16, 23)),
        border: border(border_color, 1.0, 7.0),
    }
}

pub fn editor(_: &Theme, status: text_editor::Status) -> text_editor::Style {
    let border_color = match status {
        text_editor::Status::Focused { .. } => ACCENT,
        text_editor::Status::Hovered => BORDER_STRONG,
        text_editor::Status::Active | text_editor::Status::Disabled => BORDER,
    };
    text_editor::Style {
        background: Background::Color(Color::from_rgb8(13, 16, 23)),
        border: border(border_color, 1.0, 8.0),
        placeholder: TEXT_FAINT,
        value: match status {
            text_editor::Status::Disabled => TEXT_MUTED,
            _ => TEXT,
        },
        selection: ACCENT.scale_alpha(0.45),
    }
}

pub fn check(_: &Theme, status: checkbox::Status) -> checkbox::Style {
    let (checked, hovered, disabled) = match status {
        checkbox::Status::Active { is_checked } => (is_checked, false, false),
        checkbox::Status::Hovered { is_checked } => (is_checked, true, false),
        checkbox::Status::Disabled { is_checked } => (is_checked, false, true),
    };
    let background = if checked {
        if hovered { ACCENT_HOVER } else { ACCENT }
    } else if hovered {
        SURFACE_HOVER
    } else {
        SURFACE
    };
    checkbox::Style {
        background: Background::Color(if disabled {
            background.scale_alpha(0.5)
        } else {
            background
        }),
        icon_color: Color::WHITE,
        border: border(if checked { ACCENT } else { BORDER_STRONG }, 1.0, 4.0),
        text_color: Some(if disabled { TEXT_FAINT } else { TEXT_MUTED }),
    }
}

pub fn divider(_: &Theme) -> rule::Style {
    rule::Style {
        color: BORDER,
        radius: 1.0.into(),
        fill_mode: rule::FillMode::Full,
        snap: true,
    }
}

pub fn method_color(method: crate::model::HttpMethod) -> Color {
    use crate::model::HttpMethod;
    match method {
        HttpMethod::Get => GREEN,
        HttpMethod::Post => BLUE,
        HttpMethod::Put => AMBER,
        HttpMethod::Patch => CYAN,
        HttpMethod::Delete => RED,
        HttpMethod::Head => Color::from_rgb8(204, 139, 255),
        HttpMethod::Options => TEXT_MUTED,
    }
}

pub fn response_status_color(status: u16) -> Color {
    match status {
        200..=299 => GREEN,
        300..=399 => BLUE,
        400..=499 => AMBER,
        _ => RED,
    }
}
