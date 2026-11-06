use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Event {
    pub id: String,
    pub title: String,
    pub start_at: String,
    pub end_at: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_notify")]
    pub notify_minutes: i32,
}

fn default_notify() -> i32 { -1 }

#[derive(Debug, Serialize)]
pub struct CreateEvent {
    pub title: String,
    pub start_at: String,
    pub end_at: String,
    pub description: String,
    pub notify_minutes: i32,
}

#[derive(Debug, Serialize)]
pub struct UpdateEvent {
    pub title: String,
    pub start_at: String,
    pub end_at: String,
    pub description: String,
    pub notify_minutes: i32,
}
