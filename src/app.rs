use chrono::{DateTime, Datelike, FixedOffset, Local, NaiveDate, Utc};
use crate::types::Event;

pub enum Mode {
    Normal,
    Input(InputField),
    Edit(String, InputField), // editing event id (Google event id)
}

pub enum InputField {
    Title,
    StartTime,
    EndTime,
    Description,
    NotifyMinutes,
}

pub struct App {
    pub events: Vec<Event>,
    pub selected_date: NaiveDate,
    pub selected_event_idx: usize,
    pub mode: Mode,
    pub input_title: String,
    pub input_start: String,
    pub input_end: String,
    pub input_description: String,
    pub input_notify: String,
    pub focus_panel: Panel,
    pub status: String,
}

pub enum Panel {
    Calendar,
    EventList,
}

// UTC ISO文字列をJSTのローカル日付に変換
pub fn utc_to_local_date(iso: &str) -> NaiveDate {
    iso.parse::<DateTime<Utc>>()
        .map(|dt| dt.with_timezone(&Local).date_naive())
        .unwrap_or_else(|_| NaiveDate::from_ymd_opt(2000, 1, 1).unwrap())
}

// UTC ISO文字列をJSTのHH:MM文字列に変換
pub fn utc_to_local_time(iso: &str) -> String {
    let jst = FixedOffset::east_opt(9 * 3600).unwrap();
    iso.parse::<DateTime<Utc>>()
        .map(|dt| dt.with_timezone(&jst).format("%H:%M").to_string())
        .unwrap_or_else(|_| iso[11..16].to_string())
}

impl App {
    pub fn new() -> Self {
        Self {
            events: vec![],
            selected_date: Local::now().date_naive(),
            selected_event_idx: 0,
            mode: Mode::Normal,
            input_title: String::new(),
            input_start: String::from("09:00"),
            input_end: String::from("10:00"),
            input_description: String::new(),
            input_notify: String::from("10"),
            focus_panel: Panel::Calendar,
            status: String::from("ready"),
        }
    }

    pub fn selected_events(&self) -> Vec<&Event> {
        self.events
            .iter()
            .filter(|e| utc_to_local_date(&e.start_at) == self.selected_date)
            .collect()
    }

    pub fn current_month_start(&self) -> NaiveDate {
        NaiveDate::from_ymd_opt(self.selected_date.year(), self.selected_date.month(), 1).unwrap()
    }

    pub fn has_events_on(&self, date: NaiveDate) -> bool {
        self.events.iter().any(|e| utc_to_local_date(&e.start_at) == date)
    }
}
