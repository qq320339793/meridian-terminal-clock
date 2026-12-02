use std::{
    fs,
    sync::Barrier,
    thread,
    time::{Duration, Instant},
};

use jiff::{
    ZonedDateTime,
    civil::{Date, DateTime},
    tz::TimeZone,
};
use ratatui::{
    Terminal,
    backend::TestBackend,
    buffer::Buffer,
    crossterm::event::{
        Event, KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
    },
    layout::Position,
    style::Color,
};

use crate::{
    EventOutcome,
    app::{App, InputOutcome, Modal, Page},
    clock::{Alarm, Repeat, Stopwatch, Timer, TimerPhase, parse_alarm_time, parse_timer_duration},
    handle_event,
    settings::{SaveOutcome, Settings, Store, WORLD_TIME_ZONES, city_matches},
    theme::Theme,
    ui,
};

fn wall(year: i16, month: i8, day: i8, hour: i8, minute: i8) -> DateTime {
    DateTime::new(year, month, day, hour, minute, 4, 0).unwrap()
}

fn zoned(timestamp: &str, zone: &str) -> ZonedDateTime {
    ZonedDateTime::new(
        timestamp.parse().unwrap(),
        WORLD_TIME_ZONES.get(zone).unwrap(),
    )
}

fn alarm(time: &str, repeat: Repeat) -> Alarm {
    Alarm {
        time: parse_alarm_time(time).unwrap(),
        name: "起床".into(),
        repeat,
        enabled: true,
        last_fired: None,
    }
}

fn key(app: &mut App, code: KeyCode, now: Instant) {
    assert_ne!(
        app.key(KeyEvent::new(code, KeyModifiers::NONE), now),
        InputOutcome::Quit
    );
}

fn input(app: &mut App, text: &str, now: Instant) {
    for character in text.chars() {
        key(app, KeyCode::Char(character), now);
    }
}

#[test]
fn daily_alarm_triggers_once_per_local_date_and_skips_missed_minutes() {
    let mut alarm = alarm("00:00", Repeat::Daily);
    assert!(!alarm.check(wall(2026, 7, 15, 23, 59)));
    assert!(alarm.check(wall(2026, 7, 16, 0, 0)));
    assert!(!alarm.check(wall(2026, 7, 16, 0, 0)));
    assert!(!alarm.check(wall(2026, 7, 17, 0, 1)));
    assert!(alarm.check(wall(2026, 7, 18, 0, 0)));
    assert!(!alarm.check(wall(2026, 7, 16, 0, 0)));
    assert!(alarm.enabled);
}

#[test]
fn single_alarm_disables_after_ringing() {
    let mut alarm = alarm("07:00", Repeat::Once);
    assert!(alarm.check(wall(2026, 4, 15, 7, 0)));
    assert!(!alarm.enabled);
    assert!(!alarm.check(wall(2026, 4, 16, 7, 0)));
}

#[test]
fn daily_alarm_triggers_once_during_the_repeated_dst_hour() {
    let first = zoned("2026-11-01T05:30:00Z", "America/New_York");
    let second = zoned("2026-11-01T06:30:00Z", "America/New_York");
    assert_eq!(first.datetime(), second.datetime());
    assert_ne!(first.offset(), second.offset());

    let mut alarm = alarm("01:30", Repeat::Daily);
    assert!(alarm.check(first.datetime()));
    assert!(!alarm.check(second.datetime()));
}

#[test]
fn world_times_follow_dst_and_can_display_different_dates() {
    let before = zoned("2026-03-08T06:59:59Z", "America/New_York");
    let ny = zoned("2026-03-08T07:00:00Z", "America/New_York");
    assert_eq!(before.hour(), 1);
    assert_eq!(before.strftime("%:z").to_string(), "-05:00");
    assert_eq!(ny.hour(), 3);
    assert_eq!(ny.strftime("%:z").to_string(), "-04:00");

    let new_york = zoned("2026-03-08T13:00:00Z", "America/New_York");
    let auckland = new_york.with_time_zone(WORLD_TIME_ZONES.get("Pacific/Auckland").unwrap());
    assert_eq!(new_york.date(), Date::new(2026, 3, 8).unwrap());
    assert_eq!(auckland.date(), Date::new(2026, 3, 9).unwrap());
    assert_eq!(auckland.hour(), 2);
}

#[test]
fn stopwatch_splits_exclude_paused_time() {
    let mut stopwatch = Stopwatch::default();
    let start = Instant::now();
    stopwatch.toggle(start);
    stopwatch.record_lap(start + Duration::from_millis(1250));
    stopwatch.toggle(start + Duration::from_secs(2));
    stopwatch.record_lap(start + Duration::from_secs(9));
    assert_eq!(
        stopwatch.elapsed(start + Duration::from_secs(9)),
        Duration::from_secs(2)
    );
    stopwatch.toggle(start + Duration::from_secs(10));
    stopwatch.record_lap(start + Duration::from_secs(12));
    assert_eq!(stopwatch.laps.len(), 2);
    assert_eq!(stopwatch.laps[0].split, Duration::from_millis(1250));
    assert_eq!(stopwatch.laps[1].split, Duration::from_millis(2750));
    assert_eq!(stopwatch.laps[1].total, Duration::from_secs(4));
}

#[test]
fn timer_resumes_for_its_remainder_and_reports_completion_once() {
    let mut timer = Timer {
        duration: Duration::from_secs(5),
        ..Timer::default()
    };
    let start = Instant::now();
    let elapsed = |seconds| start + Duration::from_secs(seconds);
    timer.toggle(start);
    timer.toggle(elapsed(2));
    assert_eq!(timer.remaining(elapsed(10)), Duration::from_secs(3));
    timer.toggle(elapsed(10));
    assert!(!timer.check(elapsed(12)));
    assert!(timer.check(elapsed(13)));
    assert!(!timer.check(elapsed(14)));
    assert!(timer.phase == TimerPhase::Finished);
    assert_eq!(timer.remaining(elapsed(14)), Duration::ZERO);
    timer.toggle(elapsed(14));
    assert_eq!(timer.remaining(elapsed(14)), Duration::from_secs(5));
}

#[test]
fn time_input_enforces_24_hour_alarm_and_countdown_limits() {
    for invalid in ["7:00", "24:00", "12:60", "12:00:00"] {
        assert!(parse_alarm_time(invalid).is_none());
    }
    for invalid in ["00:00:00", "0:00:03", "01:60:00", "99:59:60", "100:00:00"] {
        assert!(parse_timer_duration(invalid).is_none());
    }
    assert_eq!(parse_alarm_time("23:59").unwrap().hour(), 23);
    assert_eq!(
        parse_timer_duration("99:59:59"),
        Some(Duration::from_secs(359_999))
    );
}

#[test]
fn settings_round_trip_and_invalid_files_are_preserved() {
    let directory = tempfile::tempdir().unwrap();
    let mut store = Store::new(directory.path().join("meridian/settings.json"));
    assert_eq!(store.load().unwrap(), Settings::default());
    let mut settings = Settings {
        cities: Vec::new(),
        alarms: vec![alarm("07:00", Repeat::Daily)],
        ..Settings::default()
    };
    assert_eq!(store.save(&settings).unwrap(), SaveOutcome::Saved);
    settings.alarms[0].last_fired = Some(Date::new(2026, 4, 15).unwrap());
    settings.cities.push("Asia/Tokyo".into());
    assert_eq!(store.save(&settings).unwrap(), SaveOutcome::Saved);
    let mut reopened = Store::new(store.path.clone());
    assert_eq!(reopened.load().unwrap(), settings);
    fs::write(&reopened.path, "broken JSON").unwrap();
    assert_eq!(reopened.save(&settings).unwrap(), SaveOutcome::Conflict);
    assert_eq!(
        reopened.load().unwrap_err().kind(),
        std::io::ErrorKind::InvalidData
    );
    let mut app = App::open(Ok(reopened));
    let now = Instant::now();
    input(&mut app, "t", now);
    key(&mut app, KeyCode::Down, now);
    key(&mut app, KeyCode::Enter, now);
    assert!(app.storage_warning.unwrap().contains("无法读取配置"));
    assert_eq!(fs::read_to_string(&store.path).unwrap(), "broken JSON");
}

#[test]
fn legacy_settings_keep_their_json_values_and_reject_unknown_zones() {
    let directory = tempfile::tempdir().unwrap();
    let mut store = Store::new(directory.path().join("settings.json"));
    let legacy = serde_json::json!({
        "cities": ["Asia/Shanghai", "US/Eastern", "UTC"],
        "alarms": [
            { "time": "07:00:00", "name": "起床", "repeat": "Daily", "enabled": true, "last_fired": "2026-04-15" },
            { "time": "09:30:00", "name": "", "repeat": "Once", "enabled": false, "last_fired": null }
        ]
    });
    fs::write(&store.path, legacy.to_string()).unwrap();
    let settings = store.load().unwrap();
    assert_eq!(settings.theme, Theme::Meridian);
    assert_eq!(settings.cities, ["Asia/Shanghai", "US/Eastern", "UTC"]);
    assert_eq!(settings.alarms[0].time, parse_alarm_time("07:00").unwrap());
    assert_eq!(
        settings.alarms[0].last_fired,
        Some(Date::new(2026, 4, 15).unwrap())
    );
    assert_eq!(store.save(&settings).unwrap(), SaveOutcome::Saved);
    let saved: serde_json::Value = serde_json::from_slice(&fs::read(&store.path).unwrap()).unwrap();
    assert_eq!(saved, legacy);
    assert_eq!(store.load().unwrap(), settings);

    let mut invalid = legacy;
    invalid["cities"][0] = "Unknown/City".into();
    let invalid = invalid.to_string();
    fs::write(&store.path, &invalid).unwrap();
    assert_eq!(
        store.load().unwrap_err().kind(),
        std::io::ErrorKind::InvalidData
    );
    assert_eq!(fs::read_to_string(&store.path).unwrap(), invalid);
}

#[test]
fn stale_window_keeps_session_edits_without_overwriting_the_alarm() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("settings.json");
    let mut first = App::open(Ok(Store::new(path.clone())));
    let mut second = App::open(Ok(Store::new(path.clone())));
    let now = Instant::now();

    input(&mut first, "2a0730", now);
    key(&mut first, KeyCode::Enter, now);
    input(&mut second, "t", now);
    key(&mut second, KeyCode::Down, now);
    key(&mut second, KeyCode::Enter, now);

    assert_eq!(second.settings.theme, Theme::Latte);
    assert!(
        second
            .storage_warning
            .as_deref()
            .unwrap()
            .contains("配置冲突")
    );
    let saved = Store::new(path).load().unwrap();
    assert_eq!(saved.alarms, first.settings.alarms);
    assert_eq!(saved.theme, Theme::Meridian);
}

#[test]
fn simultaneous_saves_allow_only_one_writer_from_the_same_revision() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("settings.json");
    let mut initial = Store::new(path.clone());
    let settings = initial.load().unwrap();
    assert_eq!(initial.save(&settings).unwrap(), SaveOutcome::Saved);
    let ready = Barrier::new(2);

    let results = thread::scope(|scope| {
        let save = |theme| {
            let mut store = Store::new(path.clone());
            let mut settings = store.load().unwrap();
            settings.theme = theme;
            ready.wait();
            (theme, store.save(&settings).unwrap())
        };
        let first = scope.spawn(move || save(Theme::Latte));
        let second = scope.spawn(move || save(Theme::Mocha));
        [first.join().unwrap(), second.join().unwrap()]
    });

    let saved = Store::new(path).load().unwrap();
    for (theme, outcome) in results {
        let expected = if theme == saved.theme {
            SaveOutcome::Saved
        } else {
            SaveOutcome::Conflict
        };
        assert_eq!(outcome, expected);
    }
    assert!(matches!(saved.theme, Theme::Latte | Theme::Mocha));
}

#[cfg(windows)]
#[test]
fn windows_settings_use_the_original_local_app_data_path() {
    let base = dirs::data_local_dir().unwrap();
    assert_eq!(
        Store::user().unwrap().path,
        base.join("MeridianClock")
            .join("data")
            .join("settings.json"),
    );
}

#[test]
fn keyboard_adds_cities_and_updates_alarms() {
    let mut app = App::new(Settings::default());
    let now = Instant::now();
    input(&mut app, "A悉尼", now);
    key(&mut app, KeyCode::Enter, now);
    assert_eq!(app.settings.cities[app.city], "Australia/Sydney");
    key(&mut app, KeyCode::Delete, now);
    assert_eq!(app.settings.cities.len(), 5);
    let new_york = "America/New_York".to_owned();
    assert!(city_matches("new york", &[]).contains(&new_york));
    assert!(city_matches("america/new_york", &[new_york]).is_empty());
    assert!(city_matches("antartica/troll", &[]).is_empty());
    assert!(city_matches("antarctica/troll", &[]).contains(&"Antarctica/Troll".into()));

    input(&mut app, "2A0730", now);
    key(&mut app, KeyCode::Tab, now);
    input(&mut app, "起床", now);
    key(&mut app, KeyCode::Tab, now);
    key(&mut app, KeyCode::Right, now);
    key(&mut app, KeyCode::Enter, now);
    let alarm = &app.settings.alarms[0];
    assert_eq!(alarm.name, "起床");
    assert_eq!(alarm.repeat, Repeat::Daily);
    assert_eq!(alarm.time, parse_alarm_time("07:30").unwrap());
    input(&mut app, " E0815", now);
    key(&mut app, KeyCode::Enter, now);
    assert!(!app.settings.alarms[0].enabled);
    assert_eq!(
        app.settings.alarms[0].time,
        parse_alarm_time("08:15").unwrap()
    );
    key(&mut app, KeyCode::Delete, now);
    assert!(app.settings.alarms.is_empty());
}

#[test]
fn concurrent_alarm_and_timer_notices_return_to_the_same_editor() {
    let now = Instant::now();
    let mut app = App::new(Settings::default());
    app.settings.alarms.push(alarm("07:00", Repeat::Daily));
    input(&mut app, "4E000001", now);
    key(&mut app, KeyCode::Enter, now);
    input(&mut app, " 1A", now);

    assert!(app.tick(wall(2026, 4, 15, 7, 0), now + Duration::from_secs(1)));
    assert_eq!(app.notices.len(), 2);
    key(&mut app, KeyCode::Enter, now);
    assert!(app.notices.is_empty());
    assert!(matches!(app.modal, Some(Modal::City(_))));
    assert!(app.page == Page::World);
    assert!(!app.tick(wall(2026, 4, 15, 7, 0), now + Duration::from_secs(2)));
}

#[test]
fn enter_cannot_acknowledge_an_alarm_before_its_first_frame() {
    let now = Instant::now();
    let mut app = App::new(Settings::default());
    app.settings.alarms.push(alarm("07:00", Repeat::Daily));
    input(&mut app, "2a0830", now);
    key(&mut app, KeyCode::Tab, now);
    input(&mut app, "午休", now);
    let wall = wall(2026, 4, 15, 7, 0);
    let enter = || Event::Key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));

    let (_, editor_frame) = render_frame(&app, 80, 24, now);
    assert_eq!(
        handle_event(&mut app, &editor_frame, enter(), wall, now),
        EventOutcome::Notice
    );
    assert_eq!(app.notices.len(), 1);
    let (_, tiny_frame) = render_frame(&app, 80, 2, now);
    let interrupt = Event::Key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
    assert_eq!(
        handle_event(&mut app, &tiny_frame, interrupt, wall, now),
        EventOutcome::Quit
    );
    assert_eq!(
        handle_event(&mut app, &tiny_frame, enter(), wall, now),
        EventOutcome::Ignored
    );
    assert_eq!(app.notices.len(), 1);

    let (buffer, notice_frame) = render_frame(&app, 80, 24, now);
    assert!(notice_frame.notice_visible);
    assert!(buffer_text(&buffer).contains("确 认"));
    assert_eq!(
        handle_event(&mut app, &notice_frame, enter(), wall, now),
        EventOutcome::Redraw
    );
    assert!(app.notices.is_empty());
    let Some(Modal::Alarm(editor)) = &app.modal else {
        panic!("expected the alarm editor");
    };
    assert_eq!(editor.name, "午休");
    assert_eq!(editor.time.formatted(), "08:30");
    assert_eq!(app.settings.alarms.len(), 1);
}

#[test]
fn a_click_cannot_confirm_new_notices_using_the_previous_frame() {
    let now = Instant::now();
    let due = now + Duration::from_secs(1);
    let alarm_wall = wall(2026, 4, 15, 7, 0);
    let mut app = App::new(Settings::default());
    app.settings.alarms.push(alarm("07:00", Repeat::Daily));
    app.timer.phase = TimerPhase::Running(due);
    input(&mut app, "a悉尼", now);

    let (buffer, editor_frame) = render_frame(&app, 80, 24, now);
    let click = left_click_at_label(&buffer, "添 加");
    assert_eq!(
        handle_event(
            &mut app,
            &editor_frame,
            Event::Mouse(click),
            alarm_wall,
            due
        ),
        EventOutcome::Notice
    );
    assert_eq!(app.notices.len(), 2);

    let (buffer, first_notice_frame) = render_frame(&app, 80, 24, due);
    let confirm = left_click_at_label(&buffer, "确 认");
    app.timer.phase = TimerPhase::Running(due);
    assert_eq!(
        handle_event(
            &mut app,
            &first_notice_frame,
            Event::Mouse(confirm),
            alarm_wall,
            due
        ),
        EventOutcome::Notice
    );
    assert_eq!(app.notices.len(), 3);

    let (buffer, updated_notice_frame) = render_frame(&app, 80, 24, due);
    let confirm = left_click_at_label(&buffer, "确 认");
    assert_eq!(
        handle_event(
            &mut app,
            &updated_notice_frame,
            Event::Mouse(confirm),
            alarm_wall,
            due
        ),
        EventOutcome::Redraw
    );
    assert!(app.notices.is_empty());
    let Some(Modal::City(picker)) = &app.modal else {
        panic!("expected the city picker");
    };
    assert_eq!(picker.query, "悉尼");
    assert_eq!(app.settings.cities.len(), Settings::default().cities.len());
}

#[test]
fn running_stopwatch_ignores_unused_input_and_redraws_after_valid_actions() {
    let now = Instant::now();
    let local = wall(2026, 4, 15, 7, 0);
    let mut app = App::new(Settings::default());
    input(&mut app, "3 ", now);
    let (_, frame) = render_frame(&app, 80, 24, now);
    let mut press = |code| {
        handle_event(
            &mut app,
            &frame,
            Event::Key(KeyEvent::new(code, KeyModifiers::NONE)),
            local,
            now,
        )
    };

    assert_eq!(press(KeyCode::Char('x')), EventOutcome::Ignored);
    assert_eq!(press(KeyCode::Char('3')), EventOutcome::Ignored);
    assert_eq!(press(KeyCode::Down), EventOutcome::Ignored);
    assert_eq!(press(KeyCode::Char('l')), EventOutcome::Redraw);
    assert_eq!(press(KeyCode::Char(' ')), EventOutcome::Redraw);
    assert_eq!(app.stopwatch.laps.len(), 1);
    assert!(!app.stopwatch.is_running());
}

#[test]
fn theme_preview_is_reversible_and_only_confirmation_persists() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("settings.json");
    let store = || Store::new(path.clone());
    let now = Instant::now();
    let mut app = App::open(Ok(store()));
    app.page = Page::Stopwatch;
    input(&mut app, "T", now);
    key(&mut app, KeyCode::Down, now);
    assert_eq!(app.theme(), Theme::Latte);
    assert_eq!(app.settings.theme, Theme::Meridian);
    assert!(!path.exists());
    key(&mut app, KeyCode::Esc, now);
    assert_eq!(app.theme(), Theme::Meridian);
    assert!(app.modal.is_none());
    assert!(app.page == Page::Stopwatch);

    input(&mut app, "t", now);
    for _ in 0..6 {
        key(&mut app, KeyCode::Down, now);
    }
    assert_eq!(app.theme(), Theme::Mocha);
    key(&mut app, KeyCode::Enter, now);
    let saved: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(saved["theme"], "mocha");

    let mut reopened = App::open(Ok(store()));
    assert_eq!(reopened.settings.theme, Theme::Mocha);
    input(&mut reopened, "t", now);
    key(&mut reopened, KeyCode::Up, now);
    assert_eq!(reopened.theme(), Theme::Macchiato);
    key(&mut reopened, KeyCode::Esc, now);
    assert_eq!(reopened.theme(), Theme::Mocha);
    assert_eq!(store().load().unwrap().theme, Theme::Mocha);
}

#[test]
fn unknown_theme_preserves_other_settings() {
    let settings: Settings = serde_json::from_value(serde_json::json!({
        "cities": ["Europe/London"],
        "alarms": [],
        "theme": "future_theme"
    }))
    .unwrap();
    assert_eq!(settings.theme, Theme::Meridian);
    assert_eq!(settings.cities, ["Europe/London"]);
}

#[test]
fn timer_notice_takes_priority_and_preserves_the_theme_preview() {
    let now = Instant::now();
    let mut app = App::new(Settings::default());
    app.timer.duration = Duration::from_secs(1);
    app.timer.toggle(now);
    input(&mut app, "t", now);
    key(&mut app, KeyCode::Down, now);
    let reached = now + Duration::from_secs(1);
    assert!(app.tick(wall(2026, 4, 15, 7, 0), reached));
    assert_eq!(app.theme(), Theme::Latte);
    assert!(render(&app, 80, 24).contains("到 时 提 醒"));
    key(&mut app, KeyCode::Enter, reached);
    assert!(app.notices.is_empty());
    assert!(matches!(app.modal, Some(Modal::Theme(1))));
    assert_eq!(app.settings.theme, Theme::Meridian);
    assert_eq!(app.theme(), Theme::Latte);
}

#[test]
fn theme_picker_renders_all_palettes_at_minimum_terminal_size() {
    use catppuccin::PALETTE;

    let mut app = App::new(Settings::default());
    let now = Instant::now();
    input(&mut app, "t", now);
    let expected_backgrounds = [Color::Rgb(9, 16, 28)].into_iter().chain(
        [
            PALETTE.latte,
            PALETTE.frappe,
            PALETTE.macchiato,
            PALETTE.mocha,
        ]
        .map(|flavor| {
            let color = flavor.colors.crust.rgb;
            Color::Rgb(color.r, color.g, color.b)
        }),
    );
    for background in expected_backgrounds {
        let buffer = render_buffer(&app, 56, 20);
        assert_eq!(buffer[Position::new(0, 0)].bg, background);
        let text = buffer_text(&buffer);
        for theme in Theme::ALL[1..].iter() {
            assert!(text.contains(theme.label()));
        }
        assert!(text.contains("✓ 子 午 线"));
        assert!(
            buffer
                .content
                .iter()
                .any(|cell| cell.bg == app.theme().palette().raised)
        );
        key(&mut app, KeyCode::Down, now);
    }
}

#[test]
fn ui_renders_wide_compact_empty_notice_and_too_small_states() {
    let mut app = App::new(Settings::default());
    let world = render(&app, 108, 28);
    assert!(world.contains("上 海"));
    assert!(world.contains("◆"));
    let compact = render(&app, 56, 20);
    assert!(compact.contains("上 海"));
    assert!(compact.contains("UTC"));
    assert!(compact.contains("+08:00"));
    assert!(render(&app, 80, 24).contains("洛 杉 矶"));
    assert!(render(&app, 55, 19).contains("56 × 20"));
    assert_eq!(render(&app, 1, 1).lines().count(), 1);

    app.page = Page::Alarms;
    assert!(render(&app, 80, 24).contains("暂 无 闹 钟"));
    app.page = Page::Stopwatch;
    assert!(render(&app, 108, 28).contains("○"));
    assert!(render(&app, 80, 24).contains("◆"));
    app.page = Page::Timer;
    assert!(render(&app, 80, 24).contains("25 分 钟"));
    app.notices.push("倒计时结束".into());
    let notice = render(&app, 56, 20);
    assert!(notice.contains("到 时 提 醒"));
    assert!(notice.contains("倒 计 时 结 束"));
}

#[test]
fn all_clock_pages_use_thin_line_digits_at_supported_sizes() {
    let mut app = App::new(Settings::default());
    let now = Instant::now();
    app.stopwatch.toggle(now);

    for storage_warning in [None, Some("配置暂时无法写入".into())] {
        app.storage_warning = storage_warning;
        for (width, height) in [(56, 20), (64, 20), (80, 24), (94, 20), (108, 28)] {
            for page in Page::ALL {
                app.page = page;
                let (buffer, _) =
                    render_frame(&app, width, height, now + Duration::from_millis(120));
                let screen = buffer_text(&buffer);
                assert!(
                    screen.contains("╭─╮"),
                    "missing thin line digits at {width}×{height}"
                );
                assert!(!screen.contains(['▄', '▀', '█']));
                if page == Page::Stopwatch {
                    assert!(screen.contains("╰─╯ ▪  ╵  ╰─╴"));
                } else {
                    assert!(
                        screen
                            .lines()
                            .any(|line| line.contains('▪') && line.contains('│'))
                    );
                }
            }
        }
    }
}

#[test]
fn rounded_button_corners_are_clickable_at_minimum_size() {
    let mut app = App::new(Settings::default());
    let now = Instant::now();
    let (buffer, targets) = render_frame(&app, 56, 20, now);
    assert_eq!(buffer[Position::new(1, 17)].symbol(), "╭");
    assert_eq!(buffer[Position::new(6, 17)].symbol(), "╮");
    assert_eq!(buffer[Position::new(1, 19)].symbol(), "╰");
    assert_eq!(buffer[Position::new(6, 19)].symbol(), "╯");
    let action = targets
        .mouse
        .action(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: 1,
            row: 17,
            modifiers: KeyModifiers::NONE,
        })
        .unwrap();
    assert_ne!(app.mouse(action, now), InputOutcome::Quit);
    assert!(matches!(app.modal, Some(Modal::City(_))));
}

#[test]
fn mouse_selects_scrolled_rows_and_controls_timer_at_minimum_size() {
    let mut app = App::new(Settings::default());
    let now = Instant::now();
    let down = MouseEventKind::ScrollDown;
    let click = MouseEventKind::Down(MouseButton::Left);
    for _ in 0..4 {
        mouse_at_label(&mut app, 56, 20, "UTC ", down, now);
    }
    assert_eq!(app.city, 4);
    mouse_at_label(&mut app, 56, 20, "洛 杉 矶", click, now);
    assert_eq!(app.city, 4);

    mouse_at_label(&mut app, 56, 20, "4 计 时 器", click, now);
    assert!(app.page == Page::Timer);
    mouse_at_label(&mut app, 56, 20, "15 分 钟", click, now);
    assert_eq!(app.timer.duration, Duration::from_secs(15 * 60));
    mouse_at_label(&mut app, 56, 20, "开 始", click, now);
    assert!(matches!(app.timer.phase, TimerPhase::Running(_)));
    mouse_at_label(&mut app, 56, 20, "25 分 钟", click, now);
    assert_eq!(app.timer.duration, Duration::from_secs(15 * 60));
    mouse_at_label(
        &mut app,
        56,
        20,
        "暂 停",
        click,
        now + Duration::from_secs(5),
    );
    assert_eq!(app.timer.remaining(now), Duration::from_secs(895));
}

#[test]
fn mouse_can_edit_an_alarm_and_confirm_a_dialog() {
    let mut app = App::new(Settings::default());
    let now = Instant::now();
    let click = MouseEventKind::Down(MouseButton::Left);
    mouse_at_label(&mut app, 100, 28, "2 闹 钟", click, now);
    mouse_at_label(&mut app, 100, 28, "新 建", click, now);
    mouse_at_label(&mut app, 100, 28, "重 复", click, now);
    mouse_at_label(&mut app, 100, 28, "名 称", click, now);
    input(&mut app, "测试", now);
    mouse_at_label(&mut app, 100, 28, "保 存", click, now);
    assert!(app.modal.is_none());
    assert_eq!(app.settings.alarms[0].repeat, Repeat::Daily);
    assert_eq!(app.settings.alarms[0].name, "测试");
    mouse_at_label(&mut app, 100, 28, "停 用", click, now);
    assert!(!app.settings.alarms[0].enabled);
}

#[test]
fn mouse_routes_to_the_topmost_dialog_and_ignores_drag() {
    let mut app = App::new(Settings::default());
    let now = Instant::now();
    let click = MouseEventKind::Down(MouseButton::Left);
    mouse_at_label(&mut app, 80, 24, "主 题", click, now);
    mouse_at_label(
        &mut app,
        80,
        24,
        "Mocha",
        MouseEventKind::Drag(MouseButton::Left),
        now,
    );
    assert_eq!(app.theme(), Theme::Meridian);
    mouse_at_label(&mut app, 80, 24, "Mocha", click, now);
    assert_eq!(app.theme(), Theme::Mocha);
    app.notices.push("倒计时结束".into());
    mouse_at_label(&mut app, 80, 24, "2 闹 钟", click, now);
    assert!(app.page == Page::World);
    mouse_at_label(&mut app, 80, 24, "确 认", click, now);
    assert!(app.notices.is_empty());
    assert_eq!(app.theme(), Theme::Mocha);
    mouse_at_label(&mut app, 80, 24, "取 消", click, now);
    assert_eq!(app.theme(), Theme::Meridian);
}

fn mouse_at_label(
    app: &mut App,
    width: u16,
    height: u16,
    label: &str,
    kind: MouseEventKind,
    now: Instant,
) {
    let (buffer, rendered) = render_frame(app, width, height, now);
    let event = MouseEvent {
        kind,
        ..left_click_at_label(&buffer, label)
    };
    if let Some(action) = rendered.mouse.action(event) {
        assert_ne!(app.mouse(action, now), InputOutcome::Quit);
    }
}

fn left_click_at_label(buffer: &Buffer, label: &str) -> MouseEvent {
    let text = buffer_text(buffer);
    let (row, column) = text
        .lines()
        .enumerate()
        .find_map(|(row, line)| {
            line.find(label)
                .map(|byte| (row, line[..byte].chars().count()))
        })
        .unwrap_or_else(|| panic!("{label} is missing from:\n{text}"));
    MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: column as u16,
        row: row as u16,
        modifiers: KeyModifiers::NONE,
    }
}

fn render(app: &App, width: u16, height: u16) -> String {
    buffer_text(&render_buffer(app, width, height))
}

fn render_buffer(app: &App, width: u16, height: u16) -> Buffer {
    render_frame(app, width, height, Instant::now()).0
}

fn render_frame(app: &App, width: u16, height: u16, now: Instant) -> (Buffer, ui::RenderedFrame) {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    let wall = ZonedDateTime::new("2026-04-15T07:00:04Z".parse().unwrap(), TimeZone::UTC);
    let mut targets = ui::RenderedFrame::default();
    terminal
        .draw(|frame| targets = ui::draw(frame, app, &wall, now))
        .unwrap();
    (terminal.backend().buffer().clone(), targets)
}

fn buffer_text(buffer: &Buffer) -> String {
    let rows: Vec<String> = (0..buffer.area.height)
        .map(|y| {
            (0..buffer.area.width)
                .map(|x| buffer[Position::new(x, y)].symbol())
                .collect()
        })
        .collect();
    rows.join("\n")
}
