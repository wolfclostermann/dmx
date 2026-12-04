use crate::app::{App, Focus, ParamField, SetupField};
use crate::effects::EffectKind;
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, List, ListItem, Paragraph};
use ratatui::Frame;

pub fn draw(frame: &mut Frame, app: &App) {
    let area = frame.area();
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(10), Constraint::Length(3)])
        .split(area);

    draw_title(frame, app, rows[0]);

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(32), Constraint::Percentage(68)])
        .split(rows[1]);

    draw_effect_list(frame, app, cols[0]);

    let right = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(12), Constraint::Length(7)])
        .split(cols[1]);

    draw_params(frame, app, right[0]);
    draw_preview(frame, app, right[1]);

    draw_footer(frame, app, rows[2]);

    if let Some(setup) = &app.setup {
        draw_setup_popup(frame, setup, area);
    }
}

fn draw_title(frame: &mut Frame, app: &App, area: Rect) {
    let status = if app.dmx.as_ref().map(|d| d.is_connected()).unwrap_or(false) {
        Span::styled(format!(" connected: {} ", app.config.port), Style::default().fg(Color::Green))
    } else {
        let err = app.connect_error.clone().or_else(|| app.dmx.as_ref().and_then(|d| d.last_error()));
        Span::styled(
            format!(" NOT CONNECTED ({}){} ", app.config.port, err.map(|e| format!(": {e}")).unwrap_or_default()),
            Style::default().fg(Color::Red),
        )
    };
    let blackout = if app.params.blackout {
        Span::styled(" BLACKOUT ", Style::default().fg(Color::Black).bg(Color::Yellow))
    } else {
        Span::raw("")
    };
    let line = Line::from(vec![
        Span::styled(" DMX PAR Control ", Style::default().add_modifier(Modifier::BOLD)),
        status,
        blackout,
    ]);
    frame.render_widget(Paragraph::new(line).block(Block::default().borders(Borders::ALL)), area);
}

fn draw_effect_list(frame: &mut Frame, app: &App, area: Rect) {
    let items: Vec<ListItem> = EffectKind::ALL
        .iter()
        .enumerate()
        .map(|(i, k)| {
            let style = if i == app.effect_index {
                Style::default().fg(Color::Black).bg(Color::Cyan)
            } else {
                Style::default()
            };
            let check = if app.enabled[i] { "[x]" } else { "[ ]" };
            let secs = app.settings[i].duration_secs;
            ListItem::new(format!("{check} {:<27}{secs:>4}s", k.label())).style(style)
        })
        .collect();
    let border_style = if app.focus == Focus::EffectList {
        Style::default().fg(Color::Cyan)
    } else {
        Style::default()
    };
    let title = if app.auto_cycle {
        format!("Effects - cycling, next in {}s", app.seconds_until_next_cycle())
    } else {
        "Effects - cycle off".to_string()
    };
    let list = List::new(items).block(
        Block::default().borders(Borders::ALL).title(title).border_style(border_style),
    );
    frame.render_widget(list, area);
}

fn bar(value: f32, width: usize) -> String {
    let filled = ((value.clamp(0.0, 1.0)) * width as f32).round() as usize;
    format!("[{}{}]", "=".repeat(filled), " ".repeat(width.saturating_sub(filled)))
}

fn draw_params(frame: &mut Frame, app: &App, area: Rect) {
    let p = &app.params;
    let s = app.current_settings();
    let values: [String; 10] = [
        format!("{:>5.0}deg", p.hue_range.min_deg),
        format!("{:>5.0}deg", p.hue_range.max_deg),
        format!("{} {:.2}", bar(p.position, 20), p.position),
        format!("{} {:.2}", bar(p.saturation, 20), p.saturation),
        format!("{} {:.2}", bar(p.brightness, 20), p.brightness),
        format!("{} {}", bar(p.master as f32 / 255.0, 20), p.master),
        format!("{} {}", bar(p.uv as f32 / 255.0, 20), p.uv),
        format!("{} {:.2}", bar(s.speed / 5.0, 20), s.speed),
        format!("{} {:.2}", bar(s.spread, 20), s.spread),
        format!("{:>5}s", s.duration_secs),
    ];
    let effect_name = app.params.kind.short_name();

    let items: Vec<ListItem> = ParamField::ALL
        .iter()
        .zip(values.iter())
        .enumerate()
        .map(|(i, (field, value))| {
            let style = if app.focus == Focus::Params && i == app.param_field_index {
                Style::default().fg(Color::Black).bg(Color::Cyan)
            } else {
                Style::default()
            };
            let label = if field.is_per_effect() {
                format!("{effect_name} {}", field.label())
            } else {
                field.label().to_string()
            };
            ListItem::new(format!("{label:<18} {value}")).style(style)
        })
        .collect();

    let border_style = if app.focus == Focus::Params { Style::default().fg(Color::Cyan) } else { Style::default() };
    let list = List::new(items).block(
        Block::default().borders(Borders::ALL).title("Parameters (Left/Right to adjust, Shift = big step)").border_style(border_style),
    );
    frame.render_widget(list, area);
}

fn draw_preview(frame: &mut Frame, app: &App, area: Rect) {
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(area);

    for (i, fixture) in app.config.fixtures().iter().enumerate() {
        let out = app.preview[i];
        let swatch_color = Color::Rgb(out.r, out.g, out.b);
        let text = format!(
            "addr {}  {}\nR {:>3} G {:>3} B {:>3}\nUV {:>3}  Dim {:>3}  Strobe {:>3}",
            fixture.address,
            fixture.mode.label(),
            out.r,
            out.g,
            out.b,
            out.uv,
            out.master,
            out.strobe
        );
        let block = Block::default().borders(Borders::ALL).title(fixture.name).style(Style::default().bg(swatch_color));
        let fg = if (out.r as u16 + out.g as u16 + out.b as u16) > 380 { Color::Black } else { Color::White };
        let para = Paragraph::new(text).style(Style::default().fg(fg).bg(swatch_color)).block(block);
        frame.render_widget(para, cols[i]);
    }
}

fn draw_footer(frame: &mut Frame, app: &App, area: Rect) {
    let msg = app.status_message.clone().unwrap_or_else(|| {
        "Tab: panel  Up/Down: select  Enter: enable/disable effect  a: auto-cycle  Left/Right: adjust  Space: blackout  c: setup  s: save  q: quit".to_string()
    });
    frame.render_widget(Paragraph::new(msg).block(Block::default().borders(Borders::ALL)).alignment(Alignment::Left), area);
}

fn centered_rect(width: u16, height: u16, area: Rect) -> Rect {
    let x = area.x + area.width.saturating_sub(width) / 2;
    let y = area.y + area.height.saturating_sub(height) / 2;
    Rect { x, y, width: width.min(area.width), height: height.min(area.height) }
}

fn draw_setup_popup(frame: &mut Frame, setup: &crate::app::SetupState, area: Rect) {
    let popup = centered_rect(60, 10, area);
    frame.render_widget(Clear, popup);

    let field_style = |f: SetupField| {
        if f == setup.field {
            Style::default().fg(Color::Black).bg(Color::Cyan)
        } else {
            Style::default()
        }
    };

    let port = setup.available_ports.get(setup.port_index).cloned().unwrap_or_else(|| "(none found)".to_string());

    let lines = vec![
        Line::from(Span::styled(format!("Serial port:     {port}"), field_style(SetupField::Port))),
        Line::from(Span::styled(format!("Fixture A (Par A) start address: {}", setup.address_a), field_style(SetupField::AddressA))),
        Line::from(Span::styled(format!("Fixture B (Par B) start address: {}", setup.address_b), field_style(SetupField::AddressB))),
        Line::from(Span::styled(format!("Channel mode:    {}", setup.mode.label()), field_style(SetupField::Mode))),
        Line::from(""),
        Line::from("Tab/Up/Down: change field   Left/Right: change value"),
        Line::from("Enter: apply & reconnect    Esc: cancel"),
    ];

    let para = Paragraph::new(lines).block(Block::default().borders(Borders::ALL).title("Setup"));
    frame.render_widget(para, popup);
}
