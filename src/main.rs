mod api;
mod app;
mod oauth;
mod types;
mod ui;

use app::{App, InputField, Mode, Panel};
use chrono::{Datelike, Duration, NaiveDate, Local, DateTime};
use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{Terminal, backend::CrosstermBackend};
use std::collections::HashSet;
use std::sync::mpsc;
use std::thread;
use types::{CreateEvent, UpdateEvent};

enum ApiResult {
    Fetched(Vec<types::Event>),
    Added(types::Event),
    Updated(types::Event),
    Deleted(String),
    Error(String),
}

fn adjust_time(time_str: &str, delta_minutes: i64) -> String {
    let parts: Vec<&str> = time_str.split(':').collect();
    if parts.len() != 2 {
        return time_str.to_string();
    }
    let hour: u32 = parts[0].parse().unwrap_or(9);
    let min: u32 = parts[1].parse().unwrap_or(0);
    
    let total_mins = (hour as i64 * 60 + min as i64 + delta_minutes).rem_euclid(24 * 60);
    let new_hour = total_mins / 60;
    let new_min = total_mins % 60;
    format!("{:02}:{:02}", new_hour, new_min)
}

fn format_time_input(input: &str, new_char: char) -> String {
    let mut digits: String = input.chars().filter(|c| c.is_ascii_digit()).collect();
    if new_char.is_ascii_digit() {
        digits.push(new_char);
    }
    digits.truncate(4);
    
    match digits.len() {
        0 => String::new(),
        1 | 2 => digits,
        3 => format!("{}:{}", &digits[0..2], &digits[2..3]),
        _ => format!("{}:{}", &digits[0..2], &digits[2..4]),
    }
}

fn main() -> anyhow::Result<()> {
    enable_raw_mode()?;
    let mut stdout = std::io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut app = App::new();
    
    let (tx, rx) = mpsc::channel();
    
    app.status = String::from("loading...");
    let tx_clone = tx.clone();
    thread::spawn(move || {
        match api::get_events() {
            Ok(events) => { let _ = tx_clone.send(ApiResult::Fetched(events)); }
            Err(e) => { let _ = tx_clone.send(ApiResult::Error(e.to_string())); }
        }
    });

    let mut last_check: Option<DateTime<Local>> = None;
    let mut notified_events: HashSet<String> = HashSet::new();

    loop {
        terminal.draw(|f| ui::draw(f, &app))?;

        while let Ok(result) = rx.try_recv() {
            match result {
                ApiResult::Fetched(events) => {
                    app.events = events;
                    app.status = String::from("ready");
                }
                ApiResult::Added(event) => {
                    app.events.push(event);
                    app.status = String::from("added");
                }
                ApiResult::Updated(event) => {
                    if let Some(ev) = app.events.iter_mut().find(|e| e.id == event.id) {
                        *ev = event;
                    }
                    app.status = String::from("updated");
                }
                ApiResult::Deleted(id) => {
                    app.events.retain(|e| e.id != id);
                    app.selected_event_idx = app.selected_event_idx.saturating_sub(1);
                    app.status = String::from("deleted");
                }
                ApiResult::Error(e) => {
                    app.status = format!("error: {}", e);
                }
            }
        }

        let now = Local::now();
        if last_check.map_or(true, |last| now.signed_duration_since(last) >= Duration::seconds(30)) {
            last_check = Some(now);
            for event in &app.events {
                if notified_events.contains(&event.id) {
                    continue;
                }
                let event_id = event.id.clone();
                if let Ok(start_dt) = DateTime::parse_from_rfc3339(&event.start_at) {
                    let start_local = start_dt.with_timezone(&Local);
                    let notify_mins = if event.notify_minutes >= 0 { event.notify_minutes as i64 } else { 10 };
                    let notify_time = start_local - Duration::minutes(notify_mins);
                    
                    if now >= notify_time && now < start_local + Duration::minutes(5) {
                        let title = format!("予定の {}分前", notify_mins);
                        let body = format!("{}: {}", start_local.format("%H:%M"), event.title);
                        let _ = std::process::Command::new("notify-send")
                            .arg("-u")
                            .arg("normal")
                            .arg(&title)
                            .arg(&body)
                            .spawn();
                        notified_events.insert(event_id);
                    }
                }
            }
        }

        if event::poll(std::time::Duration::from_millis(50))? {
            if let Event::Key(key) = event::read()? {
                if key.kind != KeyEventKind::Press {
                    continue;
                }

                let is_loading = app.status == "loading...";

                match &app.mode {
                    Mode::Normal => {
                        if is_loading {
                            if key.code == KeyCode::Char('q') {
                                break;
                            }
                            continue;
                        }
                        match key.code {
                            KeyCode::Char('q') => break,

                            KeyCode::Left | KeyCode::Char('h') => {
                                if matches!(app.focus_panel, Panel::Calendar) {
                                    app.selected_date -= Duration::days(1);
                                    app.selected_event_idx = 0;
                                }
                            }
                            KeyCode::Right | KeyCode::Char('l') => {
                                if matches!(app.focus_panel, Panel::Calendar) {
                                    app.selected_date += Duration::days(1);
                                    app.selected_event_idx = 0;
                                }
                            }
                            KeyCode::Up | KeyCode::Char('k') => match app.focus_panel {
                                Panel::Calendar => {
                                    app.selected_date -= Duration::days(7);
                                    app.selected_event_idx = 0;
                                }
                                Panel::EventList => {
                                    app.selected_event_idx = app.selected_event_idx.saturating_sub(1);
                                }
                            },
                            KeyCode::Down | KeyCode::Char('j') => match app.focus_panel {
                                Panel::Calendar => {
                                    app.selected_date += Duration::days(7);
                                    app.selected_event_idx = 0;
                                }
                                Panel::EventList => {
                                    let max = app.selected_events().len().saturating_sub(1);
                                    if app.selected_event_idx < max {
                                        app.selected_event_idx += 1;
                                    }
                                }
                            },

                            KeyCode::Char('H') => {
                                let d = app.selected_date;
                                let month = if d.month() == 1 { 12 } else { d.month() - 1 };
                                let year = if d.month() == 1 { d.year() - 1 } else { d.year() };
                                let day = d.day().min(days_in_month(year, month));
                                app.selected_date = NaiveDate::from_ymd_opt(year, month, day).unwrap();
                                app.selected_event_idx = 0;
                            }
                            KeyCode::Char('L') => {
                                let d = app.selected_date;
                                let month = if d.month() == 12 { 1 } else { d.month() + 1 };
                                let year = if d.month() == 12 { d.year() + 1 } else { d.year() };
                                let day = d.day().min(days_in_month(year, month));
                                app.selected_date = NaiveDate::from_ymd_opt(year, month, day).unwrap();
                                app.selected_event_idx = 0;
                            }

                            KeyCode::Tab => {
                                app.focus_panel = match app.focus_panel {
                                    Panel::Calendar => Panel::EventList,
                                    Panel::EventList => Panel::Calendar,
                                };
                            }

                            KeyCode::Char('a') => {
                                app.input_title.clear();
                                app.input_start = String::from("09:00");
                                app.input_end = String::from("10:00");
                                app.input_description.clear();
                                app.input_notify = String::from("10"); // デフォルト10分前
                                app.mode = Mode::Input(InputField::Title);
                            }

                            KeyCode::Char('e') => {
                                if matches!(app.focus_panel, Panel::EventList) {
                                    let data = app.selected_events()
                                        .get(app.selected_event_idx)
                                        .map(|ev| (ev.id.clone(), ev.title.clone(), ev.start_at.clone(), ev.end_at.clone(), ev.description.clone(), ev.notify_minutes));
                                    if let Some((id, title, start_at, end_at, description, notify_minutes)) = data {
                                        app.input_title = title;
                                        app.input_start = app::utc_to_local_time(&start_at);
                                        app.input_end = app::utc_to_local_time(&end_at);
                                        app.input_description = description;
                                        app.input_notify = notify_minutes.to_string();
                                        app.mode = Mode::Edit(id, InputField::Title);
                                    }
                                }
                            }

                            KeyCode::Char('d') => {
                                if matches!(app.focus_panel, Panel::EventList) {
                                    let id = app.selected_events()
                                        .get(app.selected_event_idx)
                                        .map(|e| e.id.clone());
                                    if let Some(id) = id {
                                        app.status = String::from("loading...");
                                        let tx_clone = tx.clone();
                                        thread::spawn(move || {
                                            match api::delete_event(&id) {
                                                Ok(_) => { let _ = tx_clone.send(ApiResult::Deleted(id)); }
                                                Err(e) => { let _ = tx_clone.send(ApiResult::Error(e.to_string())); }
                                            }
                                        });
                                    }
                                }
                            }

                            _ => {}
                        }
                    }

                    Mode::Input(field) | Mode::Edit(_, field) => {
                        let field = match field {
                            InputField::Title => InputField::Title,
                            InputField::StartTime => InputField::StartTime,
                            InputField::EndTime => InputField::EndTime,
                            InputField::Description => InputField::Description,
                            InputField::NotifyMinutes => InputField::NotifyMinutes,
                        };
                        let is_edit = matches!(app.mode, Mode::Edit(_, _));

                        match field {
                            InputField::Title => match key.code {
                                KeyCode::Esc => app.mode = Mode::Normal,
                                KeyCode::Tab | KeyCode::Enter => {
                                    app.mode = if is_edit {
                                        let id = if let Mode::Edit(id, _) = &app.mode { id.clone() } else { String::new() };
                                        Mode::Edit(id, InputField::StartTime)
                                    } else {
                                        Mode::Input(InputField::StartTime)
                                    };
                                }
                                KeyCode::Backspace => { app.input_title.pop(); }
                                KeyCode::Char(c) => app.input_title.push(c),
                                _ => {}
                            },
                            InputField::StartTime => match key.code {
                                KeyCode::Esc => app.mode = Mode::Normal,
                                KeyCode::Tab | KeyCode::Enter => {
                                    app.mode = if is_edit {
                                        let id = if let Mode::Edit(id, _) = &app.mode { id.clone() } else { String::new() };
                                        Mode::Edit(id, InputField::EndTime)
                                    } else {
                                        Mode::Input(InputField::EndTime)
                                    };
                                }
                                KeyCode::Up | KeyCode::Char('k') => {
                                    app.input_start = adjust_time(&app.input_start, 15);
                                }
                                KeyCode::Down | KeyCode::Char('j') => {
                                    app.input_start = adjust_time(&app.input_start, -15);
                                }
                                KeyCode::Backspace => {
                                    app.input_start.pop();
                                    if app.input_start.ends_with(':') {
                                        app.input_start.pop();
                                    }
                                }
                                KeyCode::Char(c) => {
                                    if c.is_ascii_digit() {
                                        app.input_start = format_time_input(&app.input_start, c);
                                    }
                                }
                                _ => {}
                            },
                            InputField::EndTime => match key.code {
                                KeyCode::Esc => app.mode = Mode::Normal,
                                KeyCode::Tab | KeyCode::Enter => {
                                    app.mode = if is_edit {
                                        let id = if let Mode::Edit(id, _) = &app.mode { id.clone() } else { String::new() };
                                        Mode::Edit(id, InputField::Description)
                                    } else {
                                        Mode::Input(InputField::Description)
                                    };
                                }
                                KeyCode::Up | KeyCode::Char('k') => {
                                    app.input_end = adjust_time(&app.input_end, 15);
                                }
                                KeyCode::Down | KeyCode::Char('j') => {
                                    app.input_end = adjust_time(&app.input_end, -15);
                                }
                                KeyCode::Backspace => {
                                    app.input_end.pop();
                                    if app.input_end.ends_with(':') {
                                        app.input_end.pop();
                                    }
                                }
                                KeyCode::Char(c) => {
                                    if c.is_ascii_digit() {
                                        app.input_end = format_time_input(&app.input_end, c);
                                    }
                                }
                                _ => {}
                            },
                            InputField::Description => match key.code {
                                KeyCode::Esc => app.mode = Mode::Normal,
                                KeyCode::Tab | KeyCode::Enter => {
                                    app.mode = if is_edit {
                                        let id = if let Mode::Edit(id, _) = &app.mode { id.clone() } else { String::new() };
                                        Mode::Edit(id, InputField::NotifyMinutes)
                                    } else {
                                        Mode::Input(InputField::NotifyMinutes)
                                    };
                                }
                                KeyCode::Backspace => { app.input_description.pop(); }
                                KeyCode::Char(c) => app.input_description.push(c),
                                _ => {}
                            },
                            InputField::NotifyMinutes => match key.code {
                                KeyCode::Esc => app.mode = Mode::Normal,
                                KeyCode::Tab => {
                                    app.mode = if is_edit {
                                        let id = if let Mode::Edit(id, _) = &app.mode { id.clone() } else { String::new() };
                                        Mode::Edit(id, InputField::Title)
                                    } else {
                                        Mode::Input(InputField::Title)
                                    };
                                }
                                KeyCode::Up | KeyCode::Char('k') => {
                                    let val: i32 = app.input_notify.parse().unwrap_or(10);
                                    app.input_notify = (val + 5).max(0).to_string();
                                }
                                KeyCode::Down | KeyCode::Char('j') => {
                                    let val: i32 = app.input_notify.parse().unwrap_or(10);
                                    app.input_notify = (val - 5).max(0).to_string();
                                }
                                KeyCode::Backspace => { app.input_notify.pop(); }
                                KeyCode::Char(c) => {
                                    if c.is_ascii_digit() {
                                        app.input_notify.push(c);
                                    }
                                }
                                KeyCode::Enter => {
                                    let date = app.selected_date.format("%Y-%m-%d").to_string();
                                    let start_at = format!("{}T{}:00+09:00", date, app.input_start);
                                    let end_at = format!("{}T{}:00+09:00", date, app.input_end);
                                    let notify_mins: i32 = app.input_notify.parse().unwrap_or(10);

                                    app.status = String::from("loading...");
                                    let tx_clone = tx.clone();

                                    if is_edit {
                                        let id = if let Mode::Edit(id, _) = &app.mode { id.clone() } else { String::new() };
                                        let payload = UpdateEvent {
                                            title: app.input_title.clone(),
                                            start_at: start_at.clone(),
                                            end_at: end_at.clone(),
                                            description: app.input_description.clone(),
                                            notify_minutes: notify_mins,
                                        };
                                        thread::spawn(move || {
                                            match api::update_event(&id, &payload) {
                                                Ok(updated) => { let _ = tx_clone.send(ApiResult::Updated(updated)); }
                                                Err(e) => { let _ = tx_clone.send(ApiResult::Error(e.to_string())); }
                                            }
                                        });
                                    } else {
                                        let payload = CreateEvent {
                                            title: app.input_title.clone(),
                                            start_at,
                                            end_at,
                                            description: app.input_description.clone(),
                                            notify_minutes: notify_mins,
                                        };
                                        thread::spawn(move || {
                                            match api::create_event(&payload) {
                                                Ok(event) => { let _ = tx_clone.send(ApiResult::Added(event)); }
                                                Err(e) => { let _ = tx_clone.send(ApiResult::Error(e.to_string())); }
                                            }
                                        });
                                    }
                                    app.mode = Mode::Normal;
                                }
                                _ => {}
                            },
                        }
                    }
                }
            }
        }
    }

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    Ok(())
}

fn days_in_month(year: i32, month: u32) -> u32 {
    NaiveDate::from_ymd_opt(
        if month == 12 { year + 1 } else { year },
        if month == 12 { 1 } else { month + 1 },
        1,
    )
    .unwrap()
    .pred_opt()
    .unwrap()
    .day()
}
