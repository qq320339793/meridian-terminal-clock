use std::time::Instant;

use jiff::ZonedDateTime;
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Style},
    text::Line,
    widgets::Paragraph,
};
use unicode_width::UnicodeWidthStr;

use super::{
    BUTTON_HEIGHT, MouseTargets, Palette, art, clipped, inset, line, panel, rounded_button, row,
    rows, visible_range,
};
use crate::{
    app::{App, MouseAction, Page},
    clock::{
        PRESETS, TimerPhase, hms, remaining_seconds, seconds_since_midnight, stopwatch_text,
        weekday,
    },
    settings::{WORLD_TIME_ZONES, city_name},
};

pub fn draw(
    frame: &mut Frame,
    area: Rect,
    app: &App,
    wall: &ZonedDateTime,
    now: Instant,
    palette: &Palette,
    mouse: &mut MouseTargets,
) {
    let [main, details] = if area.width >= 92 {
        Layout::horizontal([Constraint::Percentage(54), Constraint::Percentage(46)])
            .spacing(1)
            .areas(area)
    } else {
        let spacing = u16::from(area.height > 18);
        let preferred = match area.height {
            22.. => 14,
            18.. => area.height - spacing - 8,
            _ => 8,
        };
        let details_height = if app.page == Page::Timer {
            BUTTON_HEIGHT + 3
        } else {
            5
        };
        let main_height = preferred.min(area.height.saturating_sub(spacing + details_height));
        Layout::vertical([Constraint::Length(main_height), Constraint::Min(0)])
            .spacing(spacing)
            .areas(area)
    };
    match app.page {
        Page::World => world(frame, main, details, app, wall, palette, mouse),
        Page::Alarms => alarms(frame, main, details, app, wall, palette, mouse),
        Page::Stopwatch => stopwatch(frame, main, details, app, now, palette, mouse),
        Page::Timer => timer(frame, main, details, app, now, palette, mouse),
    }
}

fn world(
    frame: &mut Frame,
    main: Rect,
    details: Rect,
    app: &App,
    wall: &ZonedDateTime,
    palette: &Palette,
    mouse: &mut MouseTargets,
) {
    let area = inset(panel(frame, main, "本地时间", palette.accent, palette), 2);
    let track_height = day_track_height(area);
    hero(
        frame,
        area,
        &wall.strftime("%H:%M:%S").to_string(),
        Line::from(vec![
            line(wall.strftime("%Y.%m.%d").to_string(), palette.text),
            line(
                format!(
                    "   {}   UTC{}",
                    weekday(wall.weekday()),
                    wall.strftime("%:z")
                ),
                palette.muted,
            ),
        ]),
        palette.accent,
        track_height,
        palette,
    );
    track(frame, bottom(area, track_height), wall, &[], palette);

    let list = inset(panel(frame, details, "城市时间", palette.text, palette), 1);
    let cities = &app.settings.cities;
    if cities.is_empty() {
        empty(frame, list, "暂无城市", palette);
        return;
    }
    mouse.scroll(list);
    let columns = table_header(
        frame,
        list,
        &["城市", "时间", "日期", "UTC"],
        &[10, 12, 10],
        palette,
    );
    for (offset, index) in
        visible_range(cities.len(), app.city, list.height.saturating_sub(1)).enumerate()
    {
        let cell = row(list, offset as u16 + 1);
        mouse.click(cell, MouseAction::Select(index));
        let zone = &cities[index];
        let selected = index == app.city;
        let prefix = if selected { "› " } else { "  " };
        let city = format!("{prefix}{}", city_name(zone));
        let (hour, date, offset_label, offset_color) = match WORLD_TIME_ZONES.get(zone) {
            Ok(zone) => {
                let time = wall.with_time_zone(zone);
                let day = (6..18).contains(&time.hour());
                (
                    time.strftime("%H:%M:%S").to_string(),
                    time.date().to_string(),
                    format!("{} {}", if day { "☀" } else { "☾" }, time.strftime("%:z")),
                    if day { palette.warning } else { palette.muted },
                )
            }
            Err(_) => ("不可用".into(), String::new(), String::new(), palette.muted),
        };
        display_row(
            frame,
            cell,
            &columns,
            &[
                (
                    &city,
                    if selected {
                        palette.accent
                    } else {
                        palette.text
                    },
                ),
                (&hour, palette.text),
                (&date, palette.muted),
                (&offset_label, offset_color),
            ],
            selected,
            palette,
        );
    }
}

fn alarms(
    frame: &mut Frame,
    main: Rect,
    details: Rect,
    app: &App,
    wall: &ZonedDateTime,
    palette: &Palette,
    mouse: &mut MouseTargets,
) {
    let area = inset(panel(frame, main, "闹钟刻度", palette.warning, palette), 2);
    let track_height = day_track_height(area);
    let alarms = &app.settings.alarms;
    let selected = alarms.get(app.alarm);
    let enabled = alarms.iter().filter(|alarm| alarm.enabled).count();
    let time = selected.map_or_else(
        || wall.strftime("%H:%M").to_string(),
        |alarm| alarm.time.strftime("%H:%M").to_string(),
    );
    let status = match selected {
        Some(alarm) => format!(
            "{}   ·   {}",
            alarm.repeat.label(),
            if alarm.enabled {
                "已启用"
            } else {
                "已停用"
            }
        ),
        None => "本机时间".into(),
    };
    hero(
        frame,
        area,
        &time,
        Line::from(line(status, palette.muted)),
        palette.warning,
        track_height,
        palette,
    );
    let markers: Vec<_> = alarms
        .iter()
        .filter(|alarm| alarm.enabled)
        .map(|alarm| seconds_since_midnight(alarm.time))
        .collect();
    track(frame, bottom(area, track_height), wall, &markers, palette);

    let title = format!("闹钟  ·  {enabled} 个启用");
    let list = inset(panel(frame, details, &title, palette.text, palette), 1);
    if alarms.is_empty() {
        empty(frame, list, "暂无闹钟", palette);
        return;
    }
    mouse.scroll(list);
    let columns = table_header(
        frame,
        list,
        &["名称", "时间", "重复", "状态"],
        &[7, 6, 6],
        palette,
    );
    for (offset, index) in
        visible_range(alarms.len(), app.alarm, list.height.saturating_sub(1)).enumerate()
    {
        let cell = row(list, offset as u16 + 1);
        mouse.click(cell, MouseAction::Select(index));
        let alarm = &alarms[index];
        let selected = index == app.alarm;
        let prefix = if selected { "› " } else { "  " };
        let name = format!(
            "{prefix}{}",
            if alarm.name.is_empty() {
                "闹钟"
            } else {
                &alarm.name
            }
        );
        let hour = alarm.time.strftime("%H:%M").to_string();
        let (status, color) = if alarm.enabled {
            ("启用", palette.accent)
        } else {
            ("停用", palette.muted)
        };
        display_row(
            frame,
            cell,
            &columns,
            &[
                (
                    &name,
                    if selected {
                        palette.accent
                    } else {
                        palette.text
                    },
                ),
                (&hour, palette.text),
                (alarm.repeat.label(), palette.muted),
                (status, color),
            ],
            selected,
            palette,
        );
    }
}

fn stopwatch(
    frame: &mut Frame,
    main: Rect,
    details: Rect,
    app: &App,
    now: Instant,
    palette: &Palette,
    mouse: &mut MouseTargets,
) {
    let area = inset(panel(frame, main, "累计用时", palette.accent, palette), 2);
    let stopwatch = &app.stopwatch;
    let elapsed = stopwatch.elapsed(now);
    let running = stopwatch.is_running();
    let (status, color) = if running {
        ("●  计时中", palette.accent)
    } else if elapsed.is_zero() {
        ("○  就绪", palette.muted)
    } else {
        ("Ⅱ  已暂停", palette.warning)
    };
    let side_by_side = area.height < 11 && area.width >= 66;
    let sweep_height = if side_by_side {
        0
    } else if area.height >= 9 {
        (area.height / 2).clamp(5, 7)
    } else {
        1
    };
    let [reading, sweep] = if side_by_side {
        Layout::horizontal([Constraint::Min(0), Constraint::Length(23)]).areas(area)
    } else {
        [area, bottom(area, sweep_height)]
    };
    hero(
        frame,
        reading,
        &stopwatch_text(elapsed),
        Line::from(line(status, color)),
        palette.accent,
        sweep_height,
        palette,
    );
    let position = elapsed.as_secs_f64().rem_euclid(60.0) / 60.0;
    art::sweep(frame, sweep, position, running, palette);

    let title = format!("圈次  ·  {}", stopwatch.laps.len());
    let list = inset(panel(frame, details, &title, palette.text, palette), 1);
    if stopwatch.laps.is_empty() {
        empty(frame, list, "暂无圈次", palette);
        return;
    }
    mouse.scroll(list);
    let fastest = stopwatch.laps.iter().map(|lap| lap.split).min();
    let columns = table_header(frame, list, &["圈", "单圈", "累计"], &[14, 14], palette);
    for (offset, index) in
        visible_range(stopwatch.laps.len(), app.lap, list.height.saturating_sub(1)).enumerate()
    {
        let cell = row(list, offset as u16 + 1);
        mouse.click(cell, MouseAction::Select(index));
        let number = stopwatch.laps.len() - index;
        let lap = &stopwatch.laps[number - 1];
        let selected = index == app.lap;
        let prefix = if selected { "› " } else { "  " };
        let number = format!("{prefix}{number:02}");
        let split = stopwatch_text(lap.split);
        let total = stopwatch_text(lap.total);
        let color = if fastest == Some(lap.split) && stopwatch.laps.len() > 1 {
            palette.accent
        } else {
            palette.text
        };
        display_row(
            frame,
            cell,
            &columns,
            &[
                (&number, palette.muted),
                (&split, color),
                (&total, palette.text),
            ],
            selected,
            palette,
        );
    }
}

fn timer(
    frame: &mut Frame,
    main: Rect,
    details: Rect,
    app: &App,
    now: Instant,
    palette: &Palette,
    mouse: &mut MouseTargets,
) {
    let area = inset(panel(frame, main, "剩余时间", palette.accent, palette), 2);
    let remaining = app.timer.remaining(now);
    let ratio = remaining.as_secs_f64() / app.timer.duration.as_secs_f64();
    let finished = app.timer.phase == TimerPhase::Finished;
    let progress_height = u16::from(area.height > art::DIGIT_HEIGHT);
    let (status, color) = match app.timer.phase {
        TimerPhase::Ready => ("○  就绪", palette.muted),
        TimerPhase::Running(_) => ("●  倒计时中", palette.accent),
        TimerPhase::Paused(_) => ("Ⅱ  已暂停", palette.warning),
        TimerPhase::Finished => ("◆  已到时", palette.warning),
    };
    hero(
        frame,
        area,
        &hms(remaining_seconds(remaining)),
        Line::from(line(status, color)),
        if finished {
            palette.warning
        } else {
            palette.accent
        },
        progress_height,
        palette,
    );
    frame.render_widget(
        Paragraph::new(art::timer_bar(area.width, ratio, finished, palette)),
        bottom(area, progress_height),
    );

    let list = inset(panel(frame, details, "时长预设", palette.text, palette), 2);
    let mut spans = vec![
        line("设定时长   ", palette.muted),
        line(hms(app.timer.duration.as_secs()), palette.text),
    ];
    if !PRESETS.contains(&app.timer.duration) {
        spans.push(line("  自定义", palette.accent));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), row(list, 0));
    let top = if list.height > BUTTON_HEIGHT + 1 {
        2
    } else {
        1
    };
    let choices = rows(list, top, BUTTON_HEIGHT);
    let mut x = choices.x;
    for duration in PRESETS {
        let selected = duration == app.timer.duration;
        let editable = app.timer.can_edit();
        let label = format!("{} 分钟", duration.as_secs() / 60);
        let width = label.width() as u16 + 2;
        if choices.height < BUTTON_HEIGHT || x + width > choices.right() {
            break;
        }
        let cell = Rect::new(x, choices.y, width, BUTTON_HEIGHT);
        let (foreground, border, background) = if selected {
            (palette.accent, palette.accent, palette.raised)
        } else if editable {
            (palette.text, palette.dim, palette.raised)
        } else {
            (palette.muted, palette.border, palette.panel)
        };
        let label = Line::styled(label, Style::new().fg(foreground).bold());
        rounded_button(frame, cell, label, border, background);
        if editable {
            mouse.click(cell, MouseAction::Preset(duration));
        }
        x += width + 2;
    }
}

fn hero(
    frame: &mut Frame,
    area: Rect,
    time: &str,
    label: Line<'_>,
    accent: Color,
    reserved: u16,
    palette: &Palette,
) {
    let available = area.height.saturating_sub(reserved);
    if available == 0 {
        return;
    }
    let digit_height = if available >= art::DIGIT_HEIGHT {
        art::DIGIT_HEIGHT
    } else {
        1
    };
    let label_height = u16::from(available > digit_height);
    let top = (available - digit_height - label_height) / 2;
    art::digits(
        frame,
        Rect::new(area.x, area.y + top, area.width, digit_height),
        time,
        accent,
        palette,
    );
    if label_height > 0 {
        frame.render_widget(
            Paragraph::new(label.centered()),
            row(area, top + digit_height),
        );
    }
}

fn bottom(area: Rect, height: u16) -> Rect {
    let height = area.height.min(height);
    Rect::new(area.x, area.bottom() - height, area.width, height)
}

fn day_track_height(area: Rect) -> u16 {
    if area.height >= art::DIGIT_HEIGHT + 3 {
        2
    } else {
        1
    }
}

fn track(frame: &mut Frame, scale: Rect, wall: &ZonedDateTime, markers: &[u32], palette: &Palette) {
    let track = art::day_track(
        scale.width,
        seconds_since_midnight(wall.time()),
        markers,
        palette,
    );
    frame.render_widget(Paragraph::new(track), row(scale, 0));
    frame.render_widget(
        Paragraph::new(art::track_labels(scale.width, palette)),
        row(scale, 1),
    );
}

fn empty(frame: &mut Frame, area: Rect, text: &str, palette: &Palette) {
    frame.render_widget(
        Paragraph::new(Line::styled(text, Style::new().fg(palette.muted)).centered()),
        row(area, area.height / 2),
    );
}

fn table_header(
    frame: &mut Frame,
    area: Rect,
    labels: &[&str],
    fixed: &[u16],
    palette: &Palette,
) -> Vec<u16> {
    let mut columns = Vec::with_capacity(labels.len());
    let fixed_total = fixed.iter().sum::<u16>();
    columns.push(area.width.saturating_sub(fixed_total));
    columns.extend_from_slice(fixed);
    let labels: Vec<_> = labels.iter().map(|label| (*label, palette.muted)).collect();
    display_row(frame, row(area, 0), &columns, &labels, false, palette);
    columns
}

fn display_row(
    frame: &mut Frame,
    area: Rect,
    columns: &[u16],
    values: &[(&str, Color)],
    selected: bool,
    palette: &Palette,
) {
    if area.is_empty() {
        return;
    }
    let mut spans = Vec::with_capacity(2 * columns.len());
    for (&width, &(text, color)) in columns.iter().zip(values) {
        let width_for_text = width.saturating_sub(1);
        let text = clipped(text, width_for_text, false);
        let padding = usize::from(width).saturating_sub(text.width());
        spans.push(line(text, color));
        spans.push(line(" ".repeat(padding), palette.border));
    }
    frame.render_widget(
        Paragraph::new(Line::from(spans)).style(Style::new().bg(if selected {
            palette.raised
        } else {
            palette.panel
        })),
        area,
    );
}
