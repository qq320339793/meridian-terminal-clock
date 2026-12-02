use std::f64::consts::TAU;

use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

use super::{Palette, line};

const DIGITS: [[&str; 3]; 10] = [
    ["╭─╮", "│ │", "╰─╯"],
    [" ╷ ", " │ ", " ╵ "],
    ["╶─╮", "╭─╯", "╰─╴"],
    ["╶─╮", " ─┤", "╶─╯"],
    ["╷ ╷", "╰─┤", "  ╵"],
    ["╭─╴", "╰─╮", "╶─╯"],
    ["╭─╴", "├─╮", "╰─╯"],
    ["╶─╮", "  │", "  ╵"],
    ["╭─╮", "├─┤", "╰─╯"],
    ["╭─╮", "╰─┤", "╶─╯"],
];

const DOT_DIGITS: [[&str; 5]; 10] = [
    [" ▄▄ ", "█  █", "█  █", "█  █", " ▀▀ "],
    [" ▄█ ", "  █ ", "  █ ", "  █ ", " ▀▀▀"],
    [" ▄▄ ", "▀  █", " ▄▀ ", "█   ", "▀▀▀▀"],
    ["▄▄▄ ", "   █", " ▀▀▄", "   █", "▀▀▀ "],
    ["▄  ▄", "█  █", " ▀▀█", "   █", "   ▀"],
    ["▄▄▄▄", "█   ", "▀▀▀▄", "   █", "▀▀▀ "],
    [" ▄▄▄", "█   ", "█▀▀▄", "█  █", " ▀▀ "],
    ["▄▄▄▄", "   █", "  █ ", " █  ", " ▀  "],
    [" ▄▄ ", "█  █", "▄▀▀▄", "█  █", " ▀▀ "],
    [" ▄▄ ", "█  █", " ▀▀█", "   █", "▀▀▀ "],
];

pub fn digits(frame: &mut Frame, area: Rect, text: &str, accent: Color, palette: &Palette) {
    let large = area.height >= 5 && glyph_width(text, 4) <= usize::from(area.width);
    let digit_width = if large { 4 } else { 3 };
    let height = if large { 5 } else { 3 };
    if area.height < height || glyph_width(text, digit_width) > usize::from(area.width) {
        let simplified = Line::styled(text, Style::new().fg(accent).bold()).centered();
        frame.render_widget(Paragraph::new(simplified), area);
        return;
    }

    let mut rows = Vec::with_capacity(usize::from(height));
    for row in 0..usize::from(height) {
        let mut spans = Vec::new();
        let mut fraction = false;
        for (index, character) in text.chars().enumerate() {
            if index > 0 {
                spans.push(Span::raw(" "));
            }
            let (fragment, color) = match character {
                '0'..='9' => {
                    let digit = character as usize - '0' as usize;
                    let fragment = if large {
                        DOT_DIGITS[digit][row]
                    } else {
                        DIGITS[digit][row]
                    };
                    (fragment, if fraction { palette.dim } else { accent })
                }
                ':' => {
                    let dot = (large && matches!(row, 1 | 3)) || (!large && row == 1);
                    (if dot { "▪" } else { " " }, palette.dim)
                }
                '.' => {
                    fraction = true;
                    (
                        if row + 1 == usize::from(height) {
                            "▪"
                        } else {
                            " "
                        },
                        palette.dim,
                    )
                }
                _ => (" ", palette.muted),
            };
            spans.push(line(fragment, color));
        }
        rows.push(Line::from(spans).centered());
    }
    frame.render_widget(Paragraph::new(rows), area);
}

fn glyph_width(text: &str, digit_width: usize) -> usize {
    text.chars()
        .map(|character| if character.is_ascii_digit() { digit_width } else { 1 } + 1)
        .sum::<usize>()
        .saturating_sub(1)
}

pub fn day_track(width: u16, seconds: u32, markers: &[u32], palette: &Palette) -> Line<'static> {
    let width = usize::from(width.min(60));
    if width == 0 {
        return Line::default();
    }
    let position = |seconds: u32| seconds as usize * width / 86_400;
    let now = position(seconds);
    let mut marked = vec![false; width];
    for seconds in markers {
        if let Some(cell) = marked.get_mut(position(*seconds)) {
            *cell = true;
        }
    }
    Line::from_iter(marked.iter().enumerate().map(|(index, marked)| {
        let is_day = (width / 4..3 * width / 4).contains(&index);
        match (index == now, marked, is_day) {
            (true, _, _) => Span::styled("◆", Style::new().fg(palette.accent).bold()),
            (_, true, _) => line("╋", palette.warning),
            (_, _, true) => line("━", palette.warning),
            _ => line("┄", palette.dim),
        }
    }))
    .centered()
}

pub fn track_labels(width: u16, palette: &Palette) -> Line<'static> {
    let width = usize::from(width.min(60));
    if width < 20 {
        return Line::default();
    }
    let mut labels = vec![' '; width];
    for (offset, label) in [
        (0, "00"),
        (width / 4 - 1, "06"),
        (width / 2 - 1, "12"),
        (width * 3 / 4 - 1, "18"),
        (width - 2, "24"),
    ] {
        for (index, character) in label.chars().enumerate() {
            labels[offset + index] = character;
        }
    }
    Line::from(line(labels.into_iter().collect::<String>(), palette.muted)).centered()
}

pub fn sweep(frame: &mut Frame, area: Rect, fraction: f64, running: bool, palette: &Palette) {
    if area.height < 5 || area.width < 19 {
        let active = (fraction * 30.0) as usize;
        let strip = Line::from_iter((0..30).map(|index| {
            if index == active {
                line(
                    "◆",
                    if running {
                        palette.accent
                    } else {
                        palette.muted
                    },
                )
            } else if index % 5 == 0 {
                line("·", palette.dim)
            } else {
                line("┄", palette.border)
            }
        }))
        .centered();
        frame.render_widget(Paragraph::new(strip), area);
        return;
    }
    let width = 23_u16.min(area.width);
    let height = 7_u16.min(area.height);
    let x = area.x + (area.width - width) / 2;
    let y = area.y + (area.height - height) / 2;
    let center_x = f64::from(width / 2);
    let center_y = f64::from(height / 2);
    let point = |fraction: f64, radius: f64| {
        let angle = fraction * TAU;
        (
            x + (center_x + angle.sin() * center_x * radius).round() as u16,
            y + (center_y - angle.cos() * center_y * radius).round() as u16,
        )
    };
    let buffer = frame.buffer_mut();
    for tick in 0..60 {
        let (x, y) = point(f64::from(tick) / 60.0, 1.0);
        buffer[(x, y)]
            .set_symbol(if tick % 5 == 0 { "·" } else { "⸱" })
            .set_fg(if tick % 5 == 0 {
                palette.muted
            } else {
                palette.border
            });
    }
    for step in 1..=5 {
        let (x, y) = point(fraction, f64::from(step) / 5.0);
        buffer[(x, y)]
            .set_symbol(if step == 5 { "◆" } else { "·" })
            .set_fg(if running { palette.accent } else { palette.dim });
    }
    buffer[(x + width / 2, y + height / 2)]
        .set_symbol("○")
        .set_fg(palette.accent);
}

pub fn timer_bar(width: u16, fraction: f64, finished: bool, palette: &Palette) -> Line<'static> {
    let width = usize::from(width.min(54));
    let active = (fraction.clamp(0.0, 1.0) * width as f64).ceil() as usize;
    let accent = if finished {
        palette.warning
    } else {
        palette.accent
    };
    Line::from_iter((0..width).map(|index| {
        if index < active {
            Span::styled("━", Style::new().fg(accent).bg(palette.panel))
        } else {
            line(
                "┄",
                if finished {
                    palette.warning
                } else {
                    palette.border
                },
            )
        }
    }))
    .centered()
}
