use catppuccin::{PALETTE, Rgb};
use ratatui::style::Color;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    Latte,
    Frappe,
    Macchiato,
    Mocha,
    #[default]
    #[serde(other)]
    Meridian,
}

impl Theme {
    pub const ALL: [Self; 5] = [
        Self::Meridian,
        Self::Latte,
        Self::Frappe,
        Self::Macchiato,
        Self::Mocha,
    ];

    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Meridian => "子午线",
            Self::Latte => "Latte",
            Self::Frappe => "Frappé",
            Self::Macchiato => "Macchiato",
            Self::Mocha => "Mocha",
        }
    }

    pub fn palette(self) -> Palette {
        let flavor = match self {
            Self::Latte => PALETTE.latte,
            Self::Frappe => PALETTE.frappe,
            Self::Macchiato => PALETTE.macchiato,
            Self::Mocha => PALETTE.mocha,
            Self::Meridian => return Palette::MERIDIAN,
        };
        let colors = flavor.colors;
        let foreground = |color: Rgb| {
            if flavor.dark {
                rgb(color)
            } else {
                rgb(Rgb {
                    r: color.r.midpoint(colors.text.rgb.r),
                    g: color.g.midpoint(colors.text.rgb.g),
                    b: color.b.midpoint(colors.text.rgb.b),
                })
            }
        };
        Palette {
            background: rgb(colors.crust.rgb),
            panel: rgb(colors.base.rgb),
            raised: rgb(colors.surface0.rgb),
            border: rgb(colors.surface2.rgb),
            dim: rgb(if flavor.dark {
                colors.overlay0
            } else {
                colors.subtext0
            }
            .rgb),
            muted: rgb(colors.subtext1.rgb),
            text: rgb(colors.text.rgb),
            accent: foreground(colors.teal.rgb),
            warning: foreground(colors.peach.rgb),
            swatches: [
                rgb(colors.text.rgb),
                rgb(colors.teal.rgb),
                rgb(colors.peach.rgb),
            ],
        }
    }
}

pub struct Palette {
    pub background: Color,
    pub panel: Color,
    pub raised: Color,
    pub border: Color,
    pub dim: Color,
    pub muted: Color,
    pub text: Color,
    pub accent: Color,
    pub warning: Color,
    pub swatches: [Color; 3],
}

impl Palette {
    const MERIDIAN: Self = Self {
        background: Color::Rgb(9, 16, 28),
        panel: Color::Rgb(14, 25, 41),
        raised: Color::Rgb(21, 36, 55),
        border: Color::Rgb(43, 65, 88),
        dim: Color::Rgb(86, 117, 144),
        muted: Color::Rgb(145, 168, 189),
        text: Color::Rgb(226, 238, 246),
        accent: Color::Rgb(115, 237, 220),
        warning: Color::Rgb(255, 188, 115),
        swatches: [
            Color::Rgb(226, 238, 246),
            Color::Rgb(115, 237, 220),
            Color::Rgb(255, 188, 115),
        ],
    };
}

fn rgb(color: Rgb) -> Color {
    Color::Rgb(color.r, color.g, color.b)
}
