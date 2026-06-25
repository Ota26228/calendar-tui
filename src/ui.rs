use chrono::{Datelike, Duration};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph},
};
use crate::app::{App, InputField, Mode, Panel, utc_to_local_time};

const GREEN: Color = Color::Rgb(0, 255, 65);
const DIM: Color = Color::Rgb(80, 80, 80);
const BG: Color = Color::Rgb(13, 13, 13);
const SURFACE: Color = Color::Rgb(20, 20, 20);

pub fn draw(frame: &mut Frame, app: &App) {
    let area = frame.area();

    // 背景
    frame.render_widget(
        Block::default().style(Style::default().bg(BG)),
        area,
    );

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Fill(1), Constraint::Length(1)])
        .split(area);

    let main = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Ratio(3, 4), Constraint::Ratio(1, 4)])
        .split(chunks[0]);

    draw_calendar(frame, app, main[0]);
    draw_events(frame, app, main[1]);
    draw_statusbar(frame, app, chunks[1]);

    if !matches!(&app.mode, Mode::Normal) {
        draw_input_modal(frame, app, area);
    }
}

fn draw_calendar(frame: &mut Frame, app: &App, area: Rect) {
    let month_start = app.current_month_start();
    let title = format!(
        "[ {}年{}月 ]",
        month_start.year(),
        month_start.month()
    );

    let border_style = match app.focus_panel {
        Panel::Calendar => Style::default().fg(GREEN),
        Panel::EventList => Style::default().fg(DIM),
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(border_style)
        .title(Span::styled(title, Style::default().fg(GREEN)))
        .style(Style::default().bg(SURFACE));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let col_width = (inner.width / 7) as usize;
    let pad = col_width.saturating_sub(2);
    let left = pad / 2;
    let right = pad - left;

    let days = ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"];
    let header_spans: Vec<Span> = days.iter().map(|d| {
        Span::styled(
            format!("{}{}{}", " ".repeat(left), d, " ".repeat(right)),
            Style::default().fg(DIM),
        )
    }).collect();
    let header = Line::from(header_spans);

    // ヘッダー1行固定、残りを6週で均等分割
    let header_rect = Rect::new(inner.x, inner.y, inner.width, 1);
    frame.render_widget(
        Paragraph::new(header).style(Style::default().bg(SURFACE)),
        header_rect,
    );

    let remaining = inner.height.saturating_sub(1);
    let week_height = remaining / 6;
    let remainder = remaining % 6;

    let first_weekday = month_start.weekday().num_days_from_monday() as i64;
    let mut current = month_start - Duration::days(first_weekday);

    for week in 0..6u16 {
        let h = week_height + if week < remainder { 1 } else { 0 };
        let y: u16 = 1 + (0..week).map(|w| week_height + if w < remainder { 1 } else { 0 }).sum::<u16>();
        let row_rect = Rect::new(inner.x, inner.y + y, inner.width, h);
        let v_pad = (h.saturating_sub(1)) / 2;

        let mut spans = vec![];
        for _col in 0..7 {
            let is_current_month = current.month() == month_start.month();
            let is_selected = current == app.selected_date;
            let has_events = app.has_events_on(current);

            let marker = if has_events && !is_selected { "*" } else { " " };
            let day_str = format!(
                "{}{:2}{}{}",
                " ".repeat(left),
                current.day(),
                marker,
                " ".repeat(right.saturating_sub(1)),
            );

            let style = if is_selected {
                Style::default().fg(BG).bg(GREEN)
            } else if !is_current_month {
                Style::default().fg(DIM)
            } else if has_events {
                Style::default().fg(GREEN)
            } else {
                Style::default().fg(Color::White)
            };

            spans.push(Span::styled(day_str, style));
            current = current + Duration::days(1);
        }

        let mut week_lines: Vec<Line> = (0..v_pad).map(|_| Line::from("")).collect();
        week_lines.push(Line::from(spans));

        frame.render_widget(
            Paragraph::new(week_lines).style(Style::default().bg(SURFACE)),
            row_rect,
        );
    }
}

fn draw_events(frame: &mut Frame, app: &App, area: Rect) {
    let selected_events = app.selected_events();
    let date_str = app.selected_date.format("%Y-%m-%d").to_string();

    let border_style = match app.focus_panel {
        Panel::EventList => Style::default().fg(GREEN),
        Panel::Calendar => Style::default().fg(DIM),
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(border_style)
        .title(Span::styled(
            format!("[ {} ]", date_str),
            Style::default().fg(GREEN),
        ))
        .style(Style::default().bg(SURFACE));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    if selected_events.is_empty() {
        frame.render_widget(
            Paragraph::new("no events")
                .style(Style::default().fg(DIM).bg(SURFACE)),
            inner,
        );
        return;
    }

    let lines: Vec<Line> = selected_events
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let is_selected = matches!(app.focus_panel, Panel::EventList)
                && i == app.selected_event_idx;
            let time = format!(
                "{}-{}",
                utc_to_local_time(&e.start_at),
                utc_to_local_time(&e.end_at),
            );
            let style = if is_selected {
                Style::default().fg(BG).bg(GREEN)
            } else {
                Style::default().fg(Color::White)
            };
            Line::from(vec![
                Span::styled(format!(" ▶ {:5}  {}", time, e.title), style),
            ])
        })
        .collect();

    frame.render_widget(
        Paragraph::new(lines).style(Style::default().bg(SURFACE)),
        inner,
    );
}

fn draw_statusbar(frame: &mut Frame, app: &App, area: Rect) {
    let keys = match app.focus_panel {
        Panel::Calendar => "[hjkl] move  [H/L] month  [tab] events  [a] add  [q] quit",
        Panel::EventList => "[jk] select  [e] edit  [d] delete  [tab] calendar  [q] quit",
    };
    let line = Line::from(vec![
        Span::styled(format!(" {} ", keys), Style::default().fg(DIM)),
        Span::styled(format!("  {}", app.status), Style::default().fg(GREEN).add_modifier(Modifier::DIM)),
    ]);
    frame.render_widget(
        Paragraph::new(line).style(Style::default().bg(BG)),
        area,
    );
}

fn draw_input_modal(frame: &mut Frame, app: &App, area: Rect) {
    let modal_width = 46u16;
    let modal_height = 14u16;
    let x = (area.width.saturating_sub(modal_width)) / 2;
    let y = (area.height.saturating_sub(modal_height)) / 2;
    let modal_area = Rect::new(x, y, modal_width, modal_height);

    frame.render_widget(Clear, modal_area);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(GREEN))
        .title(Span::styled(
            if matches!(&app.mode, Mode::Edit(_, _)) { "$ edit-event" } else { "$ add-event" },
            Style::default().fg(GREEN),
        ))
        .style(Style::default().bg(SURFACE));

    let inner = block.inner(modal_area);
    frame.render_widget(block, modal_area);

    let active_field = match &app.mode {
        Mode::Input(field) => Some(field),
        Mode::Edit(_, field) => Some(field),
        _ => None,
    };

    let on_title = matches!(active_field, Some(InputField::Title));
    let on_start = matches!(active_field, Some(InputField::StartTime));
    let on_end   = matches!(active_field, Some(InputField::EndTime));
    let on_desc  = matches!(active_field, Some(InputField::Description));
    let on_note  = matches!(active_field, Some(InputField::NotifyMinutes));

    let cursor = |active: bool| -> Span<'static> {
        if active { Span::styled("_", Style::default().fg(GREEN).add_modifier(Modifier::SLOW_BLINK)) } else { Span::raw("") }
    };

    let field_style = |active: bool| -> Style {
        if active { Style::default().fg(Color::White).add_modifier(Modifier::BOLD) } else { Style::default().fg(DIM) }
    };

    let label_spans = |active: bool, label_text: &str| -> Vec<Span<'static>> {
        if active {
            vec![
                Span::styled(" ▶ ", Style::default().fg(GREEN)),
                Span::styled(format!("{:<8}: ", label_text), Style::default().fg(GREEN).add_modifier(Modifier::BOLD)),
            ]
        } else {
            vec![
                Span::raw("   "),
                Span::styled(format!("{:<8}: ", label_text), Style::default().fg(DIM)),
            ]
        }
    };

    let mut lines = vec![];
    
    // Title
    let mut title_spans = label_spans(on_title, "title");
    title_spans.push(Span::styled(app.input_title.clone(), field_style(on_title)));
    title_spans.push(cursor(on_title));
    lines.push(Line::from(title_spans));
    lines.push(Line::from(""));

    // Start Time
    let mut start_spans = label_spans(on_start, "start");
    start_spans.push(Span::styled(app.input_start.clone(), field_style(on_start)));
    start_spans.push(cursor(on_start));
    lines.push(Line::from(start_spans));

    // End Time
    let mut end_spans = label_spans(on_end, "end");
    end_spans.push(Span::styled(app.input_end.clone(), field_style(on_end)));
    end_spans.push(cursor(on_end));
    lines.push(Line::from(end_spans));
    lines.push(Line::from(""));

    // Memo (Description)
    let mut desc_spans = label_spans(on_desc, "memo");
    desc_spans.push(Span::styled(app.input_description.clone(), field_style(on_desc)));
    desc_spans.push(cursor(on_desc));
    lines.push(Line::from(desc_spans));
    lines.push(Line::from(""));

    // Notify minutes
    let mut note_spans = label_spans(on_note, "notify");
    let notify_val = if app.input_notify.is_empty() { String::from("0") } else { app.input_notify.clone() };
    note_spans.push(Span::styled(format!("{} mins before", notify_val), field_style(on_note)));
    note_spans.push(cursor(on_note));
    lines.push(Line::from(note_spans));
    lines.push(Line::from(""));

    // Help Hint
    lines.push(Line::from(vec![
        Span::styled("  [tab] next   [up/down] adjust time   [esc] cancel", Style::default().fg(DIM)),
    ]));

    frame.render_widget(
        Paragraph::new(lines).style(Style::default().bg(SURFACE)),
        inner,
    );
}
