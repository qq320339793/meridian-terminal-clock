use std::{io, time::Instant};

use jiff::civil::DateTime;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use crate::{
    clock::{
        Alarm, Repeat, Stopwatch, Timer, TimerPhase, hms, parse_alarm_time, parse_timer_duration,
    },
    settings::{SaveOutcome, Settings, Store, city_matches},
    theme::Theme,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    World,
    Alarms,
    Stopwatch,
    Timer,
}

impl Page {
    pub const ALL: [Self; 4] = [Self::World, Self::Alarms, Self::Stopwatch, Self::Timer];

    pub fn label(self) -> &'static str {
        match self {
            Self::World => "世界时钟",
            Self::Alarms => "闹钟",
            Self::Stopwatch => "秒表",
            Self::Timer => "计时器",
        }
    }

    fn cycle(self, forward: bool) -> Self {
        let offset = if forward { 1 } else { Self::ALL.len() - 1 };
        Self::ALL[(self as usize + offset) % Self::ALL.len()]
    }
}

pub struct App {
    pub page: Page,
    pub settings: Settings,
    pub stopwatch: Stopwatch,
    pub timer: Timer,
    pub city: usize,
    pub alarm: usize,
    pub lap: usize,
    pub modal: Option<Modal>,
    pub notices: Vec<String>,
    pub notice: usize,
    pub storage_warning: Option<String>,
    store: Option<Store>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseAction {
    Key(KeyCode),
    Select(usize),
    Preset(std::time::Duration),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputOutcome {
    Ignored,
    Changed,
    Quit,
}

impl App {
    pub fn new(settings: Settings) -> Self {
        Self {
            page: Page::World,
            settings,
            stopwatch: Stopwatch::default(),
            timer: Timer::default(),
            city: 0,
            alarm: 0,
            lap: 0,
            modal: None,
            notices: Vec::new(),
            notice: 0,
            storage_warning: None,
            store: None,
        }
    }

    pub fn open(store: io::Result<Store>) -> Self {
        let loaded = store.and_then(|mut store| Ok((store.load()?, store)));
        match loaded {
            Ok((settings, store)) => {
                let mut app = Self::new(settings);
                app.store = Some(store);
                app
            }
            Err(error) => {
                let mut app = Self::new(Settings::default());
                app.storage_warning = Some(format!("无法读取配置，本次会话采用默认配置。{error}"));
                app
            }
        }
    }

    pub fn theme(&self) -> Theme {
        match self.modal {
            Some(Modal::Theme(selected)) => Theme::ALL[selected],
            _ => self.settings.theme,
        }
    }

    pub fn tick(&mut self, wall: DateTime, now: Instant) -> bool {
        let before = self.notices.len();
        for alarm in &mut self.settings.alarms {
            if alarm.check(wall) {
                let name = if alarm.name.is_empty() {
                    "闹钟"
                } else {
                    &alarm.name
                };
                self.notices
                    .push(format!("{}  {name}", alarm.time.strftime("%H:%M")));
            }
        }
        if self.notices.len() > before {
            self.save();
        }
        if self.timer.check(now) {
            self.notices.push("倒计时结束".into());
        }
        self.notices.len() > before
    }

    pub fn key(&mut self, key: KeyEvent, now: Instant) -> InputOutcome {
        use InputOutcome::{Changed, Ignored, Quit};
        if key.kind == KeyEventKind::Release {
            return Ignored;
        }
        let pressed = key.kind == KeyEventKind::Press;
        let code = letter_key(key.code);
        if is_interrupt(key) {
            return Quit;
        }
        if key
            .modifiers
            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
        {
            return Ignored;
        }
        if !self.notices.is_empty() {
            return match code {
                KeyCode::Enter if pressed => {
                    self.notices.clear();
                    self.notice = 0;
                    Changed
                }
                KeyCode::Up | KeyCode::Down => {
                    move_selection(&mut self.notice, self.notices.len(), code == KeyCode::Down)
                }
                _ => Ignored,
            };
        }
        if let Some(modal) = self.modal.take() {
            self.modal = self.modal_key(modal, key);
            return Changed;
        }
        match code {
            KeyCode::Char('q') if pressed => return Quit,
            KeyCode::Char('?') if pressed => self.modal = Some(Modal::Help),
            KeyCode::Char('t') if pressed => {
                let selected = Theme::ALL
                    .iter()
                    .position(|&theme| theme == self.settings.theme)
                    .expect("the saved theme is present in the picker");
                self.modal = Some(Modal::Theme(selected));
            }
            KeyCode::Char(number @ '1'..='4') if pressed => {
                let page = Page::ALL[number as usize - '1' as usize];
                if self.page == page {
                    return Ignored;
                }
                self.page = page;
            }
            KeyCode::Tab | KeyCode::BackTab if pressed => {
                self.page = self
                    .page
                    .cycle(code == KeyCode::Tab && !key.modifiers.contains(KeyModifiers::SHIFT));
            }
            _ => return self.page_key(code, pressed, now),
        }
        Changed
    }

    pub fn mouse(&mut self, action: MouseAction, now: Instant) -> InputOutcome {
        use InputOutcome::{Changed, Ignored};
        match action {
            MouseAction::Key(code) => self.key(KeyEvent::new(code, KeyModifiers::NONE), now),
            MouseAction::Preset(duration) => {
                if self.notices.is_empty()
                    && self.modal.is_none()
                    && self.page == Page::Timer
                    && self.timer.can_edit()
                {
                    self.timer.duration = duration;
                    self.timer.phase = TimerPhase::Ready;
                    return Changed;
                }
                Ignored
            }
            MouseAction::Select(index) => {
                if !self.notices.is_empty() {
                    return Ignored;
                }
                match &mut self.modal {
                    Some(Modal::Theme(selected)) if index < Theme::ALL.len() => *selected = index,
                    Some(Modal::City(picker)) if index < picker.matches.len() => {
                        picker.selected = index;
                    }
                    Some(Modal::Alarm(editor)) if index < 3 => {
                        editor.field = index;
                        if index == 2 {
                            return self.mouse(MouseAction::Key(KeyCode::Right), now);
                        }
                    }
                    None => match self.page {
                        Page::World if index < self.settings.cities.len() => self.city = index,
                        Page::Alarms if index < self.settings.alarms.len() => self.alarm = index,
                        Page::Stopwatch
                            if index < self.stopwatch.laps.len() && self.lap != index =>
                        {
                            self.lap = index;
                        }
                        _ => return Ignored,
                    },
                    _ => return Ignored,
                }
                Changed
            }
        }
    }

    fn page_key(&mut self, code: KeyCode, pressed: bool, now: Instant) -> InputOutcome {
        use InputOutcome::{Changed, Ignored};
        match self.page {
            Page::World => match code {
                KeyCode::Up | KeyCode::Down => {
                    return move_selection(
                        &mut self.city,
                        self.settings.cities.len(),
                        code == KeyCode::Down,
                    );
                }
                KeyCode::Char('a') if pressed => {
                    self.modal = Some(Modal::City(CityPicker {
                        query: String::new(),
                        matches: city_matches("", &self.settings.cities),
                        selected: 0,
                    }));
                }
                KeyCode::Delete if pressed && self.city < self.settings.cities.len() => {
                    self.settings.cities.remove(self.city);
                    self.city = self.city.min(self.settings.cities.len().saturating_sub(1));
                    self.save();
                }
                _ => return Ignored,
            },
            Page::Alarms => match code {
                KeyCode::Up | KeyCode::Down => {
                    return move_selection(
                        &mut self.alarm,
                        self.settings.alarms.len(),
                        code == KeyCode::Down,
                    );
                }
                KeyCode::Char('a') if pressed => {
                    self.modal = Some(Modal::Alarm(AlarmEditor::new(None)));
                }
                KeyCode::Char('e') if pressed => {
                    let Some(alarm) = self.settings.alarms.get(self.alarm) else {
                        return Ignored;
                    };
                    self.modal = Some(Modal::Alarm(AlarmEditor::new(Some((self.alarm, alarm)))));
                }
                KeyCode::Char(' ') if pressed => {
                    let Some(alarm) = self.settings.alarms.get_mut(self.alarm) else {
                        return Ignored;
                    };
                    alarm.enabled = !alarm.enabled;
                    if alarm.enabled && alarm.repeat == Repeat::Once {
                        alarm.last_fired = None;
                    }
                    self.save();
                }
                KeyCode::Delete if pressed && self.alarm < self.settings.alarms.len() => {
                    self.settings.alarms.remove(self.alarm);
                    self.alarm = self.alarm.min(self.settings.alarms.len().saturating_sub(1));
                    self.save();
                }
                _ => return Ignored,
            },
            Page::Stopwatch => match code {
                KeyCode::Up | KeyCode::Down => {
                    return move_selection(
                        &mut self.lap,
                        self.stopwatch.laps.len(),
                        code == KeyCode::Down,
                    );
                }
                KeyCode::Char(' ') if pressed => self.stopwatch.toggle(now),
                KeyCode::Char('l') if pressed && self.stopwatch.is_running() => {
                    self.stopwatch.record_lap(now);
                    self.lap = 0;
                }
                KeyCode::Char('r') if pressed => {
                    self.stopwatch = Stopwatch::default();
                    self.lap = 0;
                }
                _ => return Ignored,
            },
            Page::Timer => match code {
                KeyCode::Left | KeyCode::Right if self.timer.can_edit() => {
                    self.timer.select_preset(code == KeyCode::Right);
                }
                KeyCode::Char('e') if pressed && self.timer.can_edit() => {
                    self.modal = Some(Modal::Timer(TimerEditor {
                        time: TimeInput::new(&hms(self.timer.duration.as_secs()), 6),
                        error: false,
                    }));
                }
                KeyCode::Char(' ') if pressed => self.timer.toggle(now),
                KeyCode::Char('r') if pressed && self.timer.phase != TimerPhase::Ready => {
                    self.timer.phase = TimerPhase::Ready;
                }
                _ => return Ignored,
            },
        }
        Changed
    }

    fn modal_key(&mut self, mut modal: Modal, key: KeyEvent) -> Option<Modal> {
        let pressed = key.kind == KeyEventKind::Press;
        if key.code == KeyCode::Esc && pressed {
            return None;
        }
        match &mut modal {
            Modal::Theme(selected) => match key.code {
                KeyCode::Up | KeyCode::Down => {
                    move_selection(selected, Theme::ALL.len(), key.code == KeyCode::Down);
                }
                KeyCode::Enter if pressed => {
                    self.settings.theme = Theme::ALL[*selected];
                    self.save();
                    return None;
                }
                _ => {}
            },
            Modal::Help => {
                if pressed && matches!(key.code, KeyCode::Char('?') | KeyCode::Enter) {
                    return None;
                }
            }
            Modal::City(picker) => match key.code {
                KeyCode::Enter if pressed => {
                    if let Some(zone) = picker.matches.get(picker.selected) {
                        self.city = self.settings.cities.len();
                        self.settings.cities.push(zone.clone());
                        self.save();
                        return None;
                    }
                }
                KeyCode::Up | KeyCode::Down => {
                    move_selection(
                        &mut picker.selected,
                        picker.matches.len(),
                        key.code == KeyCode::Down,
                    );
                }
                _ => {
                    if edit_text(&mut picker.query, key.code, 100) {
                        picker.matches = city_matches(&picker.query, &self.settings.cities);
                        picker.selected = 0;
                    }
                }
            },
            Modal::Alarm(editor) => match key.code {
                KeyCode::Enter if pressed => {
                    if self.save_alarm(editor) {
                        return None;
                    }
                    editor.error = true;
                }
                KeyCode::Up | KeyCode::BackTab => editor.field = (editor.field + 2) % 3,
                KeyCode::Down | KeyCode::Tab => editor.field = (editor.field + 1) % 3,
                code => match editor.field {
                    0 => {
                        editor.time.key(code);
                        editor.error = false;
                    }
                    1 => {
                        edit_text(&mut editor.name, code, 40);
                    }
                    _ if pressed
                        && matches!(code, KeyCode::Left | KeyCode::Right | KeyCode::Char(' ')) =>
                    {
                        editor.repeat = match editor.repeat {
                            Repeat::Once => Repeat::Daily,
                            Repeat::Daily => Repeat::Once,
                        };
                    }
                    _ => {}
                },
            },
            Modal::Timer(editor) => match key.code {
                KeyCode::Enter if pressed => {
                    if let Some(duration) = parse_timer_duration(&editor.time.formatted()) {
                        self.timer.duration = duration;
                        self.timer.phase = TimerPhase::Ready;
                        return None;
                    }
                    editor.error = true;
                }
                code => {
                    editor.time.key(code);
                    editor.error = false;
                }
            },
        }
        Some(modal)
    }

    fn save_alarm(&mut self, editor: &AlarmEditor) -> bool {
        let Some(time) = parse_alarm_time(&editor.time.formatted()) else {
            return false;
        };
        let name = editor.name.trim().to_owned();
        if let Some(index) = editor.index {
            let alarm = &mut self.settings.alarms[index];
            if editor.repeat == Repeat::Once
                && (alarm.time != time || alarm.repeat != editor.repeat)
            {
                alarm.last_fired = None;
            }
            alarm.time = time;
            alarm.name = name;
            alarm.repeat = editor.repeat;
        } else {
            self.alarm = self.settings.alarms.len();
            self.settings.alarms.push(Alarm {
                time,
                name,
                repeat: editor.repeat,
                enabled: true,
                last_fired: None,
            });
        }
        self.save();
        true
    }

    fn save(&mut self) {
        if let Some(store) = &mut self.store {
            self.storage_warning = match store.save(&self.settings) {
                Ok(SaveOutcome::Saved) => None,
                Ok(SaveOutcome::Conflict) => {
                    Some("配置冲突。修改仅在此窗口，请记录后重启。".into())
                }
                Err(error) => Some(format!("无法保存配置。{error}")),
            };
        }
    }
}

pub fn is_interrupt(key: KeyEvent) -> bool {
    key.kind != KeyEventKind::Release
        && letter_key(key.code) == KeyCode::Char('c')
        && key.modifiers.contains(KeyModifiers::CONTROL)
}

fn letter_key(code: KeyCode) -> KeyCode {
    match code {
        KeyCode::Char(character) => KeyCode::Char(character.to_ascii_lowercase()),
        other => other,
    }
}

fn move_selection(selected: &mut usize, len: usize, down: bool) -> InputOutcome {
    let next = if down {
        selected.saturating_add(1).min(len.saturating_sub(1))
    } else {
        selected.saturating_sub(1)
    };
    if next == *selected {
        return InputOutcome::Ignored;
    }
    *selected = next;
    InputOutcome::Changed
}

fn edit_text(text: &mut String, key: KeyCode, maximum: usize) -> bool {
    match key {
        KeyCode::Backspace => text.pop().is_some(),
        KeyCode::Delete if !text.is_empty() => {
            text.clear();
            true
        }
        KeyCode::Char(character) if !character.is_control() && text.chars().count() < maximum => {
            text.push(character);
            true
        }
        _ => false,
    }
}

pub enum Modal {
    Theme(usize),
    Help,
    City(CityPicker),
    Alarm(AlarmEditor),
    Timer(TimerEditor),
}

pub struct CityPicker {
    pub query: String,
    pub matches: Vec<String>,
    pub selected: usize,
}

pub struct AlarmEditor {
    pub index: Option<usize>,
    pub time: TimeInput,
    pub name: String,
    pub repeat: Repeat,
    pub field: usize,
    pub error: bool,
}

impl AlarmEditor {
    fn new(existing: Option<(usize, &Alarm)>) -> Self {
        let time = existing.map_or_else(
            || "07:00".to_owned(),
            |(_, alarm)| alarm.time.strftime("%H:%M").to_string(),
        );
        Self {
            index: existing.map(|(index, _)| index),
            time: TimeInput::new(&time, 4),
            name: existing.map_or_else(String::new, |(_, alarm)| alarm.name.clone()),
            repeat: existing.map_or(Repeat::Once, |(_, alarm)| alarm.repeat),
            field: 0,
            error: false,
        }
    }
}

pub struct TimerEditor {
    pub time: TimeInput,
    pub error: bool,
}

pub struct TimeInput {
    digits: String,
    maximum: usize,
    replace_on_type: bool,
}

impl TimeInput {
    fn new(time: &str, maximum: usize) -> Self {
        Self {
            digits: time.chars().filter(char::is_ascii_digit).collect(),
            maximum,
            replace_on_type: true,
        }
    }

    fn key(&mut self, key: KeyCode) {
        match key {
            KeyCode::Char(digit) if digit.is_ascii_digit() => {
                if self.replace_on_type {
                    self.digits.clear();
                }
                self.replace_on_type = false;
                if self.digits.len() < self.maximum {
                    self.digits.push(digit);
                }
            }
            KeyCode::Backspace => {
                self.replace_on_type = false;
                self.digits.pop();
            }
            KeyCode::Delete => {
                self.replace_on_type = false;
                self.digits.clear();
            }
            _ => {}
        }
    }

    pub fn formatted(&self) -> String {
        self.format_digits(false)
    }

    pub fn preview(&self) -> String {
        self.format_digits(true)
    }

    fn format_digits(&self, placeholders: bool) -> String {
        let mut output = String::with_capacity(self.maximum + 2);
        let count = if placeholders {
            self.maximum
        } else {
            self.digits.len()
        };
        for index in 0..count {
            if index > 0 && index % 2 == 0 {
                output.push(':');
            }
            let byte = self.digits.as_bytes().get(index).copied().unwrap_or(b'_');
            output.push(char::from(byte));
        }
        output
    }
}
