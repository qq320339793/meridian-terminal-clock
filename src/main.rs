mod app;
mod clock;
mod settings;
mod theme;
mod ui;

#[cfg(test)]
mod tests;

use std::{
    io::{self, IsTerminal, Write},
    time::{Duration, Instant},
};

use jiff::{ZonedDateTime, civil::DateTime};
use ratatui::{
    DefaultTerminal,
    crossterm::{
        event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode},
        execute,
    },
};

use crate::{
    app::{App, InputOutcome, Page, is_interrupt},
    settings::Store,
};

fn main() -> io::Result<()> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err(io::Error::other("请在交互式终端中运行子午线"));
    }

    let mut app = App::open(Store::user());
    let mut terminal = match ratatui::try_init() {
        Ok(terminal) => terminal,
        Err(error) => {
            let _ = ratatui::try_restore();
            return Err(error);
        }
    };
    let capture = execute!(io::stdout(), EnableMouseCapture).is_ok();
    if capture {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let _ = execute!(io::stdout(), DisableMouseCapture);
            previous(info);
        }));
    }
    let result = run(&mut terminal, &mut app);
    let released = if capture {
        execute!(io::stdout(), DisableMouseCapture)
    } else {
        Ok(())
    };
    let restored = ratatui::try_restore();
    result.and(released).and(restored)
}

fn run(terminal: &mut DefaultTerminal, app: &mut App) -> io::Result<()> {
    let mut dirty = true;
    let mut previous = None;
    let mut last_draw = Instant::now();
    let mut rendered = ui::RenderedFrame::default();

    loop {
        let now = Instant::now();
        let wall = ZonedDateTime::now();
        if app.tick(wall.datetime(), now) {
            bell();
            dirty = true;
        }

        let active = app.modal.is_none() && app.notices.is_empty();
        let frame_interval = match app.page {
            Page::Stopwatch if active && app.stopwatch.is_running() => {
                Some(Duration::from_millis(10))
            }
            Page::Timer if active && matches!(app.timer.phase, clock::TimerPhase::Running(_)) => {
                Some(Duration::from_millis(50))
            }
            _ => None,
        };
        let second = (wall.timestamp().as_second(), wall.offset());
        let animation_due = frame_interval.is_some_and(|interval| now >= last_draw + interval);
        if dirty || previous != Some(second) || animation_due {
            terminal.draw(|frame| rendered = ui::draw(frame, app, &wall, now))?;
            last_draw = now;
            dirty = false;
            previous = Some(second);
        }

        let wait = frame_interval.map_or(Duration::from_millis(100), |interval| {
            let nanos = (last_draw + interval)
                .saturating_duration_since(Instant::now())
                .as_nanos();
            // Crossterm's Windows poll truncates the timeout to whole milliseconds.
            Duration::from_millis(nanos.div_ceil(1_000_000) as u64)
        });
        if event::poll(wait)? {
            let event = event::read()?;
            match handle_event(
                app,
                &rendered,
                event,
                ZonedDateTime::now().datetime(),
                Instant::now(),
            ) {
                EventOutcome::Quit => return Ok(()),
                EventOutcome::Notice => {
                    bell();
                    dirty = true;
                }
                EventOutcome::Redraw => dirty = true,
                EventOutcome::Ignored => {}
            }
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum EventOutcome {
    Ignored,
    Redraw,
    Notice,
    Quit,
}

fn handle_event(
    app: &mut App,
    rendered: &ui::RenderedFrame,
    event: Event,
    wall: DateTime,
    now: Instant,
) -> EventOutcome {
    if matches!(event, Event::Key(key) if is_interrupt(key)) {
        return EventOutcome::Quit;
    }
    if app.tick(wall, now) {
        return EventOutcome::Notice;
    }

    let outcome = match event {
        Event::Key(key) => {
            if key.code == KeyCode::Enter && !app.notices.is_empty() && !rendered.notice_visible {
                return EventOutcome::Ignored;
            }
            app.key(key, now)
        }
        Event::Mouse(event) => {
            let Some(action) = rendered.mouse.action(event) else {
                return EventOutcome::Ignored;
            };
            app.mouse(action, now)
        }
        Event::Resize(_, _) => InputOutcome::Changed,
        _ => return EventOutcome::Ignored,
    };

    match outcome {
        InputOutcome::Ignored => EventOutcome::Ignored,
        InputOutcome::Changed => EventOutcome::Redraw,
        InputOutcome::Quit => EventOutcome::Quit,
    }
}

fn bell() {
    let mut output = io::stdout().lock();
    let _ = output.write_all(b"\x07").and_then(|()| output.flush());
}
