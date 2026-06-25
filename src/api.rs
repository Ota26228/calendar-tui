use crate::types::{CreateEvent, Event, UpdateEvent};

const BASE_URL: &str = "https://calendar.aramarama.net/api";

pub fn get_events() -> anyhow::Result<Vec<Event>> {
    let events: Vec<Event> = ureq::get(&format!("{BASE_URL}/events"))
        .call()?
        .body_mut()
        .read_json()?;
    Ok(events)
}

pub fn create_event(payload: &CreateEvent) -> anyhow::Result<Event> {
    let event: Event = ureq::post(&format!("{BASE_URL}/events"))
        .send_json(payload)?
        .body_mut()
        .read_json()?;
    Ok(event)
}

pub fn delete_event(id: i32) -> anyhow::Result<()> {
    ureq::delete(&format!("{BASE_URL}/events/{id}")).call()?;
    Ok(())
}

pub fn update_event(id: i32, payload: &UpdateEvent) -> anyhow::Result<Event> {
    let event: Event = ureq::put(&format!("{BASE_URL}/events/{id}"))
        .send_json(payload)?
        .body_mut()
        .read_json()?;
    Ok(event)
}
