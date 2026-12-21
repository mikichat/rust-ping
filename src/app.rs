// 메인 창 상태(App)와 메뉴, 표, 핑 옵션 창 등 egui 화면을 그리는 모듈
use crate::*;
use egui_extras::{Column, TableBuilder};
use std::collections::HashMap;

// 전체 호스트에 쌓아 두는 핑 기록 상한 (오래된 기록부터 버린다)
pub(crate) const MAX_ACCUMULATED_PINGS: usize = 50_000;

pub(crate) struct Host {
    pub(crate) id: u64,
    pub(crate) target: Target,
    pub(crate) ip: Option<Ipv4Addr>,
    pub(crate) stats: Stats,
    pub(crate) log: VecDeque<Record>,
    pub(crate) last_ok: Option<bool>,
}

#[derive(PartialEq, Clone, Copy)]
pub(crate) enum Filter {
    All,
    FailedOnly,
    SucceededOnly,
}

impl Filter {
    pub(crate) fn allows(self, last_ok: Option<bool>) -> bool {
        match self {
            Filter::All => true,
            Filter::FailedOnly => last_ok == Some(false),
            Filter::SucceededOnly => last_ok == Some(true),
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Filter::All => tr("Show All Hosts"),
            Filter::FailedOnly => tr("Show Only Failed Hosts"),
            Filter::SucceededOnly => tr("Show Only Succeeded Hosts"),
        }
    }
}

// 호스트 표 정렬 상태: 기준 열(HOST_HEADERS 순서, 0부터 시작)과 내림차순 여부. 앱 메모리에만 둔다
#[derive(PartialEq, Clone, Copy, Debug)]
pub(crate) struct HostSort {
    pub(crate) column: usize,
    pub(crate) descending: bool,
}

// 정렬 기준 값. 열마다 한 종류만 담으므로 같은 변형끼리만 비교된다
#[derive(PartialEq, PartialOrd)]
pub(crate) enum SortValue {
    Text(String),
    Number(f64),
    Ip(Ipv4Addr),
    Time(DateTime<Local>),
}

// 도구줄 버튼 앞에 그리는 아이콘 종류
#[derive(Clone, Copy)]
pub(crate) enum ToolIcon {
    Options,
    Start,
    Stop,
}

// 아이콘을 글꼴이 아니라 도형으로 그린다 (글꼴에 없는 기호로 깨지는 일이 없도록)
fn paint_tool_icon(painter: &egui::Painter, rect: egui::Rect, icon: ToolIcon, text_color: egui::Color32, bg: egui::Color32, enabled: bool) {
    let dim = |c: egui::Color32| if enabled { c } else { c.gamma_multiply(0.35) };
    let c = rect.center();
    let r = rect.width() * 0.5;
    match icon {
        ToolIcon::Options => {
            // 톱니바퀴: 이 8개 + 바깥 원 + 가운데 구멍
            let color = dim(text_color);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                let dir = egui::vec2(a.cos(), a.sin());
                painter.line_segment([c + dir * r * 0.55, c + dir * r * 0.98], egui::Stroke::new(r * 0.32, color));
            }
            painter.circle_filled(c, r * 0.62, color);
            painter.circle_filled(c, r * 0.26, bg);
        }
        ToolIcon::Start => {
            let color = dim(egui::Color32::from_rgb(0x2E, 0xA0, 0x43));
            let points = vec![
                egui::pos2(c.x - r * 0.55, c.y - r * 0.8),
                egui::pos2(c.x + r * 0.8, c.y),
                egui::pos2(c.x - r * 0.55, c.y + r * 0.8),
            ];
            painter.add(egui::Shape::convex_polygon(points, color, egui::Stroke::NONE));
        }
        ToolIcon::Stop => {
            let color = dim(egui::Color32::from_rgb(0xE5, 0x39, 0x35));
            painter.rect_filled(egui::Rect::from_center_size(c, egui::vec2(r * 1.4, r * 1.4)), r * 0.2, color);
        }
    }
}

// 아이콘 + 글자 도구줄 버튼. enabled가 false면 눌러도 반응하지 않고 흐리게 보인다
pub(crate) fn tool_button(ui: &mut egui::Ui, icon: ToolIcon, label: &str, enabled: bool) -> egui::Response {
    let icon_size = 14.0;
    let gap = 6.0;
    let pad = ui.spacing().button_padding;
    let galley = egui::WidgetText::from(label).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Button);
    let size = egui::vec2(
        pad.x * 2.0 + icon_size + gap + galley.size().x,
        galley.size().y.max(icon_size) + pad.y * 2.0,
    );
    let sense = if enabled { egui::Sense::click() } else { egui::Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    if ui.is_rect_visible(rect) {
        let visuals = if enabled { *ui.style().interact(&response) } else { ui.style().visuals.widgets.inactive };
        ui.painter().rect(rect.expand(visuals.expansion), visuals.corner_radius, visuals.weak_bg_fill, visuals.bg_stroke, egui::StrokeKind::Inside);
        let icon_rect = egui::Rect::from_min_size(
            egui::pos2(rect.left() + pad.x, rect.center().y - icon_size / 2.0),
            egui::vec2(icon_size, icon_size),
        );
        let text_color = if enabled { visuals.text_color() } else { ui.style().visuals.weak_text_color() };
        paint_tool_icon(ui.painter(), icon_rect, icon, visuals.text_color(), visuals.weak_bg_fill, enabled);
        ui.painter().galley(
            egui::pos2(icon_rect.right() + gap, rect.center().y - galley.size().y / 2.0),
            galley,
            text_color,
        );
    }
    response
}

// 켜짐/꺼짐 슬라이드 스위치 (egui 예제의 toggle_switch와 같은 방식). 누르면 값이 바뀌고 손잡이가 미끄러진다
pub(crate) fn toggle_switch(ui: &mut egui::Ui, on: &mut bool) -> egui::Response {
    let size = ui.spacing().interact_size.y * egui::vec2(2.0, 1.0);
    let (rect, mut response) = ui.allocate_exact_size(size, egui::Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    if ui.is_rect_visible(rect) {
        let how_on = ui.ctx().animate_bool_responsive(response.id, *on);
        let visuals = ui.style().interact_selectable(&response, *on);
        let rect = rect.expand(visuals.expansion);
        let radius = 0.5 * rect.height();
        ui.painter().rect(rect, radius, visuals.bg_fill, visuals.bg_stroke, egui::StrokeKind::Inside);
        let x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), how_on);
        ui.painter().circle(egui::pos2(x, rect.center().y), 0.75 * radius, visuals.bg_fill, visuals.fg_stroke);
    }
    response
}

#[derive(PartialEq, Clone, Copy)]
pub(crate) enum DialogAction {
    Start,
    Cancel,
    SaveFavorite,
    DeleteFavorite,
}

pub(crate) struct Screenshot {
    pub(crate) path: PathBuf,
    pub(crate) frames: u32,
    pub(crate) requested: bool,
    pub(crate) done: Arc<AtomicBool>,
}

// 사용 안내 창의 내용이다. 각 항목은 섹션 제목과 설명 줄들로 이루어진다. 모든 문자열은 tr()을 거치고 i18n 표에 번역이 있어야 한다
pub(crate) const USER_GUIDE: &[(&str, &[&str])] = &[
    (
        "📡 Add hosts",
        &[
            "Go to Options > Ping Options and type one address per line.",
            "host:port (for example server.com:443) checks a TCP connection instead of a ping.",
            "A range such as 192.168.0.0/24 adds every address in it.",
            "Turn on 'Use IP-Host Description format' to add a description after an address, like 192.168.0.1 Router.",
        ],
    ),
    (
        "▶ Start and stop",
        &[
            "Use Start Pinging and Stop Pinging on the toolbar to begin or end.",
            "Turn on 'Ping again every...' in Ping Options to repeat pings every N seconds.",
            "Ping Timeout and Ping Size set how long to wait for a reply and the size of each ping.",
        ],
    ),
    (
        "📊 Read the table",
        &[
            "A blue dot means the last ping succeeded. A red dot means it failed.",
            "Click a column title to sort. Click it again to reverse the order. View > Original Order restores it.",
            "Click a host name to see its ping log at the bottom.",
            "Use the filter in the toolbar to show only failed or only succeeded hosts.",
        ],
    ),
    (
        "💾 Save results",
        &[
            "File > Save Pings to CSV saves a summary of all hosts.",
            "File > Save Selected Host Log to CSV saves the log of the host you selected.",
            "Saved files are placed in the same folder as the program.",
        ],
    ),
    (
        "⭐ Favorites",
        &[
            "In Ping Options, type a name next to Favorites and press Add to Favorites to save the current list.",
            "Pick a saved name from the list to load it, or press Delete to remove it.",
            "The Favorites menu loads a saved list and starts pinging right away.",
        ],
    ),
    (
        "⚙ Settings and language",
        &[
            "Ping Options and Dark Mode are remembered for next time.",
            "Turn on 'Start pinging immediately without displaying this dialog-box' to skip this window next time.",
            "The language follows the Windows display language (Korean or English).",
        ],
    ),
    (
        "⬆ Updates",
        &[
            "Help > Check for Updates... looks for a newer version.",
            "Update and Restart downloads it, checks its SHA-256 value, and installs it silently.",
        ],
    ),
];

pub(crate) struct App {
    pub(crate) hosts: Vec<Host>,
    // 호스트 id → hosts 안의 위치 (목록이 바뀔 때마다 다시 만든다)
    pub(crate) index: HashMap<u64, usize>,
    // 전체 기록 순서: 들어온 순서대로 호스트 id를 담는다 (기록 한 건당 한 칸)
    pub(crate) order: VecDeque<u64>,
    pub(crate) next_id: u64,
    // 호스트 파일을 읽지 못했는지 (참이면 덮어쓰지 않는다)
    pub(crate) hosts_unreadable: bool,
    // Ping Options 창 (원본 대화상자와 같은 이름의 항목)
    pub(crate) show_options: bool,
    pub(crate) list_text: String,
    pub(crate) applied_text: String,
    // 즐겨찾기 (이름 붙인 주소 목록). 파일을 읽지 못하면 덮어쓰지 않는다
    pub(crate) favorites: Vec<Favorite>,
    pub(crate) favorites_unreadable: bool,
    pub(crate) favorite_name: String,
    pub(crate) use_desc: bool,
    pub(crate) skip_first: bool,
    pub(crate) skip_last: bool,
    pub(crate) start_immediately: bool,
    pub(crate) remember_list: bool,
    pub(crate) ping_every: bool,
    pub(crate) interval_secs: u32,
    pub(crate) timeout_ms: u32,
    pub(crate) timeout_text: String,
    pub(crate) ping_size: u32,
    pub(crate) resolve_every: bool,
    pub(crate) use_ip_options: bool,
    pub(crate) ttl: u32,
    pub(crate) dont_fragment: bool,
    pub(crate) window_title: String,
    pub(crate) shown_title: String,
    // 실행 상태
    pub(crate) high_res: bool,
    pub(crate) running: bool,
    pub(crate) last_round: Option<Instant>,
    // 라운드 스레드가 도는 동안 참 (끝나면 스레드가 내린다)
    pub(crate) round_busy: Arc<AtomicBool>,
    pub(crate) tx: mpsc::Sender<PingResult>,
    pub(crate) rx: mpsc::Receiver<PingResult>,
    pub(crate) selected: Option<u64>,
    pub(crate) filter: Filter,
    // 호스트 표 정렬 (None이면 원래 순서). 설정 파일에는 저장하지 않는다
    pub(crate) sort: Option<HostSort>,
    pub(crate) message: String,
    pub(crate) dark_mode: bool,
    pub(crate) applied_dark: Option<bool>,
    // 자동 업데이트
    pub(crate) update_tx: mpsc::Sender<UpdateEvent>,
    pub(crate) update_rx: mpsc::Receiver<UpdateEvent>,
    pub(crate) update_busy: bool,
    pub(crate) update_info: Option<UpdateInfo>,
    pub(crate) show_update: bool,
    // 사용 안내 창 (Help 메뉴에서 연다)
    pub(crate) show_guide: bool,
    pub(crate) update_message: String,
    pub(crate) shot: Option<Screenshot>,
}

// 호스트 이름 앞 상태 아이콘 색: 응답 성공은 파랑, 실패는 빨강, 결과 없음은 표시하지 않음
pub(crate) fn host_status_color(last_ok: Option<bool>) -> Option<egui::Color32> {
    match last_ok {
        Some(true) => Some(egui::Color32::from_rgb(0x1E, 0x88, 0xE5)),
        Some(false) => Some(egui::Color32::from_rgb(0xE5, 0x39, 0x35)),
        None => None,
    }
}

pub(crate) fn fmt_ms(ms: f32, high_res: bool) -> String {
    if high_res {
        format!("{ms:.3}")
    } else {
        format!("{ms:.0}")
    }
}

pub(crate) fn opt_ms(ms: Option<f32>, high_res: bool) -> String {
    ms.map(|v| fmt_ms(v, high_res)).unwrap_or_default()
}

pub(crate) fn fmt_time(t: Option<DateTime<Local>>) -> String {
    t.map(|v| v.format("%Y-%m-%d %H:%M:%S").to_string()).unwrap_or_default()
}

pub(crate) fn csv_field(text: &str) -> String {
    format!("\"{}\"", text.replace('"', "\"\""))
}

// 호스트 한 줄의 CSV 칸들 (HOST_HEADERS와 같은 순서, 18칸)
pub(crate) fn host_csv_row(h: &Host, high_res: bool) -> Vec<String> {
    let s = &h.stats;
    vec![
        csv_field(&h.target.name),
        csv_field(&h.ip.map(|i| i.to_string()).unwrap_or_default()),
        csv_field(&s.last_reply.map(|i| i.to_string()).unwrap_or_default()),
        s.succeed.to_string(),
        s.failed.to_string(),
        s.shown_streak.to_string(),
        s.max_streak.to_string(),
        csv_field(&s.percent_failed()),
        s.sent.to_string(),
        csv_field(&s.last_status),
        csv_field(&opt_ms(s.last_ms, high_res)),
        csv_field(&s.last_ttl.map(|t| t.to_string()).unwrap_or_default()),
        csv_field(&s.average_ms().map(|v| fmt_ms(v, high_res)).unwrap_or_default()),
        csv_field(&opt_ms(s.min_ms, high_res)),
        csv_field(&opt_ms(s.max_ms, high_res)),
        csv_field(&h.target.description),
        csv_field(&fmt_time(s.last_succeed_on)),
        csv_field(&fmt_time(s.last_failed_on)),
    ]
}

// 제한 시간 입력칸 값: 1~60000 사이의 정수만 받는다
pub(crate) fn parse_timeout(text: &str) -> Option<u32> {
    text.trim().parse::<u32>().ok().filter(|v| (1..=60_000).contains(v))
}

// 호스트 파일을 읽는다. 파일이 없으면 None, 읽기나 UTF-8 해석에 실패하면 Err.
// 앞머리의 UTF-8 BOM(U+FEFF)은 떼어 낸다.
pub(crate) fn read_hosts_file() -> Result<Option<String>, String> {
    let bytes = match std::fs::read(app_path(HOSTS_FILE)) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    decode_hosts(bytes).map(Some)
}

// 바이트를 UTF-8 텍스트로 바꾸고 앞머리 BOM을 뗀다
pub(crate) fn decode_hosts(bytes: Vec<u8>) -> Result<String, String> {
    let text = String::from_utf8(bytes).map_err(|e| e.to_string())?;
    Ok(text.trim_start_matches('\u{feff}').to_string())
}

// 헤더를 눌렀을 때의 새 정렬: 다른 열이면 오름차순, 같은 열이면 방향만 뒤집는다
pub(crate) fn next_sort(current: Option<HostSort>, column: usize) -> HostSort {
    match current {
        Some(s) if s.column == column => HostSort { column, descending: !s.descending },
        _ => HostSort { column, descending: false },
    }
}

// 정렬 중인 열의 제목 뒤에 방향을 붙인다 (오름차순 ▲, 내림차순 ▼)
pub(crate) fn sorted_header_text(title: &str, sort: Option<HostSort>, column: usize) -> String {
    match sort {
        Some(s) if s.column == column => format!("{title} {}", if s.descending { "▼" } else { "▲" }),
        _ => title.to_string(),
    }
}

// 호스트 한 개의 열 정렬 값. 값이 없으면 None (빈 값은 항상 맨 뒤로 간다)
pub(crate) fn host_sort_value(h: &Host, column: usize) -> Option<SortValue> {
    let s = &h.stats;
    // 문자열은 대소문자를 무시하고, 빈 문자열은 값이 없는 것으로 본다
    let text = |t: &str| (!t.is_empty()).then(|| SortValue::Text(t.to_lowercase()));
    let ms = |v: Option<f32>| v.map(|v| SortValue::Number(v as f64));
    match column {
        // HOST_HEADERS 순서
        // 호스트 이름이 IPv4 주소면 주소 순서로 비교한다 (8.8.8.8 < 10.0.0.1). 이름은 주소보다 앞에 온다
        0 => match h.target.name.parse::<Ipv4Addr>() {
            Ok(ip) => Some(SortValue::Ip(ip)),
            Err(_) => text(&h.target.name),
        },
        1 => h.ip.map(SortValue::Ip),
        2 => s.last_reply.map(SortValue::Ip),
        3 => Some(SortValue::Number(s.succeed as f64)),
        4 => Some(SortValue::Number(s.failed as f64)),
        5 => Some(SortValue::Number(s.shown_streak as f64)),
        6 => Some(SortValue::Number(s.max_streak as f64)),
        // 보낸 핑이 없으면 실패율 칸이 비어 있으므로 값도 없다
        7 => (s.sent > 0).then(|| SortValue::Number(s.failed as f64 * 100.0 / s.sent as f64)),
        8 => Some(SortValue::Number(s.sent as f64)),
        9 => text(&s.last_status),
        10 => ms(s.last_ms),
        11 => s.last_ttl.map(|t| SortValue::Number(t as f64)),
        12 => ms(s.average_ms()),
        13 => ms(s.min_ms),
        14 => ms(s.max_ms),
        15 => text(&h.target.description),
        16 => s.last_succeed_on.map(SortValue::Time),
        17 => s.last_failed_on.map(SortValue::Time),
        _ => None,
    }
}

// 두 정렬 값을 비교한다. 빈 값(None)은 방향과 상관없이 항상 뒤, 같은 값이면 Equal
pub(crate) fn compare_sort_values(
    a: Option<&SortValue>,
    b: Option<&SortValue>,
    descending: bool,
) -> std::cmp::Ordering {
    match (a, b) {
        (None, None) => std::cmp::Ordering::Equal,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (Some(_), None) => std::cmp::Ordering::Less,
        (Some(x), Some(y)) => {
            let ord = x.partial_cmp(y).unwrap_or(std::cmp::Ordering::Equal);
            if descending { ord.reverse() } else { ord }
        }
    }
}

// 표시할 호스트의 위치 목록(indices)을 정렬 기준대로 다시 세운다. hosts 자체는 바꾸지 않는다.
// 안정 정렬이라 값이 같은 호스트는 원래 순서를 유지한다.
pub(crate) fn sort_host_indices(hosts: &[Host], indices: &mut [usize], sort: Option<HostSort>) {
    let Some(sort) = sort else {
        return;
    };
    // 정렬 값은 비교마다 새로 만들지 않고 한 번만 만든다 (문자열은 소문자 변환 비용이 있다)
    let mut keyed: Vec<(Option<SortValue>, usize)> = indices
        .iter()
        .map(|&i| (host_sort_value(&hosts[i], sort.column), i))
        .collect();
    keyed.sort_by(|a, b| compare_sort_values(a.0.as_ref(), b.0.as_ref(), sort.descending));
    for (slot, (_, i)) in indices.iter_mut().zip(keyed) {
        *slot = i;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn host(id: u64, name: &str) -> Host {
        Host {
            id,
            target: Target { name: name.to_string(), port: None, description: "DNS".to_string() },
            ip: None,
            stats: Stats::default(),
            log: VecDeque::new(),
            last_ok: None,
        }
    }

    #[test]
    fn csv_row_has_one_cell_per_header() {
        let mut h = host(1, "8.8.8.8");
        let at = Local::now();
        h.stats.add(&Record { at, ok: true, ms: Some(12.0), ttl: Some(64), reply: None, status: "OK".into() });
        let cells = host_csv_row(&h, true);
        assert_eq!(cells.len(), HOST_HEADERS.len());
        // 마지막 두 칸: 마지막 성공/실패 시각 (실패가 없으면 빈 칸)
        assert_eq!(cells[16], csv_field(&fmt_time(Some(at))));
        assert_eq!(cells[17], "\"\"");
    }

    #[test]
    fn host_name_sorts_ipv4_numerically_and_names_first() {
        let hosts = [host(1, "10.0.0.1"), host(2, "8.8.8.8"), host(3, "Example.com")];
        let mut order: Vec<usize> = (0..hosts.len()).collect();
        order.sort_by(|&a, &b| {
            host_sort_value(&hosts[a], 0).partial_cmp(&host_sort_value(&hosts[b], 0)).unwrap()
        });
        let names: Vec<&str> = order.iter().map(|&i| hosts[i].target.name.as_str()).collect();
        assert_eq!(names, ["Example.com", "8.8.8.8", "10.0.0.1"]);
    }

    #[test]
    fn timeout_field_accepts_only_1_to_60000() {
        assert_eq!(parse_timeout(" 1500 "), Some(1500));
        assert_eq!(parse_timeout("1"), Some(1));
        assert_eq!(parse_timeout("60000"), Some(60_000));
        assert_eq!(parse_timeout("0"), None);
        assert_eq!(parse_timeout("60001"), None);
        assert_eq!(parse_timeout("-5"), None);
        assert_eq!(parse_timeout("abc"), None);
        assert_eq!(parse_timeout(""), None);
    }

    #[test]
    fn hosts_text_drops_bom_and_rejects_invalid_utf8() {
        assert_eq!(decode_hosts(b"\xEF\xBB\xBF8.8.8.8\n".to_vec()).unwrap(), "8.8.8.8\n");
        assert_eq!(decode_hosts(b"1.1.1.1\n".to_vec()).unwrap(), "1.1.1.1\n");
        assert!(decode_hosts(vec![0xFF, 0xFE, b'a']).is_err());
    }

    #[test]
    fn total_log_is_capped_and_stats_keep_counting() {
        let mut app = App::new(Some(PathBuf::from("unused.png")));
        app.applied_text = "1.1.1.1\n2.2.2.2\n".to_string();
        app.rebuild_hosts();
        let (a, b) = (app.hosts[0].id, app.hosts[1].id);
        let at = Local::now();
        let total = MAX_ACCUMULATED_PINGS + 10;
        for i in 0..total {
            let host_id = if i % 2 == 0 { a } else { b };
            let record = Record { at, ok: true, ms: Some(1.0), ttl: Some(64), reply: None, status: String::new() };
            app.tx.send(PingResult { host_id, ip: None, record }).unwrap();
        }
        app.drain_results();
        let kept: usize = app.hosts.iter().map(|h| h.log.len()).sum();
        assert_eq!(kept, MAX_ACCUMULATED_PINGS);
        assert_eq!(app.order.len(), MAX_ACCUMULATED_PINGS);
        // 통계는 버린 기록까지 모두 센다
        let sent: u32 = app.hosts.iter().map(|h| h.stats.sent).sum();
        assert_eq!(sent as usize, total);
    }

    // 정렬 테스트용 호스트: 이름과 성공 횟수만 채운다
    fn sortable(id: u64, name: &str, succeed: u32) -> Host {
        let mut h = host(id, name);
        h.stats.succeed = succeed;
        h
    }

    // 정렬한 결과를 호스트 id 목록으로 돌려준다
    fn sorted_ids(hosts: &[Host], column: usize, descending: bool) -> Vec<u64> {
        let mut indices: Vec<usize> = (0..hosts.len()).collect();
        sort_host_indices(hosts, &mut indices, Some(HostSort { column, descending }));
        indices.into_iter().map(|i| hosts[i].id).collect()
    }

    #[test]
    fn no_sort_keeps_original_order() {
        let hosts = vec![sortable(1, "b", 9), sortable(2, "a", 1)];
        let mut indices = vec![0, 1];
        sort_host_indices(&hosts, &mut indices, None);
        assert_eq!(indices, vec![0, 1]);
    }

    #[test]
    fn numbers_compare_by_value_not_as_text() {
        // 문자열로 비교하면 "10"이 "2"보다 앞에 온다
        let hosts = vec![sortable(1, "a", 10), sortable(2, "b", 2), sortable(3, "c", 33)];
        // 열 3: Succeed Count
        assert_eq!(sorted_ids(&hosts, 3, false), vec![2, 1, 3]);
        assert_eq!(sorted_ids(&hosts, 3, true), vec![3, 1, 2]);
    }

    #[test]
    fn host_names_compare_case_insensitively() {
        let hosts = vec![sortable(1, "beta", 0), sortable(2, "Alpha", 0), sortable(3, "gamma", 0)];
        // 열 0: Host Name
        assert_eq!(sorted_ids(&hosts, 0, false), vec![2, 1, 3]);
        assert_eq!(sorted_ids(&hosts, 0, true), vec![3, 1, 2]);
    }

    #[test]
    fn empty_ping_time_stays_last_in_both_directions() {
        let mut a = sortable(1, "a", 0);
        let mut b = sortable(2, "b", 0);
        let c = sortable(3, "c", 0);
        a.stats.last_ms = Some(5.0);
        b.stats.last_ms = Some(3.0);
        // c: 핑 시간 없음. 열 10: Last Ping Time
        let hosts = vec![a, b, c];
        assert_eq!(sorted_ids(&hosts, 10, false), vec![2, 1, 3]);
        assert_eq!(sorted_ids(&hosts, 10, true), vec![1, 2, 3]);
    }

    #[test]
    fn dates_compare_chronologically_with_empty_last() {
        let now = Local::now();
        let mut a = sortable(1, "a", 0);
        let mut b = sortable(2, "b", 0);
        let c = sortable(3, "c", 0);
        a.stats.last_succeed_on = Some(now);
        b.stats.last_succeed_on = Some(now - chrono::TimeDelta::seconds(60));
        // c: 성공 기록 없음. 열 16: Last Succeed On
        let hosts = vec![a, b, c];
        assert_eq!(sorted_ids(&hosts, 16, false), vec![2, 1, 3]);
        assert_eq!(sorted_ids(&hosts, 16, true), vec![1, 2, 3]);
    }

    #[test]
    fn ip_addresses_compare_numerically_with_empty_last() {
        let mut a = sortable(1, "a", 0);
        let mut b = sortable(2, "b", 0);
        let mut c = sortable(3, "c", 0);
        let d = sortable(4, "d", 0);
        a.stats.last_reply = Some(Ipv4Addr::new(10, 0, 0, 2));
        b.stats.last_reply = Some(Ipv4Addr::new(9, 255, 0, 1));
        c.stats.last_reply = Some(Ipv4Addr::new(10, 0, 0, 10));
        // d: 응답 IP 없음. 열 2: Reply IP Address
        let hosts = vec![a, b, c, d];
        // 문자열로 비교하면 "10.0.0.10" < "10.0.0.2" < "9.255.0.1"이 된다
        assert_eq!(sorted_ids(&hosts, 2, false), vec![2, 1, 3, 4]);
        assert_eq!(sorted_ids(&hosts, 2, true), vec![3, 1, 2, 4]);
    }

    #[test]
    fn equal_values_keep_original_order_in_both_directions() {
        // 원래 순서의 성공 횟수: 2, 1, 2, 1
        let hosts = vec![sortable(1, "a", 2), sortable(2, "b", 1), sortable(3, "c", 2), sortable(4, "d", 1)];
        assert_eq!(sorted_ids(&hosts, 3, false), vec![2, 4, 1, 3]);
        assert_eq!(sorted_ids(&hosts, 3, true), vec![1, 3, 2, 4]);
    }

    #[test]
    fn header_click_sorts_ascending_then_toggles_direction() {
        let first = next_sort(None, 4);
        assert_eq!(first, HostSort { column: 4, descending: false });
        let second = next_sort(Some(first), 4);
        assert_eq!(second, HostSort { column: 4, descending: true });
        let other = next_sort(Some(second), 0);
        assert_eq!(other, HostSort { column: 0, descending: false });
    }

    #[test]
    fn sorted_header_shows_direction_arrow_on_active_column_only() {
        let asc = Some(HostSort { column: 0, descending: false });
        let desc = Some(HostSort { column: 0, descending: true });
        assert_eq!(sorted_header_text("Host Name", asc, 0), "Host Name ▲");
        assert_eq!(sorted_header_text("Host Name", desc, 0), "Host Name ▼");
        assert_eq!(sorted_header_text("IP Address", asc, 1), "IP Address");
        assert_eq!(sorted_header_text("Host Name", None, 0), "Host Name");
    }
}

impl App {
    pub(crate) fn new(shot_path: Option<PathBuf>) -> Self {
        let (tx, rx) = mpsc::channel();
        let (update_tx, update_rx) = mpsc::channel();
        let auto_check = shot_path.is_none();
        let saved = load_settings();
        // 호스트 파일을 읽지 못하면 샘플 목록을 몰래 쓰지 않고, 빈 목록과 오류 메시지를 보여 준다
        let (list, hosts_unreadable, message) = match read_hosts_file() {
            Ok(Some(text)) => (text, false, String::new()),
            Ok(None) => (SAMPLE_HOSTS.to_string(), false, String::new()),
            Err(e) => (String::new(), true, fill(tr("Could not read the hosts file: {}"), &[&e])),
        };
        let (favorites, favorites_unreadable, message) = match read_favorites_file() {
            Ok(favs) => (favs, false, message),
            Err(e) => (Vec::new(), true, fill(tr("Could not read the favorites file: {}"), &[&e])),
        };
        let mut app = App {
            hosts: Vec::new(),
            index: HashMap::new(),
            order: VecDeque::new(),
            next_id: 1,
            hosts_unreadable,
            show_options: true,
            list_text: list.clone(),
            applied_text: list,
            favorites,
            favorites_unreadable,
            favorite_name: String::new(),
            use_desc: saved.use_desc,
            skip_first: saved.skip_first,
            skip_last: saved.skip_last,
            start_immediately: saved.start_immediately,
            remember_list: saved.remember_list,
            ping_every: saved.ping_every,
            interval_secs: saved.interval_secs,
            timeout_ms: saved.timeout_ms,
            timeout_text: saved.timeout_ms.to_string(),
            ping_size: saved.ping_size,
            resolve_every: saved.resolve_every,
            use_ip_options: saved.use_ip_options,
            ttl: saved.ttl,
            dont_fragment: saved.dont_fragment,
            window_title: saved.window_title,
            shown_title: APP_TITLE.to_string(),
            high_res: saved.high_res,
            running: false,
            last_round: None,
            round_busy: Arc::new(AtomicBool::new(false)),
            tx,
            rx,
            selected: None,
            filter: Filter::All,
            sort: None,
            message,
            dark_mode: saved.dark_mode,
            applied_dark: None,
            update_tx,
            update_rx,
            update_busy: auto_check,
            update_info: None,
            show_update: false,
            show_guide: false,
            update_message: String::new(),
            shot: shot_path.map(|path| Screenshot {
                path,
                frames: 0,
                requested: false,
                done: Arc::new(AtomicBool::new(false)),
            }),
        };
        app.rebuild_hosts();
        // 저장된 "옵션 창 없이 바로 시작"을 따른다. --screenshot 모드는 옵션 창을 그대로 띄운다
        if auto_check && app.start_immediately {
            app.show_options = false;
            app.running = true;
        }
        if auto_check {
            // 시작할 때 조용히 최신 릴리스를 확인한다
            let tx = app.update_tx.clone();
            std::thread::spawn(move || {
                let event = match check_update() {
                    Ok(Some(info)) => UpdateEvent::Available { info },
                    Ok(None) => UpdateEvent::UpToDate { manual: false },
                    Err(message) => UpdateEvent::Error { message, manual: false },
                };
                let _ = tx.send(event);
            });
        }
        app
    }

    pub(crate) fn new_host(&mut self, target: Target) -> Host {
        let id = self.next_id;
        self.next_id += 1;
        Host { id, target, ip: None, stats: Stats::default(), log: VecDeque::new(), last_ok: None }
    }

    // 목록을 다시 읽되 같은 호스트의 통계는 그대로 둔다
    pub(crate) fn rebuild_hosts(&mut self) {
        let targets = parse_targets(&self.applied_text, self.use_desc, self.skip_first, self.skip_last);
        let mut old = std::mem::take(&mut self.hosts);
        for target in targets {
            let found = old
                .iter()
                .position(|h| h.target.name == target.name && h.target.port == target.port);
            let host = match found {
                Some(pos) => {
                    let mut kept = old.remove(pos);
                    kept.target.description = target.description;
                    kept
                }
                None => self.new_host(target),
            };
            self.hosts.push(host);
        }
        self.index = self.hosts.iter().enumerate().map(|(i, h)| (h.id, i)).collect();
        // 목록에서 빠진 호스트의 기록만 순서 큐에서 뺀다 (남은 기록의 순서와 개수는 그대로 둔다)
        let index = &self.index;
        self.order.retain(|id| index.contains_key(id));
        if self.selected.is_some_and(|id| !self.index.contains_key(&id)) {
            self.selected = None;
        }
    }

    // Start 를 누르면 목록을 적용하고, 읽을 수 있었던 파일이면 저장한다
    pub(crate) fn apply_list(&mut self) {
        self.applied_text = self.list_text.clone();
        self.rebuild_hosts();
        if self.remember_list && self.hosts_unreadable {
            // 읽지 못한 원래 파일을 덮어쓰면 내용이 사라지므로 저장하지 않는다
            self.message = tr("Hosts file could not be read, so the list was not saved").to_string();
        } else if self.remember_list {
            self.message = match std::fs::write(app_path(HOSTS_FILE), &self.applied_text) {
                Ok(_) => fill(tr("{} host(s) applied and saved"), &[&self.hosts.len()]),
                Err(e) => fill(tr("Could not save the list: {}"), &[&e]),
            };
        } else {
            self.message = fill(tr("{} host(s) applied"), &[&self.hosts.len()]);
        }
    }

    // 즐겨찾기를 파일에 쓴다. 읽지 못한 파일은 덮어쓰지 않는다. 성공하면 true
    pub(crate) fn persist_favorites(&mut self) -> bool {
        if self.favorites_unreadable {
            self.message = tr("Favorites file could not be read, so favorites were not saved").to_string();
            return false;
        }
        match write_favorites_file(&self.favorites) {
            Ok(_) => true,
            Err(e) => {
                self.message = fill(tr("Could not save favorites: {}"), &[&e]);
                false
            }
        }
    }

    // 입력칸의 이름으로 지금 주소 목록을 즐겨찾기에 넣는다 (같은 이름이면 바꾼다)
    pub(crate) fn save_favorite(&mut self) {
        let name = self.favorite_name.trim().to_string();
        if name.is_empty() {
            return;
        }
        let replaced = upsert_favorite(&mut self.favorites, &name, &self.list_text);
        self.favorite_name = name.clone();
        if self.persist_favorites() {
            let text = if replaced { tr("Updated favorite '{}'") } else { tr("Added favorite '{}'") };
            self.message = fill(text, &[&name]);
        }
    }

    pub(crate) fn delete_favorite(&mut self) {
        let Some(pos) = find_favorite(&self.favorites, &self.favorite_name) else {
            return;
        };
        let removed = self.favorites.remove(pos);
        if self.persist_favorites() {
            self.message = fill(tr("Deleted favorite '{}'"), &[&removed.name]);
        }
    }

    // 즐겨찾기 목록을 입력칸에 불러온다 (적용은 Start 를 눌러야 한다)
    pub(crate) fn load_favorite(&mut self, pos: usize) {
        if let Some(f) = self.favorites.get(pos) {
            self.list_text = f.list.clone();
            self.favorite_name = f.name.clone();
        }
    }

    // 메뉴에서 고른 즐겨찾기를 바로 적용하고 새 라운드부터 핑한다
    pub(crate) fn run_favorite(&mut self, pos: usize) {
        let Some(name) = self.favorites.get(pos).map(|f| f.name.clone()) else {
            return;
        };
        self.load_favorite(pos);
        self.apply_list();
        self.running = true;
        self.last_round = None;
        self.message = fill(tr("Loaded favorite '{}' ({} host(s))"), &[&name, &self.hosts.len()]);
    }

    pub(crate) fn current_settings(&self) -> Settings {
        Settings {
            use_desc: self.use_desc,
            skip_first: self.skip_first,
            skip_last: self.skip_last,
            start_immediately: self.start_immediately,
            remember_list: self.remember_list,
            ping_every: self.ping_every,
            interval_secs: self.interval_secs,
            timeout_ms: self.timeout_ms,
            ping_size: self.ping_size,
            resolve_every: self.resolve_every,
            use_ip_options: self.use_ip_options,
            ttl: self.ttl,
            dont_fragment: self.dont_fragment,
            window_title: self.window_title.clone(),
            dark_mode: self.dark_mode,
            high_res: self.high_res,
        }
    }

    // 현재 설정을 파일에 저장한다. 실패하면 상태 메시지로 알린다
    pub(crate) fn persist_settings(&mut self) {
        if let Err(e) = save_settings(&self.current_settings()) {
            self.message = fill(tr("Could not save settings: {}"), &[&e]);
        }
    }

    // 핑 시작: 이미 도는 중이면 아무것도 하지 않아 라운드가 더 붙지 않는다
    pub(crate) fn start_pinging(&mut self) {
        if !self.running {
            self.running = true;
            self.last_round = None;
        }
    }

    pub(crate) fn reset_stats(&mut self) {
        for host in &mut self.hosts {
            host.stats = Stats::default();
            host.log.clear();
            host.last_ok = None;
        }
        self.order.clear();
        self.message = tr("Statistics reset").to_string();
    }

    pub(crate) fn start_round(&mut self) {
        let timeout_ms = self.timeout_ms.max(1);
        let ip_options = self
            .use_ip_options
            .then(|| (self.ttl.clamp(1, 255) as u8, if self.dont_fragment { 0x02 } else { 0 }));
        let jobs: Vec<Job> = self
            .hosts
            .iter()
            .map(|h| Job {
                host_id: h.id,
                target: h.target.clone(),
                ip: if self.resolve_every { None } else { h.ip },
                timeout_ms,
                size: self.ping_size,
                ip_options,
            })
            .collect();
        if jobs.is_empty() {
            return;
        }
        let tx = self.tx.clone();
        let busy = Arc::clone(&self.round_busy);
        busy.store(true, Ordering::SeqCst);
        std::thread::spawn(move || {
            run_round(jobs, tx);
            busy.store(false, Ordering::SeqCst);
        });
    }

    pub(crate) fn drain_results(&mut self) {
        while let Ok(result) = self.rx.try_recv() {
            let Some(&pos) = self.index.get(&result.host_id) else {
                continue;
            };
            let host = &mut self.hosts[pos];
            if result.ip.is_some() {
                host.ip = result.ip;
            }
            host.stats.add(&result.record);
            host.last_ok = Some(result.record.ok);
            host.log.push_back(result.record);
            self.order.push_back(host.id);
            // 전체 기록이 상한을 넘으면 가장 오래된 기록 한 건을 그 호스트 로그에서 뺀다
            while self.order.len() > MAX_ACCUMULATED_PINGS {
                let Some(old) = self.order.pop_front() else {
                    break;
                };
                if let Some(&i) = self.index.get(&old) {
                    self.hosts[i].log.pop_front();
                }
            }
        }
    }

    pub(crate) fn save_csv(&mut self) {
        let path = app_path(&format!("pinginfo_export_{}.csv", Local::now().format("%Y%m%d%H%M%S")));
        let mut out = String::from("\u{feff}");
        out.push_str(&HOST_HEADERS.map(tr).join(","));
        out.push('\n');
        for h in &self.hosts {
            out.push_str(&host_csv_row(h, self.high_res).join(","));
            out.push('\n');
        }
        self.message = match std::fs::write(&path, out) {
            Ok(_) => fill(tr("Saved {}"), &[&path.display()]),
            Err(e) => fill(tr("Could not save CSV: {}"), &[&e]),
        };
    }

    // 선택한 호스트의 보관 중인 기록 전부를 시간 순으로 CSV에 쓴다 (UTF-8 BOM)
    pub(crate) fn save_selected_log(&mut self) {
        let Some(host) = self.selected.and_then(|id| self.index.get(&id)).map(|&i| &self.hosts[i]) else {
            return;
        };
        // 파일 이름에 쓸 수 없는 문자는 밑줄로 바꾼다
        let name: String = host
            .target
            .name
            .chars()
            .map(|c| if "<>:\"/\\|?*".contains(c) || c.is_control() { '_' } else { c })
            .collect();
        let path = app_path(&format!(
            "pinginfo_log_{}_{}.csv",
            name,
            Local::now().format("%Y%m%d%H%M%S")
        ));
        let mut out = String::from("\u{feff}");
        let headers = ["Sent On", "Reply IP Address", "Ping Time", "Ping TTL", "Ping Status"];
        out.push_str(&headers.map(tr).join(","));
        out.push('\n');
        for r in &host.log {
            let row = [
                csv_field(&r.at.format("%Y-%m-%d %H:%M:%S").to_string()),
                csv_field(&r.reply.map(|i| i.to_string()).unwrap_or_default()),
                csv_field(&opt_ms(r.ms, self.high_res)),
                csv_field(&r.ttl.map(|t| t.to_string()).unwrap_or_default()),
                csv_field(&r.status),
            ];
            out.push_str(&row.join(","));
            out.push('\n');
        }
        self.message = match std::fs::write(&path, out) {
            Ok(_) => fill(tr("Saved {}"), &[&path.display()]),
            Err(e) => fill(tr("Could not save CSV: {}"), &[&e]),
        };
    }

    pub(crate) fn dialog(&mut self, ctx: &egui::Context) {
        let mut action: Option<DialogAction> = None;
        let mut open = self.show_options;
        egui::Window::new(tr("Ping Options"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                let mut load: Option<usize> = None;
                ui.horizontal(|ui| {
                    let fav_label = ui.label(tr("Favorites:"));
                    egui::ComboBox::from_id_salt("favorites")
                        .width(150.0)
                        .selected_text(if self.favorites.is_empty() { tr("(none)") } else { tr("Select...") })
                        .show_ui(ui, |ui| {
                            for (i, f) in self.favorites.iter().enumerate() {
                                if ui.selectable_label(f.name == self.favorite_name, &f.name).clicked() {
                                    load = Some(i);
                                }
                            }
                        })
                        .response
                        .labelled_by(fav_label.id);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.favorite_name)
                            .hint_text(tr("Name"))
                            .desired_width(140.0),
                    );
                    let name_ok = !self.favorite_name.trim().is_empty();
                    let exists = find_favorite(&self.favorites, &self.favorite_name).is_some();
                    let save_text = if exists { tr("Update Favorite") } else { tr("Add to Favorites") };
                    if ui.add_enabled(name_ok, egui::Button::new(format!("⭐ {save_text}"))).clicked() {
                        action = Some(DialogAction::SaveFavorite);
                    }
                    if ui.add_enabled(exists, egui::Button::new(tr("Delete"))).clicked() {
                        action = Some(DialogAction::DeleteFavorite);
                    }
                });
                if let Some(i) = load {
                    self.load_favorite(i);
                }
                let list_label = ui.label(tr("Addresses list to ping:"));
                ui.add(
                    egui::TextEdit::multiline(&mut self.list_text)
                        .desired_rows(8)
                        .desired_width(f32::INFINITY),
                )
                .labelled_by(list_label.id);
                ui.checkbox(&mut self.use_desc, tr("Use IP-Host Description format"));
                ui.checkbox(
                    &mut self.start_immediately,
                    tr("Start pinging immediately without displaying this dialog-box"),
                );
                ui.checkbox(&mut self.remember_list, tr("Remember addresses list"));
                ui.separator();
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.ping_every, tr("Ping again every..."));
                    ui.add_enabled(
                        self.ping_every,
                        egui::DragValue::new(&mut self.interval_secs).range(1..=86_400),
                    );
                    ui.label(tr("seconds"));
                });
                ui.horizontal(|ui| {
                    let label = ui.label(tr("Ping Timeout (in ms):"));
                    // 원본처럼 입력칸에 직접 쓰고, 옆의 목록에서 고를 수도 있다
                    let edit = ui
                        .add(egui::TextEdit::singleline(&mut self.timeout_text).desired_width(70.0))
                        .labelled_by(label.id);
                    if edit.changed() {
                        if let Some(v) = parse_timeout(&self.timeout_text) {
                            self.timeout_ms = v;
                        }
                    }
                    // 입력칸을 떠나면 적용된 값으로 되돌린다
                    if edit.lost_focus() {
                        self.timeout_text = self.timeout_ms.to_string();
                    }
                    let before = self.timeout_ms;
                    egui::ComboBox::from_id_salt("timeout_presets")
                        .width(24.0)
                        .selected_text("")
                        .show_ui(ui, |ui| {
                            for preset in [500u32, 1000, 1500, 2000, 3000, 5000] {
                                ui.selectable_value(&mut self.timeout_ms, preset, preset.to_string());
                            }
                        });
                    if self.timeout_ms != before {
                        self.timeout_text = self.timeout_ms.to_string();
                    }
                    if parse_timeout(&self.timeout_text).is_none() {
                        let red = ui.visuals().error_fg_color;
                        ui.colored_label(red, tr("1~60000 ms"));
                    }
                });
                ui.horizontal(|ui| {
                    let label = ui.label(tr("Ping Size (in bytes):"));
                    ui.add(egui::DragValue::new(&mut self.ping_size).range(0..=65_535))
                        .labelled_by(label.id);
                });
                ui.label(tr("When CIDR is specified:"));
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.skip_first, tr("Skip the first address"));
                    ui.checkbox(&mut self.skip_last, tr("Skip the last address"));
                });
                ui.checkbox(
                    &mut self.resolve_every,
                    tr("Resolve host name to IP address on every ping"),
                );
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.use_ip_options, tr("Use IP Options:"));
                    let ttl_label = ui.label(tr("Time To Live:"));
                    ui.add_enabled(
                        self.use_ip_options,
                        egui::DragValue::new(&mut self.ttl).range(1..=255),
                    )
                    .labelled_by(ttl_label.id);
                    ui.add_enabled(
                        self.use_ip_options,
                        egui::Checkbox::new(&mut self.dont_fragment, tr("Don't Fragment")),
                    );
                });
                ui.horizontal(|ui| {
                    let title_label = ui.label(tr("Window Title:"));
                    ui.add(egui::TextEdit::singleline(&mut self.window_title).desired_width(260.0))
                        .labelled_by(title_label.id);
                });
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button(tr("Start")).clicked() {
                        action = Some(DialogAction::Start);
                    }
                    if ui.button(tr("Cancel")).clicked() {
                        action = Some(DialogAction::Cancel);
                    }
                });
            });
        self.show_options = open;
        match action {
            Some(DialogAction::Start) => {
                self.apply_list();
                self.persist_settings();
                self.show_options = false;
                self.running = true;
                self.last_round = None;
            }
            Some(DialogAction::Cancel) => {
                self.list_text = self.applied_text.clone();
                self.show_options = false;
            }
            Some(DialogAction::SaveFavorite) => self.save_favorite(),
            Some(DialogAction::DeleteFavorite) => self.delete_favorite(),
            None => {}
        }
    }

    pub(crate) fn check_updates(&mut self) {
        if self.update_busy {
            return;
        }
        self.update_busy = true;
        self.update_message.clear();
        self.message = tr("Checking for updates...").to_string();
        let tx = self.update_tx.clone();
        std::thread::spawn(move || {
            let event = match check_update() {
                Ok(Some(info)) => UpdateEvent::Available { info },
                Ok(None) => UpdateEvent::UpToDate { manual: true },
                Err(message) => UpdateEvent::Error { message, manual: true },
            };
            let _ = tx.send(event);
        });
    }

    pub(crate) fn start_update_download(&mut self) {
        let Some(info) = self.update_info.clone() else {
            return;
        };
        if self.update_busy {
            return;
        }
        self.update_busy = true;
        self.update_message.clear();
        let tx = self.update_tx.clone();
        std::thread::spawn(move || {
            let dest = std::env::temp_dir().join(format!("MultiPingSetup-v{}.update.exe", info.version));
            let result = download_update(&info, &dest).map(|_| dest);
            let _ = tx.send(UpdateEvent::Downloaded { result });
        });
    }

    pub(crate) fn poll_updates(&mut self, ctx: &egui::Context) {
        while let Ok(event) = self.update_rx.try_recv() {
            match event {
                UpdateEvent::Available { info } => {
                    self.update_busy = false;
                    self.message = fill(tr("Update v{} is available"), &[&info.version]);
                    self.update_info = Some(info);
                    self.update_message.clear();
                    self.show_update = true;
                }
                UpdateEvent::UpToDate { manual } => {
                    self.update_busy = false;
                    if manual {
                        self.message = fill(tr("MultiPing v{} is up to date"), &[&CURRENT_VERSION]);
                    }
                }
                UpdateEvent::Error { message, manual } => {
                    self.update_busy = false;
                    if manual {
                        self.message = fill(tr("Update check failed: {}"), &[&message]);
                    }
                }
                UpdateEvent::Downloaded { result } => {
                    self.update_busy = false;
                    match result {
                        Ok(path) => match spawn_update_helper(&path) {
                            Ok(_) => {
                                self.message = tr("Restarting to install update...").to_string();
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                            Err(e) => {
                                self.update_message = fill(tr("Could not start updater: {}"), &[&e]);
                                self.message = self.update_message.clone();
                            }
                        },
                        Err(e) => {
                            self.update_message = fill(tr("Download failed: {}"), &[&e]);
                            self.message = self.update_message.clone();
                        }
                    }
                }
            }
        }
    }

    pub(crate) fn update_dialog(&mut self, ctx: &egui::Context) {
        if !self.show_update {
            return;
        }
        let Some(info) = self.update_info.clone() else {
            return;
        };
        let mut open = true;
        egui::Window::new(tr("Update Available"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(fill(
                    tr("MultiPing v{} is available (current: v{})."),
                    &[&info.version, &CURRENT_VERSION],
                ));
                if !info.notes.is_empty() {
                    let notes: String = info.notes.chars().take(1500).collect();
                    ui.add_space(4.0);
                    egui::ScrollArea::vertical().max_height(160.0).show(ui, |ui| {
                        ui.label(notes);
                    });
                }
                ui.add_space(6.0);
                if self.update_busy {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(tr("Downloading update..."));
                    });
                } else {
                    ui.horizontal(|ui| {
                        if ui.button(tr("Update and Restart")).clicked() {
                            self.start_update_download();
                        }
                        if ui.button(tr("Later")).clicked() {
                            self.show_update = false;
                        }
                    });
                }
                if !self.update_message.is_empty() {
                    ui.label(&self.update_message);
                }
            });
        self.show_update = open && self.show_update;
    }

    // 사용 안내 창: 비모달이라 목록을 고치거나 핑을 하면서 함께 볼 수 있다
    pub(crate) fn guide_window(&mut self, ctx: &egui::Context) {
        if !self.show_guide {
            return;
        }
        let mut open = true;
        egui::Window::new(tr("User Guide"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(520.0)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                    for (i, &(heading, lines)) in USER_GUIDE.iter().enumerate() {
                        if i > 0 {
                            ui.add_space(8.0);
                        }
                        ui.heading(tr(heading));
                        for &line in lines {
                            ui.label(format!("• {}", tr(line)));
                        }
                    }
                });
            });
        self.show_guide = open;
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.drain_results();
        self.poll_updates(&ctx);
        if self.update_busy {
            ctx.request_repaint_after(Duration::from_millis(200));
        }

        // 다크 모드 설정 적용 및 저장
        if self.applied_dark != Some(self.dark_mode) {
            ctx.set_visuals(if self.dark_mode {
                egui::Visuals::dark()
            } else {
                egui::Visuals::light()
            });
            if self.applied_dark.is_some() {
                self.persist_settings();
            }
            self.applied_dark = Some(self.dark_mode);
        }

        // 창 제목 (Window Title 항목)
        let title = if self.window_title.trim().is_empty() {
            APP_TITLE.to_string()
        } else {
            self.window_title.trim().to_string()
        };
        if title != self.shown_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.shown_title = title;
        }

        // 핑 라운드 시작 (간격마다, 또는 한 번만). 이전 라운드가 아직 돌고 있으면 끝난 뒤에 시작한다
        if self.running {
            let interval = Duration::from_secs(self.interval_secs as u64);
            let due = match self.last_round {
                None => true,
                Some(t) => self.ping_every && t.elapsed() >= interval,
            };
            if due && !self.round_busy.load(Ordering::SeqCst) {
                self.last_round = Some(Instant::now());
                self.start_round();
                if !self.ping_every {
                    self.running = false;
                }
            }
            ctx.request_repaint_after(Duration::from_millis(250));
        }

        // --screenshot 모드: 약 120프레임 뒤 창 그림을 PNG로 저장하고 종료한다
        if let Some(shot) = &mut self.shot {
            shot.frames += 1;
            if shot.frames >= 120 && !shot.requested {
                shot.requested = true;
                let path = shot.path.clone();
                let done = Arc::clone(&shot.done);
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(
                    egui::ScreenshotCallback::new(move |image| {
                        let [w, h] = image.resolution();
                        if let Some(buf) =
                            image::RgbaImage::from_raw(w as u32, h as u32, image.as_raw().to_vec())
                        {
                            if let Err(e) = buf.save(&path) {
                                eprintln!("save failed: {e}");
                            }
                        }
                        done.store(true, Ordering::SeqCst);
                    }),
                ));
            }
            if shot.done.load(Ordering::SeqCst) || shot.frames > 600 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            ctx.request_repaint();
        }

        egui::Panel::top("menu").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button(tr("File"), |ui| {
                    if ui.button(tr("Save Pings to CSV")).clicked() {
                        self.save_csv();
                        ui.close();
                    }
                    let has_selected = self.selected.is_some_and(|id| self.index.contains_key(&id));
                    if ui
                        .add_enabled(has_selected, egui::Button::new(tr("Save Selected Host Log to CSV")))
                        .clicked()
                    {
                        self.save_selected_log();
                        ui.close();
                    }
                    if ui.button(tr("Exit")).clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
                ui.menu_button(tr("Edit"), |ui| {
                    if ui.button(tr("Reset")).clicked() {
                        self.reset_stats();
                        ui.close();
                    }
                });
                ui.menu_button(tr("View"), |ui| {
                    ui.radio_value(&mut self.filter, Filter::All, Filter::All.label());
                    ui.radio_value(&mut self.filter, Filter::FailedOnly, Filter::FailedOnly.label());
                    ui.radio_value(&mut self.filter, Filter::SucceededOnly, Filter::SucceededOnly.label());
                    ui.separator();
                    if ui
                        .add_enabled(self.sort.is_some(), egui::Button::new(tr("Original Order")))
                        .clicked()
                    {
                        self.sort = None;
                        ui.close();
                    }
                    ui.separator();
                    ui.checkbox(&mut self.high_res, tr("High Resolution Ping Time"));
                    ui.checkbox(&mut self.dark_mode, tr("Dark Mode"));
                });
                ui.menu_button(tr("Options"), |ui| {
                    if ui.button(tr("Ping Options")).clicked() {
                        self.show_options = true;
                        ui.close();
                    }
                    if ui.button(tr("Start Pinging")).clicked() {
                        self.start_pinging();
                        ui.close();
                    }
                    if ui.button(tr("Stop Pinging")).clicked() {
                        self.running = false;
                        ui.close();
                    }
                });
                ui.menu_button(tr("Favorites"), |ui| {
                    if ui.button(tr("Add Current List to Favorites...")).clicked() {
                        self.list_text = self.applied_text.clone();
                        self.show_options = true;
                        ui.close();
                    }
                    ui.separator();
                    if self.favorites.is_empty() {
                        ui.weak(tr("(none)"));
                    }
                    let mut run = None;
                    for (i, f) in self.favorites.iter().enumerate() {
                        if ui.button(format!("⭐ {}", f.name)).clicked() {
                            run = Some(i);
                            ui.close();
                        }
                    }
                    if let Some(i) = run {
                        self.run_favorite(i);
                    }
                });
                ui.menu_button(tr("Help"), |ui| {
                    if ui.button(tr("User Guide")).clicked() {
                        self.show_guide = true;
                        ui.close();
                    }
                    if ui.button(tr("Check for Updates...")).clicked() {
                        self.check_updates();
                        ui.close();
                    }
                    ui.separator();
                    ui.label(fill(tr("MultiPing v{} - Rust rebuild"), &[&CURRENT_VERSION]));
                });
            });
        });

        egui::Panel::top("toolbar").show(ui, |ui| {
            ui.horizontal(|ui| {
                if tool_button(ui, ToolIcon::Options, tr("Ping Options"), true).clicked() {
                    self.show_options = true;
                }
                // 핑 중에는 시작을, 멈춘 상태에서는 중지를 흐리게 보여 지금 상태를 알 수 있게 한다
                if tool_button(ui, ToolIcon::Start, tr("Start Pinging"), !self.running).clicked() {
                    self.start_pinging();
                }
                if tool_button(ui, ToolIcon::Stop, tr("Stop Pinging"), self.running).clicked() {
                    self.running = false;
                }
                ui.separator();
                egui::ComboBox::from_id_salt("filter")
                    .selected_text(self.filter.label())
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.filter, Filter::All, Filter::All.label());
                        ui.selectable_value(&mut self.filter, Filter::FailedOnly, Filter::FailedOnly.label());
                        ui.selectable_value(&mut self.filter, Filter::SucceededOnly, Filter::SucceededOnly.label());
                    });
                ui.separator();
                if ui.add(egui::Label::new(tr("Dark Mode")).sense(egui::Sense::click())).clicked() {
                    self.dark_mode = !self.dark_mode;
                }
                toggle_switch(ui, &mut self.dark_mode);
            });
        });

        egui::Panel::bottom("status").show(ui, |ui| {
            ui.horizontal(|ui| {
                let state = tr(if self.running { "Pinging" } else { "Stopped" });
                let next = match (self.running, self.last_round) {
                    (true, Some(t)) if self.ping_every => {
                        let left = (self.interval_secs as i64 - t.elapsed().as_secs() as i64).max(0);
                        fill(tr("Next ping in {} s"), &[&left])
                    }
                    _ => String::new(),
                };
                ui.label(fill(tr("{} | {} item(s) | {}"), &[&state, &self.hosts.len(), &next]));
                ui.separator();
                ui.label(&self.message);
            });
        });

        egui::Panel::bottom("log").resizable(true).default_size(220.0).show(ui, |ui| {
            let Some(id) = self.selected else {
                ui.label(tr("Click a host in the upper list to see its ping log here."));
                return;
            };
            let Some(host) = self.index.get(&id).map(|&i| &self.hosts[i]) else {
                return;
            };
            let total = host.log.len();
            ui.label(fill(tr("{}: {} pings logged"), &[&host.target.name, &total]));
            let row_height = ui.text_style_height(&egui::TextStyle::Body) + 4.0;
            let mut table = TableBuilder::new(ui).striped(true).resizable(true);
            for _ in 0..5 {
                table = table.column(Column::auto().at_least(60.0));
            }
            table
                .header(row_height, |mut header| {
                    for title in ["Sent On", "Reply IP Address", "Ping Time", "Ping TTL", "Ping Status"] {
                        header.col(|ui| {
                            ui.strong(tr(title));
                        });
                    }
                })
                .body(|body| {
                    // 최근 기록부터 보여 주고, 화면에 보이는 줄만 그린다
                    body.rows(row_height, total, |mut row| {
                        let r = &host.log[total - 1 - row.index()];
                        let cells = [
                            r.at.format("%Y-%m-%d %H:%M:%S").to_string(),
                            r.reply.map(|i| i.to_string()).unwrap_or_default(),
                            opt_ms(r.ms, self.high_res),
                            r.ttl.map(|t| t.to_string()).unwrap_or_default(),
                            r.status.clone(),
                        ];
                        for text in cells {
                            row.col(|ui| {
                                ui.label(text);
                            });
                        }
                    });
                });
        });

        egui::CentralPanel::default().show(ui, |ui| {
            // 필터를 거친 호스트의 위치 목록을 만들고 정렬 기준대로 다시 세운다 (self.hosts 순서는 그대로 둔다)
            let mut shown: Vec<usize> = (0..self.hosts.len())
                .filter(|&i| self.filter.allows(self.hosts[i].last_ok))
                .collect();
            sort_host_indices(&self.hosts, &mut shown, self.sort);
            let row_height = ui.text_style_height(&egui::TextStyle::Body) + 4.0;
            let mut clicked: Option<u64> = None;
            let mut header_clicked: Option<usize> = None;
            // 표는 세로 스크롤만 가지므로, 넘치는 열은 바깥 가로 스크롤로 본다
            egui::ScrollArea::horizontal().auto_shrink([false, false]).show(ui, |ui| {
                let mut table = TableBuilder::new(ui)
                    .striped(true)
                    .resizable(true)
                    .sense(egui::Sense::click());
                for _ in HOST_HEADERS {
                    table = table.column(Column::auto().at_least(40.0));
                }
                table
                    .header(row_height, |mut header| {
                        for (column, title) in HOST_HEADERS.into_iter().enumerate() {
                            header.col(|ui| {
                                // 제목을 누르면 정렬한다 (열 너비 조절은 칸 가장자리 드래그로 그대로 된다)
                                let text = sorted_header_text(tr(title), self.sort, column);
                                let label = egui::Label::new(egui::RichText::new(text).strong())
                                    .sense(egui::Sense::click());
                                if ui.add(label).clicked() {
                                    header_clicked = Some(column);
                                }
                            });
                        }
                    })
                    .body(|body| {
                        // 화면에 보이는 줄만 그린다
                        body.rows(row_height, shown.len(), |mut row| {
                            let h = &self.hosts[shown[row.index()]];
                            row.set_selected(self.selected == Some(h.id));
                            row.col(|ui| {
                                ui.horizontal(|ui| {
                                    let (icon_rect, _) = ui.allocate_exact_size(
                                        egui::vec2(12.0, 16.0),
                                        egui::Sense::hover(),
                                    );
                                    if let Some(color) = host_status_color(h.last_ok) {
                                        ui.painter().circle_filled(icon_rect.center(), 4.0, color);
                                    }
                                    if ui
                                        .selectable_label(self.selected == Some(h.id), &h.target.name)
                                        .clicked()
                                    {
                                        clicked = Some(h.id);
                                    }
                                });
                            });
                            let s = &h.stats;
                            let cells: [String; 17] = [
                                h.ip.map(|i| i.to_string()).unwrap_or_default(),
                                s.last_reply.map(|i| i.to_string()).unwrap_or_default(),
                                s.succeed.to_string(),
                                s.failed.to_string(),
                                s.shown_streak.to_string(),
                                s.max_streak.to_string(),
                                s.percent_failed(),
                                s.sent.to_string(),
                                s.last_status.clone(),
                                opt_ms(s.last_ms, self.high_res),
                                s.last_ttl.map(|t| t.to_string()).unwrap_or_default(),
                                s.average_ms().map(|v| fmt_ms(v, self.high_res)).unwrap_or_default(),
                                opt_ms(s.min_ms, self.high_res),
                                opt_ms(s.max_ms, self.high_res),
                                h.target.description.clone(),
                                fmt_time(s.last_succeed_on),
                                fmt_time(s.last_failed_on),
                            ];
                            for text in cells {
                                row.col(|ui| {
                                    ui.label(text);
                                });
                            }
                            // 이름 칸 밖의 다른 칸을 눌러도 호스트가 선택된다
                            if row.response().clicked() {
                                clicked = Some(h.id);
                            }
                        });
                    });
            });
            if let Some(column) = header_clicked {
                self.sort = Some(next_sort(self.sort, column));
            }
            if let Some(id) = clicked {
                self.selected = Some(id);
            }
        });

        if self.show_options {
            self.dialog(&ctx);
        }
        self.update_dialog(&ctx);
        self.guide_window(&ctx);
    }
}
