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

use jiff::ZonedDateTime;
use ratatui::{
    DefaultTerminal,
    crossterm::{
        event::{self, DisableMouseCapture, EnableMouseCapture, Event},
        execute,
    },
};

use crate::{
    app::{App, Page},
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
    let mut mouse = ui::MouseTargets::default();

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
        if dirty || previous != Some(second) || frame_interval.is_some() {
            terminal.draw(|frame| mouse = ui::draw(frame, app, &wall, now))?;
            dirty = false;
            previous = Some(second);
        }

        if event::poll(frame_interval.unwrap_or(Duration::from_millis(100)))? {
            match event::read()? {
                Event::Key(key) => {
                    let now = Instant::now();
                    if app.tick(ZonedDateTime::now().datetime(), now) {
                        bell();
                    }
                    if app.key(key, now) {
                        return Ok(());
                    }
                    dirty = true;
                }
                Event::Mouse(event) => {
                    if let Some(action) = mouse.action(event) {
                        let now = Instant::now();
                        if app.tick(ZonedDateTime::now().datetime(), now) {
                            bell();
                        } else if app.mouse(action, now) {
                            return Ok(());
                        }
                        dirty = true;
                    }
                }
                Event::Resize(_, _) => {
                    mouse = ui::MouseTargets::default();
                    dirty = true;
                }
                _ => {}
            }
        }
    }
}

fn bell() {
    let mut output = io::stdout().lock();
    let _ = output.write_all(b"\x07").and_then(|()| output.flush());
}
