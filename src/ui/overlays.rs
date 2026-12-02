use ratatui::{
    Frame,
    crossterm::event::KeyCode,
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::{Clear, Paragraph},
};

use super::{
    BUTTON_HEIGHT, MouseTargets, Palette, buttons, centered, clipped, inset, line, panel, row,
    rows, visible_range,
};
use crate::{
    app::{AlarmEditor, App, CityPicker, Modal, MouseAction, TimerEditor},
    settings::city_name,
    theme::Theme,
};

pub fn modal(
    frame: &mut Frame,
    area: Rect,
    modal: &Modal,
    saved_theme: Theme,
    palette: &Palette,
    mouse: &mut MouseTargets,
) {
    match modal {
        Modal::Theme(selected) => themes(frame, area, *selected, saved_theme, palette, mouse),
        Modal::City(picker) => cities(frame, area, picker, palette, mouse),
        Modal::Alarm(editor) => alarm(frame, area, editor, palette, mouse),
        Modal::Timer(editor) => timer(frame, area, editor, palette, mouse),
        Modal::Help => help(frame, area, palette, mouse),
    }
}

pub fn notice(
    frame: &mut Frame,
    screen: Rect,
    app: &App,
    palette: &Palette,
    mouse: &mut MouseTargets,
) {
    let height = 5 + BUTTON_HEIGHT + app.notices.len().min(7) as u16;
    let area = overlay(
        frame,
        screen,
        54,
        height,
        "到时提醒",
        palette.warning,
        palette,
    );
    let title = format!("◆  {} 条提醒", app.notices.len());
    text(frame, area, 0, &title, palette.warning);
    let capacity = area.height.saturating_sub(3 + BUTTON_HEIGHT);
    for (offset, index) in visible_range(app.notices.len(), app.notice, capacity).enumerate() {
        let item = clipped(&app.notices[index], area.width.saturating_sub(3), false);
        let selected = app.notice == index && app.notices.len() > usize::from(capacity);
        let prefix = if selected { "› " } else { "  " };
        let item = format!("{prefix}{item}");
        text(frame, area, 2 + offset as u16, &item, palette.text);
    }
    mouse.scroll(area);
    buttons(
        frame,
        rows(
            area,
            area.height.saturating_sub(BUTTON_HEIGHT),
            BUTTON_HEIGHT,
        ),
        &[("确认", KeyCode::Enter)],
        palette,
        mouse,
    );
}

fn themes(
    frame: &mut Frame,
    screen: Rect,
    selected: usize,
    saved: Theme,
    palette: &Palette,
    mouse: &mut MouseTargets,
) {
    let area = overlay(
        frame,
        screen,
        38,
        12 + BUTTON_HEIGHT,
        "主题",
        palette.accent,
        palette,
    );
    mouse.scroll(area);
    for (index, theme) in Theme::ALL.into_iter().enumerate() {
        let focused = index == selected;
        let pointer = if focused { "› " } else { "  " };
        let check = if theme == saved { "✓ " } else { "  " };
        let label = theme.label();
        let label_width = unicode_width::UnicodeWidthStr::width(label);
        let mut spans = vec![
            line(pointer, palette.accent),
            line(check, palette.accent),
            Span::styled(
                label,
                if focused {
                    Style::new().fg(palette.accent).bold()
                } else {
                    Style::new().fg(palette.text)
                },
            ),
            Span::raw(" ".repeat(16_usize.saturating_sub(label_width))),
        ];
        for color in theme.palette().swatches {
            spans.push(Span::styled("   ", Style::new().bg(color)));
            spans.push(Span::raw(" "));
        }
        let background = if focused {
            palette.raised
        } else {
            palette.panel
        };
        let cell = row(area, 1 + index as u16 * 2);
        frame.render_widget(
            Paragraph::new(Line::from(spans)).style(Style::new().bg(background)),
            cell,
        );
        mouse.click(cell, MouseAction::Select(index));
    }
    buttons(
        frame,
        rows(area, 10, BUTTON_HEIGHT),
        &[("保存", KeyCode::Enter), ("取消", KeyCode::Esc)],
        palette,
        mouse,
    );
}

fn cities(
    frame: &mut Frame,
    screen: Rect,
    picker: &CityPicker,
    palette: &Palette,
    mouse: &mut MouseTargets,
) {
    let area = overlay(frame, screen, 72, 18, "添加城市", palette.accent, palette);
    let query = if picker.query.is_empty() {
        "输入城市名或 IANA 时区".to_owned()
    } else {
        mouse.scroll(area);
        clipped(&picker.query, area.width.saturating_sub(4), true)
    };
    let input = Line::from(vec![
        line("› ", palette.accent),
        line(
            query,
            if picker.query.is_empty() {
                palette.muted
            } else {
                palette.text
            },
        ),
        line("▏", palette.accent),
    ]);
    frame.render_widget(
        Paragraph::new(input).style(Style::new().bg(palette.raised)),
        row(area, 0),
    );

    if picker.matches.is_empty() {
        text(frame, area, 3, "没有匹配的未添加城市", palette.muted);
    } else {
        let capacity = area.height.saturating_sub(3 + BUTTON_HEIGHT);
        for (offset, index) in
            visible_range(picker.matches.len(), picker.selected, capacity).enumerate()
        {
            let zone = &picker.matches[index];
            let selected = picker.selected == index;
            let prefix = if selected { "› " } else { "  " };
            let color = if selected {
                palette.accent
            } else {
                palette.text
            };
            let width = area.width.saturating_sub(24).min(24);
            let city = clipped(city_name(zone), width.saturating_sub(3), false);
            let size = unicode_width::UnicodeWidthStr::width(city.as_str());
            let result = Line::from(vec![
                line(prefix, color),
                line(city, color),
                line(
                    " ".repeat(usize::from(width).saturating_sub(size + 2)),
                    palette.muted,
                ),
                line(zone.as_str(), palette.muted),
            ]);
            let style = if selected {
                Style::new().bg(palette.raised)
            } else {
                Style::default()
            };
            let cell = row(area, 2 + offset as u16);
            frame.render_widget(Paragraph::new(result).style(style), cell);
            mouse.click(cell, MouseAction::Select(index));
        }
    }
    let actions: &[(&str, KeyCode)] = if picker.matches.is_empty() {
        &[("取消", KeyCode::Esc)]
    } else {
        &[("添加", KeyCode::Enter), ("取消", KeyCode::Esc)]
    };
    buttons(
        frame,
        rows(area, area.height - BUTTON_HEIGHT, BUTTON_HEIGHT),
        actions,
        palette,
        mouse,
    );
}

fn alarm(
    frame: &mut Frame,
    screen: Rect,
    editor: &AlarmEditor,
    palette: &Palette,
    mouse: &mut MouseTargets,
) {
    let title = if editor.index.is_some() {
        "编辑闹钟"
    } else {
        "新建闹钟"
    };
    let area = overlay(
        frame,
        screen,
        58,
        11 + BUTTON_HEIGHT,
        title,
        palette.warning,
        palette,
    );
    let time = editor.time.preview();
    let name = if editor.name.is_empty() {
        "选填".into()
    } else {
        clipped(
            &editor.name,
            area.width.saturating_sub(11),
            editor.field == 1,
        )
    };
    for (index, (label, value)) in [
        ("时间", time.as_str()),
        ("名称", name.as_str()),
        ("重复", editor.repeat.label()),
    ]
    .into_iter()
    .enumerate()
    {
        let cell = row(area, index as u16 * 2);
        field(frame, cell, label, value, editor.field == index, palette);
        mouse.click(cell, MouseAction::Select(index));
    }
    if editor.error {
        text(
            frame,
            area,
            6,
            "请输入有效的 24 小时制时间（HH:MM）",
            palette.warning,
        );
    }
    buttons(
        frame,
        rows(area, 8, BUTTON_HEIGHT),
        &[("保存", KeyCode::Enter), ("取消", KeyCode::Esc)],
        palette,
        mouse,
    );
}

fn timer(
    frame: &mut Frame,
    screen: Rect,
    editor: &TimerEditor,
    palette: &Palette,
    mouse: &mut MouseTargets,
) {
    let area = overlay(
        frame,
        screen,
        56,
        8 + BUTTON_HEIGHT,
        "设定计时器",
        palette.accent,
        palette,
    );
    field(
        frame,
        row(area, 1),
        "时长",
        &editor.time.preview(),
        true,
        palette,
    );
    let (hint, color) = if editor.error {
        ("允许的时长为 00:00:01 至 99:59:59", palette.warning)
    } else {
        ("输入 6 位数字，格式为 HH:MM:SS", palette.muted)
    };
    text(frame, area, 3, hint, color);
    buttons(
        frame,
        rows(area, 5, BUTTON_HEIGHT),
        &[("保存", KeyCode::Enter), ("取消", KeyCode::Esc)],
        palette,
        mouse,
    );
}

fn help(frame: &mut Frame, screen: Rect, palette: &Palette, mouse: &mut MouseTargets) {
    let area = overlay(
        frame,
        screen,
        76,
        15 + BUTTON_HEIGHT,
        "快捷键",
        palette.accent,
        palette,
    );
    let shortcuts = [
        ("全局", "1–4 或 Tab 切页   Q 退出"),
        ("世界时钟", "↑↓ 选择   A 添加   Del 删除"),
        ("闹钟", "↑↓ 选择   A 新建   E 编辑   Space 启停   Del 删除"),
        ("秒表", "Space 开始/暂停   L 记圈   ↑↓ 浏览   R 清零"),
        ("计时器", "Space 开始/暂停   ←→ 预设   E 设定   R 复位"),
    ];
    for (index, (label, keys)) in shortcuts.into_iter().enumerate() {
        field(
            frame,
            row(area, index as u16 * 2 + 1),
            label,
            keys,
            false,
            palette,
        );
    }
    buttons(
        frame,
        rows(area, 12, BUTTON_HEIGHT),
        &[("关闭", KeyCode::Esc)],
        palette,
        mouse,
    );
}

fn overlay(
    frame: &mut Frame,
    screen: Rect,
    width: u16,
    height: u16,
    title: &str,
    accent: ratatui::style::Color,
    palette: &Palette,
) -> Rect {
    let area = centered(screen, width.min(screen.width - 2), height);
    frame.render_widget(Clear, area);
    inset(panel(frame, area, title, accent, palette), 2)
}

fn field(
    frame: &mut Frame,
    area: Rect,
    label: &str,
    value: &str,
    selected: bool,
    palette: &Palette,
) {
    let color = if selected {
        palette.accent
    } else {
        palette.muted
    };
    let prefix = if selected { "› " } else { "  " };
    let label_width = unicode_width::UnicodeWidthStr::width(label);
    let label = format!(
        "{prefix}{label}{}",
        " ".repeat(10_usize.saturating_sub(label_width))
    );
    let row = Line::from(vec![
        line(label, color),
        Span::styled(value, Style::new().fg(palette.text)),
    ]);
    let style = if selected {
        Style::new().bg(palette.raised)
    } else {
        Style::default()
    };
    frame.render_widget(Paragraph::new(row).style(style), area);
}

fn text(frame: &mut Frame, area: Rect, index: u16, value: &str, color: ratatui::style::Color) {
    frame.render_widget(
        Paragraph::new(value).style(Style::new().fg(color)),
        row(area, index),
    );
}
