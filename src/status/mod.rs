use ratatui::backend::TestBackend;
use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::style::{Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::{Block, Borders, List, ListItem, Paragraph, Sparkline};
use ratatui::{buffer::Buffer, Terminal};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentRequest {
    pub method: String,
    pub path: String,
    pub status: u16,
    pub latency_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusSnapshot {
    pub requests_per_sec_history: Vec<u64>,
    pub last_requests: Vec<RecentRequest>,
    pub tunnel_p99_latency_ms: u64,
    pub queue_saturation_percent: u8,
    pub degraded_mode: bool,
    pub degraded_reason: String,
    pub routing_mode: String,
    pub active_region: String,
    pub failover_target_region: Option<String>,
}

impl StatusSnapshot {
    pub fn sample() -> Self {
        Self {
            requests_per_sec_history: vec![5, 8, 13, 21, 34, 55, 89, 65, 42, 37],
            last_requests: vec![
                RecentRequest {
                    method: "GET".to_string(),
                    path: "/healthz".to_string(),
                    status: 200,
                    latency_ms: 3,
                },
                RecentRequest {
                    method: "POST".to_string(),
                    path: "/v1/tunnels".to_string(),
                    status: 201,
                    latency_ms: 14,
                },
                RecentRequest {
                    method: "GET".to_string(),
                    path: "/v1/tunnels".to_string(),
                    status: 200,
                    latency_ms: 9,
                },
                RecentRequest {
                    method: "DELETE".to_string(),
                    path: "/v1/tunnels/tnl_00000001".to_string(),
                    status: 204,
                    latency_ms: 11,
                },
                RecentRequest {
                    method: "GET".to_string(),
                    path: "/v1/tokens/validate".to_string(),
                    status: 200,
                    latency_ms: 4,
                },
            ],
            tunnel_p99_latency_ms: 23,
            queue_saturation_percent: 42,
            degraded_mode: false,
            degraded_reason: "none".to_string(),
            routing_mode: "primary".to_string(),
            active_region: "us-east-1".to_string(),
            failover_target_region: None,
        }
    }
}

pub fn render_plain(snapshot: &StatusSnapshot) -> String {
    let current_rps = snapshot
        .requests_per_sec_history
        .last()
        .copied()
        .unwrap_or(0);
    let mut output = String::new();
    output.push_str("mode=plain\n");
    output.push_str(&format!("requests_per_sec_current={current_rps}\n"));
    output.push_str(&format!(
        "tunnel_p99_latency_ms={}\n",
        snapshot.tunnel_p99_latency_ms
    ));
    output.push_str(&format!(
        "queue_saturation_percent={}\n",
        snapshot.queue_saturation_percent
    ));
    output.push_str(&format!("degraded_mode={}\n", snapshot.degraded_mode));
    output.push_str(&format!("degraded_reason={}\n", snapshot.degraded_reason));
    output.push_str(&format!("routing_mode={}\n", snapshot.routing_mode));
    output.push_str(&format!("active_region={}\n", snapshot.active_region));
    output.push_str(&format!(
        "failover_target_region={}\n",
        snapshot.failover_target_region.as_deref().unwrap_or("none")
    ));
    output.push_str("recent_requests=");

    for (idx, req) in snapshot.last_requests.iter().take(5).enumerate() {
        if idx > 0 {
            output.push(';');
        }
        output.push_str(&format!(
            "{} {} {} {}ms",
            req.method, req.path, req.status, req.latency_ms
        ));
    }
    output
}

pub fn render_live(snapshot: &StatusSnapshot) -> String {
    render_live_with_size(snapshot, 100, 24)
}

pub fn render_live_with_size(snapshot: &StatusSnapshot, width: u16, height: u16) -> String {
    let backend = TestBackend::new(width, height);
    let mut terminal = Terminal::new(backend).expect("terminal should initialize");

    terminal
        .draw(|frame| {
            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Length(7),
                    Constraint::Length(11),
                    Constraint::Length(5),
                    Constraint::Min(7),
                ])
                .split(frame.area());

            let max = snapshot
                .requests_per_sec_history
                .iter()
                .copied()
                .max()
                .unwrap_or(1);
            let sparkline = Sparkline::default()
                .block(
                    Block::default()
                        .title("requests/sec sparkline")
                        .borders(Borders::ALL),
                )
                .data(&snapshot.requests_per_sec_history)
                .max(max)
                .style(Style::default().add_modifier(Modifier::BOLD));
            frame.render_widget(sparkline, chunks[0]);

            let request_items = snapshot
                .last_requests
                .iter()
                .take(5)
                .map(|request| {
                    ListItem::new(Line::from(format!(
                        "{} {} -> {} ({}ms)",
                        request.method, request.path, request.status, request.latency_ms
                    )))
                })
                .collect::<Vec<_>>();
            let requests = List::new(request_items).block(
                Block::default()
                    .title("last 5 requests")
                    .borders(Borders::ALL),
            );
            frame.render_widget(requests, chunks[1]);

            let latency = Paragraph::new(format!(
                "tunnel p99 latency: {} ms",
                snapshot.tunnel_p99_latency_ms
            ))
            .block(
                Block::default()
                    .title("tunnel p99 latency")
                    .borders(Borders::ALL),
            );
            frame.render_widget(latency, chunks[2]);

            let degraded_mode = if snapshot.degraded_mode { "on" } else { "off" };
            let failover_target = snapshot.failover_target_region.as_deref().unwrap_or("none");
            let rollout_failover_state = Paragraph::new(vec![
                Line::from(format!(
                    "queue saturation: {}%",
                    snapshot.queue_saturation_percent
                )),
                Line::from(format!(
                    "degraded mode: {} ({})",
                    degraded_mode, snapshot.degraded_reason
                )),
                Line::from(format!("routing mode: {}", snapshot.routing_mode)),
                Line::from(format!("active region: {}", snapshot.active_region)),
                Line::from(format!("failover target: {}", failover_target)),
            ])
            .block(
                Block::default()
                    .title("rollout/failover state")
                    .borders(Borders::ALL),
            );
            frame.render_widget(rollout_failover_state, chunks[3]);
        })
        .expect("drawing status dashboard should succeed");

    buffer_to_string(terminal.backend().buffer())
}

fn buffer_to_string(buffer: &Buffer) -> String {
    let area = buffer.area;
    let mut lines = Vec::new();
    for y in 0..area.height {
        let mut line = String::new();
        for x in 0..area.width {
            line.push_str(buffer[(x, y)].symbol());
        }
        lines.push(line.trim_end().to_string());
    }
    lines.join("\n")
}
