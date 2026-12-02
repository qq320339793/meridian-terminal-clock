mod art;
mod overlays;
mod pages;

use std::time::Instant;

use jiff::ZonedDateTime;
use ratatui::{
    Frame,
    crossterm::event::{KeyCode, MouseButton, MouseEvent, MouseEventKind},
    layout::{Constraint, Layout, Position, Rect},
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph},
};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use crate::{
    app::{App, MouseAction, Page},
    clock::TimerPhase,
    theme::Palette,
};

const BUTTON_HEIGHT: u16 = 3;

#[derive(Default)]
pub struct MouseTargets {
    clicks: Vec<(Rect, MouseAction)>,
    wheels: Vec<Rect>,
}

impl MouseTargets {
    fn click(&mut self, area: Rect, action: MouseAction) {
        if !area.is_empty() {
            self.clicks.push((area, action));
        }
    }

    fn scroll(&mut self, area: Rect) {
        if !area.is_empty() {
            self.wheels.push(area);
        }
    }

    pub fn action(&self, event: MouseEvent) -> Option<MouseAction> {
        let position = Position::new(event.column, event.row);
        match event.kind {
            MouseEventKind::Down(MouseButton::Left) => self
                .clicks
                .iter()
                .rev()
                .find_map(|(area, action)| area.contains(position).then_some(*action)),
            MouseEventKind::ScrollUp | MouseEventKind::ScrollDown
                if self.wheels.iter().any(|area| area.contains(position)) =>
            {
                Some(MouseAction::Key(
                    if event.kind == MouseEventKind::ScrollUp {
                        KeyCode::Up
                    } else {
                        KeyCode::Down
                    },
                ))
            }
            _ => None,
        }
    }
}

#[derive(Default)]
pub struct RenderedFrame {
    pub mouse: MouseTargets,
    pub notice_visible: bool,
}

pub fn draw(frame: &mut Frame, app: &App, wall: &ZonedDateTime, now: Instant) -> RenderedFrame {
    let mut mouse = MouseTargets::default();
    let has_notice = !app.notices.is_empty();
    let palette = &app.theme().palette();
    let screen = frame.area();
    frame.render_widget(
        Block::new().style(Style::new().bg(palette.background).fg(palette.text)),
        screen,
    );
    if screen.width < 56 || screen.height < 20 {
        let message = Paragraph::new(vec![
            Line::styled("子午线", Style::new().fg(palette.accent).bold()).centered(),
            Line::styled("请将终端扩大到 56 × 20", Style::new().fg(palette.text)).centered(),
        ]);
        frame.render_widget(message, centered(screen, screen.width, 2));
        let notice = "有到时提醒 · Enter 确认";
        let notice_visible =
            has_notice && screen.height > 2 && usize::from(screen.width) >= notice.width();
        if notice_visible {
            let message = Paragraph::new(notice).style(Style::new().fg(palette.warning));
            frame.render_widget(message, row(screen, 0));
        }
        return RenderedFrame {
            mouse,
            notice_visible,
        };
    }

    let area = centered(
        screen,
        screen.width.saturating_sub(2).min(136),
        screen.height.min(42),
    );
    let [heading, tabs, body, footer] = Layout::vertical([
        Constraint::Length(2),
        Constraint::Length(BUTTON_HEIGHT),
        Constraint::Min(0),
        Constraint::Length(BUTTON_HEIGHT + u16::from(app.storage_warning.is_some())),
    ])
    .areas(area);
    header(frame, heading, tabs, wall, app.page, palette, &mut mouse);
    pages::draw(frame, body, app, wall, now, palette, &mut mouse);
    draw_footer(frame, footer, app, now, palette, &mut mouse);

    if let Some(modal) = &app.modal {
        mouse = MouseTargets::default();
        overlays::modal(frame, area, modal, app.settings.theme, palette, &mut mouse);
    }
    if has_notice {
        mouse = MouseTargets::default();
        overlays::notice(frame, area, app, palette, &mut mouse);
    }
    RenderedFrame {
        mouse,
        notice_visible: has_notice,
    }
}

fn header(
    frame: &mut Frame,
    heading: Rect,
    nav: Rect,
    wall: &ZonedDateTime,
    page: Page,
    palette: &Palette,
    mouse: &mut MouseTargets,
) {
    let title = Line::from(vec![
        line(" ◈  ", palette.accent),
        Span::styled("子午线", Style::new().fg(palette.text).bold()),
        line("   MERIDIAN", palette.muted),
    ]);
    frame.render_widget(Paragraph::new(title), row(heading, 0));
    let local = Line::from(vec![
        line("本机  ", palette.muted),
        Span::styled(
            wall.strftime("%H:%M:%S ").to_string(),
            Style::new().fg(palette.accent).bold(),
        ),
    ])
    .right_aligned();
    frame.render_widget(Paragraph::new(local), row(heading, 0));

    let width = nav.width / 4;
    for (index, tab) in Page::ALL.into_iter().enumerate() {
        let selected = tab == page;
        let background = if selected {
            palette.raised
        } else {
            palette.panel
        };
        let color = if selected {
            palette.accent
        } else {
            palette.muted
        };
        let x = width * index as u16;
        let cell = Rect::new(
            nav.x + x,
            nav.y,
            if index == 3 { nav.width - x } else { width - 1 },
            BUTTON_HEIGHT,
        );
        let label = Line::from(vec![
            line(
                format!("{} ", index + 1),
                if selected {
                    palette.accent
                } else {
                    palette.dim
                },
            ),
            Span::styled(tab.label(), Style::new().fg(color).bold()),
        ]);
        let border = if selected {
            palette.accent
        } else {
            palette.dim
        };
        rounded_button(frame, cell, label, border, background);
        mouse.click(
            cell,
            MouseAction::Key(KeyCode::Char(['1', '2', '3', '4'][index])),
        );
    }
}

fn draw_footer(
    frame: &mut Frame,
    area: Rect,
    app: &App,
    now: Instant,
    palette: &Palette,
    mouse: &mut MouseTargets,
) {
    use KeyCode::Char;
    let mut actions = Vec::with_capacity(7);
    match app.page {
        Page::World => {
            actions.push(("添加", Char('a')));
            if !app.settings.cities.is_empty() {
                actions.push(("删除", KeyCode::Delete));
            }
        }
        Page::Alarms => {
            actions.push(("新建", Char('a')));
            if let Some(alarm) = app.settings.alarms.get(app.alarm) {
                actions.extend([
                    ("编辑", Char('e')),
                    (if alarm.enabled { "停用" } else { "启用" }, Char(' ')),
                    ("删除", KeyCode::Delete),
                ]);
            }
        }
        Page::Stopwatch => {
            let running = app.stopwatch.is_running();
            let status = if running {
                "暂停"
            } else if app.stopwatch.elapsed(now).is_zero() {
                "开始"
            } else {
                "继续"
            };
            actions.push((status, Char(' ')));
            if running {
                actions.push(("记圈", Char('l')));
            }
            actions.push(("清零", Char('r')));
        }
        Page::Timer => {
            let status = match app.timer.phase {
                TimerPhase::Running(_) => "暂停",
                TimerPhase::Paused(_) => "继续",
                _ => "开始",
            };
            actions.push((status, Char(' ')));
            if app.timer.can_edit() {
                actions.push(("设定", Char('e')));
            }
            actions.push(("复位", Char('r')));
        }
    }
    actions.extend([
        ("主题", Char('t')),
        ("帮助", Char('?')),
        ("退出", Char('q')),
    ]);
    buttons(frame, area, &actions, palette, mouse);
    if let Some(warning) = &app.storage_warning {
        frame.render_widget(
            Paragraph::new(warning.as_str()).style(Style::new().fg(palette.warning)),
            row(area, BUTTON_HEIGHT),
        );
    }
}

fn buttons(
    frame: &mut Frame,
    area: Rect,
    actions: &[(&str, KeyCode)],
    palette: &Palette,
    mouse: &mut MouseTargets,
) {
    let mut x = area.x;
    for &(label, code) in actions {
        let width = label.width() as u16 + 2;
        if x.saturating_add(width) > area.right() || area.height < BUTTON_HEIGHT {
            break;
        }
        let cell = Rect::new(x, area.y, width, BUTTON_HEIGHT);
        let label = Line::styled(label, Style::new().fg(palette.accent).bold());
        rounded_button(frame, cell, label, palette.dim, palette.raised);
        mouse.click(cell, MouseAction::Key(code));
        x += width + 1;
    }
}

fn rounded_button(
    frame: &mut Frame,
    area: Rect,
    label: Line<'_>,
    border: Color,
    background: Color,
) {
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(border))
        .style(Style::new().bg(background));
    frame.render_widget(Paragraph::new(label.centered()).block(block), area);
}

fn line<'a>(content: impl Into<std::borrow::Cow<'a, str>>, color: Color) -> Span<'a> {
    Span::styled(content, Style::new().fg(color))
}

fn panel(frame: &mut Frame, area: Rect, title: &str, color: Color, palette: &Palette) -> Rect {
    let shell = Block::new()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(palette.border))
        .style(Style::new().bg(palette.panel).fg(palette.text))
        .title(Line::from(vec![
            line("  ", color),
            Span::styled(title, Style::new().fg(color).bold()),
            line("  ", color),
        ]));
    let inner = shell.inner(area);
    frame.render_widget(shell, area);
    inner
}

fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let width = width.min(area.width);
    let height = height.min(area.height);
    Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    )
}

fn row(area: Rect, index: u16) -> Rect {
    rows(area, index, 1)
}

fn rows(area: Rect, index: u16, count: u16) -> Rect {
    Rect::new(
        area.x,
        area.y + index.min(area.height),
        area.width,
        area.height.saturating_sub(index).min(count),
    )
}

fn inset(area: Rect, horizontal: u16) -> Rect {
    let padding = horizontal.min(area.width / 2);
    Rect::new(
        area.x + padding,
        area.y,
        area.width - 2 * padding,
        area.height,
    )
}

fn visible_range(len: usize, selected: usize, capacity: u16) -> std::ops::Range<usize> {
    let capacity = usize::from(capacity);
    let start = selected
        .saturating_sub(capacity.saturating_sub(1))
        .min(len.saturating_sub(capacity));
    start..(start + capacity).min(len)
}

fn clipped(value: &str, width: u16, from_end: bool) -> String {
    let mut remaining = usize::from(width);
    let fits = |character: &char| {
        let size = character.width().unwrap_or(0);
        if size > remaining {
            return false;
        }
        remaining -= size;
        true
    };
    if from_end {
        let mut characters: Vec<_> = value.chars().rev().take_while(fits).collect();
        characters.reverse();
        characters.into_iter().collect()
    } else {
        value.chars().take_while(fits).collect()
    }
}
