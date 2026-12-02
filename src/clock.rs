use std::time::{Duration, Instant};

use jiff::civil::{Date, DateTime, Time, Weekday};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub enum Repeat {
    Once,
    Daily,
}

impl Repeat {
    pub fn label(self) -> &'static str {
        match self {
            Self::Once => "单次",
            Self::Daily => "每天",
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct Alarm {
    pub time: Time,
    pub name: String,
    pub repeat: Repeat,
    pub enabled: bool,
    pub last_fired: Option<Date>,
}

impl Alarm {
    pub fn check(&mut self, now: DateTime) -> bool {
        let today = now.date();
        if !self.enabled
            || self.last_fired.is_some_and(|last| last >= today)
            || self.time.hour() != now.hour()
            || self.time.minute() != now.minute()
        {
            return false;
        }

        self.last_fired = Some(today);
        if self.repeat == Repeat::Once {
            self.enabled = false;
        }
        true
    }
}

#[derive(Default)]
pub struct Stopwatch {
    accumulated: Duration,
    started_at: Option<Instant>,
    pub laps: Vec<Lap>,
}

pub struct Lap {
    pub split: Duration,
    pub total: Duration,
}

impl Stopwatch {
    pub fn is_running(&self) -> bool {
        self.started_at.is_some()
    }

    pub fn elapsed(&self, now: Instant) -> Duration {
        self.accumulated
            + self
                .started_at
                .map_or(Duration::ZERO, |start| now.saturating_duration_since(start))
    }

    pub fn toggle(&mut self, now: Instant) {
        if self.is_running() {
            self.accumulated = self.elapsed(now);
            self.started_at = None;
        } else {
            self.started_at = Some(now);
        }
    }

    pub fn record_lap(&mut self, now: Instant) {
        if self.is_running() {
            let total = self.elapsed(now);
            let previous = self.laps.last().map_or(Duration::ZERO, |lap| lap.total);
            self.laps.push(Lap {
                split: total.saturating_sub(previous),
                total,
            });
        }
    }
}

pub const PRESETS: [Duration; 3] = [
    Duration::from_secs(5 * 60),
    Duration::from_secs(15 * 60),
    Duration::from_secs(25 * 60),
];
pub const MAX_TIMER_SECONDS: u64 = 99 * 3600 + 59 * 60 + 59;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TimerPhase {
    Ready,
    Running(Instant),
    Paused(Duration),
    Finished,
}

pub struct Timer {
    pub duration: Duration,
    pub phase: TimerPhase,
}

impl Default for Timer {
    fn default() -> Self {
        Self {
            duration: PRESETS[0],
            phase: TimerPhase::Ready,
        }
    }
}

impl Timer {
    pub fn remaining(&self, now: Instant) -> Duration {
        match self.phase {
            TimerPhase::Ready => self.duration,
            TimerPhase::Running(deadline) => deadline.saturating_duration_since(now),
            TimerPhase::Paused(remaining) => remaining,
            TimerPhase::Finished => Duration::ZERO,
        }
    }

    pub fn toggle(&mut self, now: Instant) {
        self.phase = match self.phase {
            TimerPhase::Ready | TimerPhase::Finished => TimerPhase::Running(now + self.duration),
            TimerPhase::Running(_) => TimerPhase::Paused(self.remaining(now)),
            TimerPhase::Paused(remaining) => TimerPhase::Running(now + remaining),
        };
    }

    pub fn check(&mut self, now: Instant) -> bool {
        if matches!(self.phase, TimerPhase::Running(deadline) if now >= deadline) {
            self.phase = TimerPhase::Finished;
            return true;
        }
        false
    }

    pub fn can_edit(&self) -> bool {
        matches!(self.phase, TimerPhase::Ready | TimerPhase::Finished)
    }

    pub fn select_preset(&mut self, forward: bool) {
        let index = PRESETS.iter().position(|preset| *preset == self.duration);
        let index = match (index, forward) {
            (Some(index), true) => (index + 1) % PRESETS.len(),
            (Some(index), false) => (index + PRESETS.len() - 1) % PRESETS.len(),
            (None, true) => 0,
            (None, false) => PRESETS.len() - 1,
        };
        self.duration = PRESETS[index];
        self.phase = TimerPhase::Ready;
    }
}

pub fn parse_alarm_time(value: &str) -> Option<Time> {
    let (hour, minute) = value.split_once(':')?;
    Time::new(parse_pair(hour)? as i8, parse_pair(minute)? as i8, 0, 0).ok()
}

pub fn parse_timer_duration(value: &str) -> Option<Duration> {
    let (hour, rest) = value.split_once(':')?;
    let (minute, second) = rest.split_once(':')?;
    let hours = u64::from(parse_pair(hour)?);
    let minutes = u64::from(parse_pair(minute)?);
    let seconds = u64::from(parse_pair(second)?);
    let total = hours * 3600 + minutes * 60 + seconds;
    (minutes < 60 && seconds < 60 && (1..=MAX_TIMER_SECONDS).contains(&total))
        .then(|| Duration::from_secs(total))
}

fn parse_pair(value: &str) -> Option<u32> {
    if value.len() != 2 || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    value.parse().ok()
}

pub fn hms(seconds: u64) -> String {
    format!(
        "{:02}:{:02}:{:02}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    )
}

pub fn stopwatch_text(elapsed: Duration) -> String {
    format!(
        "{}.{:02}",
        hms(elapsed.as_secs()),
        elapsed.subsec_millis() / 10
    )
}

pub fn remaining_seconds(remaining: Duration) -> u64 {
    remaining.as_secs() + u64::from(remaining.subsec_nanos() > 0)
}

pub fn seconds_since_midnight(time: Time) -> u32 {
    time.hour() as u32 * 3600 + time.minute() as u32 * 60 + time.second() as u32
}

pub fn weekday(day: Weekday) -> &'static str {
    use Weekday::*;
    match day {
        Monday => "星期一",
        Tuesday => "星期二",
        Wednesday => "星期三",
        Thursday => "星期四",
        Friday => "星期五",
        Saturday => "星期六",
        Sunday => "星期日",
    }
}
