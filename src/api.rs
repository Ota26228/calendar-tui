// Google Calendar API v3 client (primary calendar). Replaces the old
// self-hosted REST backend; events are read from / written to Google directly,
// so the TUI and Google stay in sync in both directions.
use crate::oauth;
use crate::types::{CreateEvent, Event, UpdateEvent};
use anyhow::{anyhow, Result};
use serde_json::{json, Value};

const CAL: &str = "https://www.googleapis.com/calendar/v3/calendars/primary/events";

fn bearer() -> Result<String> {
    Ok(format!("Bearer {}", oauth::access_token()?))
}

// Google event JSON -> our Event. Returns None for entries we can't map
// (e.g. events without a start time).
fn event_from_json(v: &Value) -> Option<Event> {
    let id = v.get("id")?.as_str()?.to_string();
    let title = v
        .get("summary")
        .and_then(|s| s.as_str())
        .unwrap_or("(タイトルなし)")
        .to_string();
    let description = v
        .get("description")
        .and_then(|s| s.as_str())
        .unwrap_or("")
        .to_string();
    let pick = |key: &str| -> Option<String> {
        let node = v.get(key)?;
        node.get("dateTime")
            .or_else(|| node.get("date"))
            .and_then(|s| s.as_str())
            .map(|s| s.to_string())
    };
    let start_at = pick("start")?;
    let end_at = pick("end").unwrap_or_else(|| start_at.clone());
    let notify_minutes = v
        .get("reminders")
        .and_then(|r| r.get("overrides"))
        .and_then(|o| o.as_array())
        .and_then(|arr| arr.first())
        .and_then(|o| o.get("minutes"))
        .and_then(|m| m.as_i64())
        .map(|m| m as i32)
        .unwrap_or(-1);
    Some(Event { id, title, start_at, end_at, description, notify_minutes })
}

fn reminders(notify_minutes: i32) -> Value {
    if notify_minutes >= 0 {
        json!({ "useDefault": false, "overrides": [ { "method": "popup", "minutes": notify_minutes } ] })
    } else {
        json!({ "useDefault": true })
    }
}

fn body(title: &str, start_at: &str, end_at: &str, description: &str, notify_minutes: i32) -> Value {
    json!({
        "summary": title,
        "description": description,
        "start": { "dateTime": start_at },
        "end": { "dateTime": end_at },
        "reminders": reminders(notify_minutes),
    })
}

pub fn get_events() -> Result<Vec<Event>> {
    let auth = bearer()?;
    let time_min = (chrono::Utc::now() - chrono::Duration::days(90)).to_rfc3339();
    let time_max = (chrono::Utc::now() + chrono::Duration::days(365)).to_rfc3339();
    let v: Value = ureq::get(CAL)
        .header("Authorization", &auth)
        .query("singleEvents", "true")
        .query("orderBy", "startTime")
        .query("maxResults", "2500")
        .query("timeMin", &time_min)
        .query("timeMax", &time_max)
        .call()?
        .body_mut()
        .read_json()?;
    let items = v.get("items").and_then(|i| i.as_array());
    Ok(items
        .map(|arr| arr.iter().filter_map(event_from_json).collect())
        .unwrap_or_default())
}

pub fn create_event(payload: &CreateEvent) -> Result<Event> {
    let auth = bearer()?;
    let v: Value = ureq::post(CAL)
        .header("Authorization", &auth)
        .send_json(body(
            &payload.title,
            &payload.start_at,
            &payload.end_at,
            &payload.description,
            payload.notify_minutes,
        ))?
        .body_mut()
        .read_json()?;
    event_from_json(&v).ok_or_else(|| anyhow!("作成結果の解析に失敗しました"))
}

pub fn update_event(id: &str, payload: &UpdateEvent) -> Result<Event> {
    let auth = bearer()?;
    let v: Value = ureq::patch(&format!("{CAL}/{id}"))
        .header("Authorization", &auth)
        .send_json(body(
            &payload.title,
            &payload.start_at,
            &payload.end_at,
            &payload.description,
            payload.notify_minutes,
        ))?
        .body_mut()
        .read_json()?;
    event_from_json(&v).ok_or_else(|| anyhow!("更新結果の解析に失敗しました"))
}

pub fn delete_event(id: &str) -> Result<()> {
    let auth = bearer()?;
    ureq::delete(&format!("{CAL}/{id}"))
        .header("Authorization", &auth)
        .call()?;
    Ok(())
}
