// 여러 호스트를 주기적으로 핑하고 통계 표와 상세 로그를 보여주는 데스크톱 핑 모니터
use chrono::{DateTime, Local};
use eframe::egui;
use std::collections::VecDeque;
use std::ffi::c_void;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream, ToSocketAddrs};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

// 원본 기본값 (MECHANICS.md 참고)
const DEFAULT_INTERVAL_SECS: u32 = 30;
const DEFAULT_TIMEOUT_MS: u32 = 1000;
const DEFAULT_PING_SIZE: u32 = 32;
const DEFAULT_TTL: u32 = 64;
const MAX_CONCURRENT: usize = 100;
const MAX_LOG_PER_HOST: usize = 50_000;
const SHOW_LOG_ROWS: usize = 500;
const APP_TITLE: &str = "MultiPing";
const GITHUB_REPO: &str = "mikichat/rust-ping";
const UPDATE_ASSET: &str = "MultiPing.exe";
const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

const HOSTS_FILE: &str = "pinginfo_hosts.txt";
const SETTINGS_FILE: &str = "pinginfo_settings.txt";
const SAMPLE_HOSTS: &str = "8.8.8.8\n1.1.1.1\n";

const HOST_HEADERS: [&str; 18] = [
    "Host Name",
    "IP Address",
    "Reply IP Address",
    "Succeed Count",
    "Failed Count",
    "Consecutive Failed Count",
    "Max Consecutive Failed Count",
    "% Failed",
    "Total Sent Pings",
    "Last Ping Status",
    "Last Ping Time",
    "Last Ping TTL",
    "Average Ping Time",
    "Minimum Ping Time",
    "Maximum Ping Time",
    "Description",
    "Last Succeed On",
    "Last Failed On",
];

#[repr(C)]
struct IpOptionInformation {
    ttl: u8,
    tos: u8,
    flags: u8,
    options_size: u8,
    options_data: *mut u8,
}

#[repr(C)]
struct IcmpEchoReply {
    address: u32,
    status: u32,
    round_trip_time: u32,
    data_size: u16,
    reserved: u16,
    data: *mut c_void,
    options: IpOptionInformation,
}

#[link(name = "iphlpapi")]
unsafe extern "system" {
    fn IcmpCreateFile() -> isize;
    fn IcmpCloseHandle(handle: isize) -> i32;
    fn IcmpSendEcho(
        handle: isize,
        dest: u32,
        request: *const c_void,
        request_size: u16,
        options: *const IpOptionInformation,
        reply: *mut c_void,
        reply_size: u32,
        timeout: u32,
    ) -> u32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetUserDefaultUILanguage() -> u16;
}

// 화면 언어: Windows 표시 언어가 한국어면 한글, 그 외는 영문.
// 환경 변수 MULTIPING_LANG=ko 또는 en으로 강제할 수 있다 (확인용).
fn is_korean() -> bool {
    static KOREAN: OnceLock<bool> = OnceLock::new();
    *KOREAN.get_or_init(|| match std::env::var("MULTIPING_LANG").as_deref() {
        Ok("ko") => true,
        Ok("en") => false,
        // SAFETY: 인자 없이 현재 사용자 표시 언어 ID만 읽는 Win32 호출이다.
        // 하위 10비트가 주 언어 ID이고 0x12가 LANG_KOREAN이다.
        _ => (unsafe { GetUserDefaultUILanguage() } & 0x3ff) == 0x12,
    })
}

// 영문 원문을 현재 화면 언어로 바꾼다. 번역 표에 없으면 원문 그대로.
fn tr(en: &str) -> &str {
    if is_korean() { korean(en).unwrap_or(en) } else { en }
}

// 템플릿의 `{}` 자리를 순서대로 채운다 (번역된 문장은 format!에 쓸 수 없어서).
fn fill(template: &str, args: &[&dyn std::fmt::Display]) -> String {
    let mut out = String::new();
    let mut parts = template.split("{}");
    out.push_str(parts.next().unwrap_or_default());
    for (i, part) in parts.enumerate() {
        if let Some(arg) = args.get(i) {
            out.push_str(&arg.to_string());
        }
        out.push_str(part);
    }
    out
}

fn korean(en: &str) -> Option<&'static str> {
    Some(match en {
        // 메뉴와 도구줄
        "File" => "파일",
        "Save Pings to CSV" => "핑 결과를 CSV로 저장",
        "Exit" => "끝내기",
        "Edit" => "편집",
        "Reset" => "초기화",
        "View" => "보기",
        "Show All Hosts" => "모든 호스트 표시",
        "Show Only Failed Hosts" => "실패한 호스트만 표시",
        "Show Only Succeeded Hosts" => "성공한 호스트만 표시",
        "High Resolution Ping Time" => "고해상도 핑 시간",
        "Dark Mode" => "다크 모드",
        "Options" => "옵션",
        "Ping Options" => "핑 옵션",
        "Start Pinging" => "핑 시작",
        "Stop Pinging" => "핑 중지",
        "Help" => "도움말",
        "Check for Updates..." => "업데이트 확인...",
        "MultiPing v{} - Rust rebuild" => "MultiPing v{} - Rust 재구현판",
        // 호스트 표와 로그 표 머리글 (CSV 머리글에도 쓰임)
        "Host Name" => "호스트 이름",
        "IP Address" => "IP 주소",
        "Reply IP Address" => "응답 IP 주소",
        "Succeed Count" => "성공 횟수",
        "Failed Count" => "실패 횟수",
        "Consecutive Failed Count" => "연속 실패 횟수",
        "Max Consecutive Failed Count" => "최대 연속 실패 횟수",
        "% Failed" => "실패율(%)",
        "Total Sent Pings" => "보낸 핑 수",
        "Last Ping Status" => "마지막 핑 상태",
        "Last Ping Time" => "마지막 핑 시간",
        "Last Ping TTL" => "마지막 핑 TTL",
        "Average Ping Time" => "평균 핑 시간",
        "Minimum Ping Time" => "최소 핑 시간",
        "Maximum Ping Time" => "최대 핑 시간",
        "Description" => "설명",
        "Last Succeed On" => "마지막 성공 시각",
        "Last Failed On" => "마지막 실패 시각",
        "Sent On" => "보낸 시각",
        "Ping Time" => "핑 시간",
        "Ping TTL" => "핑 TTL",
        "Ping Status" => "핑 상태",
        // 핑 상태
        "Success" => "성공",
        "Destination Net Unreachable" => "대상 네트워크에 연결할 수 없음",
        "Destination Host Unreachable" => "대상 호스트에 연결할 수 없음",
        "Destination Protocol Unreachable" => "대상 프로토콜에 연결할 수 없음",
        "Packet Too Big" => "패킷이 너무 큼",
        "Request Timeout" => "요청 시간 초과",
        "TTL Expired In Transit" => "전송 중 TTL 만료",
        "TTL Expired In Reassemble" => "재조립 중 TTL 만료",
        "Error {}" => "오류 {}",
        "Connection Failed" => "연결 실패",
        "Ping Channel Failed" => "핑 채널 실패",
        "Bad Host Name" => "잘못된 호스트 이름",
        // 핑 옵션 창
        "Addresses list to ping:" => "핑할 주소 목록:",
        "Use IP-Host Description format" => "IP-호스트 설명 형식 사용",
        "Start pinging immediately without displaying this dialog-box" => {
            "이 창을 띄우지 않고 바로 핑 시작"
        }
        "Remember addresses list" => "주소 목록 기억",
        "Ping again every..." => "다시 핑하는 간격...",
        "seconds" => "초",
        "Ping Timeout (in ms):" => "핑 제한 시간 (ms):",
        "Ping Size (in bytes):" => "핑 크기 (바이트):",
        "When CIDR is specified:" => "CIDR을 지정했을 때:",
        "Skip the first address" => "첫 주소 건너뛰기",
        "Skip the last address" => "마지막 주소 건너뛰기",
        "Resolve host name to IP address on every ping" => "핑할 때마다 호스트 이름을 IP 주소로 변환",
        "Use IP Options:" => "IP 옵션 사용:",
        "Time To Live:" => "TTL:",
        "Don't Fragment" => "조각화 안 함",
        "Window Title:" => "창 제목:",
        "Start" => "시작",
        "Cancel" => "취소",
        // 상태 줄과 로그
        "Pinging" => "핑 중",
        "Stopped" => "중지됨",
        "Next ping in {} s" => "다음 핑까지 {}초",
        "{} | {} item(s) | {}" => "{} | 항목 {}개 | {}",
        "Click a host in the upper list to see its ping log here." => {
            "위 목록에서 호스트를 누르면 여기에 핑 기록이 나옵니다."
        }
        "{}: {} pings logged, showing the latest {}" => "{}: 핑 {}건 기록, 최근 {}건 표시",
        "{} host(s) applied and saved" => "호스트 {}개 적용 및 저장",
        "Could not save the list: {}" => "목록을 저장하지 못했습니다: {}",
        "{} host(s) applied" => "호스트 {}개 적용",
        "Statistics reset" => "통계를 초기화했습니다",
        "Saved {}" => "저장함: {}",
        "Could not save CSV: {}" => "CSV를 저장하지 못했습니다: {}",
        // 업데이트
        "Checking for updates..." => "업데이트 확인 중...",
        "Update v{} is available" => "v{} 업데이트가 있습니다",
        "MultiPing v{} is up to date" => "MultiPing v{}은(는) 최신 버전입니다",
        "Update check failed: {}" => "업데이트 확인 실패: {}",
        "Restarting to install update..." => "업데이트를 설치하려고 다시 시작하는 중...",
        "Could not start updater: {}" => "업데이트 도우미를 시작하지 못했습니다: {}",
        "Download failed: {}" => "다운로드 실패: {}",
        "Update Available" => "업데이트 있음",
        "MultiPing v{} is available (current: v{})." => "MultiPing v{}을(를) 받을 수 있습니다 (현재: v{}).",
        "Downloading update..." => "업데이트 내려받는 중...",
        "Update and Restart" => "업데이트 후 다시 시작",
        "Later" => "나중에",
        "release has no {} asset" => "릴리스에 {} 파일이 없습니다",
        "release asset has no download URL" => "릴리스 파일에 다운로드 주소가 없습니다",
        "downloaded file is not a Windows executable" => "받은 파일이 Windows 실행 파일이 아닙니다",
        _ => return None,
    })
}

#[derive(Clone, PartialEq)]
struct Target {
    name: String,
    port: Option<u16>,
    description: String,
}

#[derive(Clone)]
struct Record {
    at: DateTime<Local>,
    ok: bool,
    ms: Option<f32>,
    ttl: Option<u8>,
    reply: Option<Ipv4Addr>,
    status: String,
}

#[derive(Default, Clone)]
struct Stats {
    sent: u32,
    succeed: u32,
    failed: u32,
    streak: u32,
    shown_streak: u32,
    max_streak: u32,
    sum_ms: f64,
    min_ms: Option<f32>,
    max_ms: Option<f32>,
    last_status: String,
    last_ms: Option<f32>,
    last_ttl: Option<u8>,
    last_reply: Option<Ipv4Addr>,
    last_succeed_on: Option<DateTime<Local>>,
    last_failed_on: Option<DateTime<Local>>,
}

impl Stats {
    fn add(&mut self, r: &Record) {
        self.sent += 1;
        self.last_status = r.status.clone();
        self.last_ms = r.ms;
        self.last_ttl = r.ttl;
        if r.reply.is_some() {
            self.last_reply = r.reply;
        }
        if r.ok {
            self.succeed += 1;
            // 원본: 연속 실패 값은 성공 후에도 마지막 값을 그대로 보여준다
            self.streak = 0;
            let ms = r.ms.unwrap_or(0.0);
            self.sum_ms += ms as f64;
            self.min_ms = Some(self.min_ms.map_or(ms, |m| m.min(ms)));
            self.max_ms = Some(self.max_ms.map_or(ms, |m| m.max(ms)));
            self.last_succeed_on = Some(r.at);
        } else {
            self.failed += 1;
            self.streak += 1;
            self.shown_streak = self.streak;
            self.max_streak = self.max_streak.max(self.streak);
            self.last_failed_on = Some(r.at);
        }
    }

    // 원본과 같이 소수 둘째 자리까지, 값이 0이면 "0"으로 표시
    fn percent_failed(&self) -> String {
        if self.sent == 0 {
            return String::new();
        }
        let text = format!("{:.2}", self.failed as f64 * 100.0 / self.sent as f64);
        if text == "0.00" {
            "0%".to_string()
        } else {
            format!("{text}%")
        }
    }

    fn average_ms(&self) -> Option<f32> {
        (self.succeed > 0).then(|| (self.sum_ms / self.succeed as f64) as f32)
    }
}

struct Host {
    id: u64,
    target: Target,
    ip: Option<Ipv4Addr>,
    stats: Stats,
    log: VecDeque<Record>,
    last_ok: Option<bool>,
}

struct Job {
    host_id: u64,
    target: Target,
    ip: Option<Ipv4Addr>,
    timeout_ms: u32,
    size: u32,
    ip_options: Option<(u8, u8)>,
}

struct PingResult {
    host_id: u64,
    ip: Option<Ipv4Addr>,
    record: Record,
}

#[derive(PartialEq, Clone, Copy)]
enum Filter {
    All,
    FailedOnly,
    SucceededOnly,
}

impl Filter {
    fn allows(self, last_ok: Option<bool>) -> bool {
        match self {
            Filter::All => true,
            Filter::FailedOnly => last_ok == Some(false),
            Filter::SucceededOnly => last_ok == Some(true),
        }
    }

    fn label(self) -> &'static str {
        match self {
            Filter::All => tr("Show All Hosts"),
            Filter::FailedOnly => tr("Show Only Failed Hosts"),
            Filter::SucceededOnly => tr("Show Only Succeeded Hosts"),
        }
    }
}

#[derive(PartialEq, Clone, Copy)]
enum DialogAction {
    Start,
    Cancel,
}

struct Screenshot {
    path: PathBuf,
    frames: u32,
    requested: bool,
    done: Arc<AtomicBool>,
}

#[derive(Clone)]
struct UpdateInfo {
    version: String,
    url: String,
    notes: String,
}

enum UpdateEvent {
    UpToDate { manual: bool },
    Available { info: UpdateInfo },
    Error { message: String, manual: bool },
    Downloaded { result: Result<PathBuf, String> },
}

struct App {
    hosts: Vec<Host>,
    next_id: u64,
    // Ping Options 창 (원본 대화상자와 같은 이름의 항목)
    show_options: bool,
    list_text: String,
    applied_text: String,
    use_desc: bool,
    skip_first: bool,
    skip_last: bool,
    start_immediately: bool,
    remember_list: bool,
    ping_every: bool,
    interval_secs: u32,
    timeout_ms: u32,
    timeout_text: String,
    ping_size: u32,
    resolve_every: bool,
    use_ip_options: bool,
    ttl: u32,
    dont_fragment: bool,
    window_title: String,
    shown_title: String,
    // 실행 상태
    high_res: bool,
    running: bool,
    last_round: Option<Instant>,
    tx: mpsc::Sender<PingResult>,
    rx: mpsc::Receiver<PingResult>,
    selected: Option<u64>,
    filter: Filter,
    message: String,
    dark_mode: bool,
    applied_dark: Option<bool>,
    // 자동 업데이트
    update_tx: mpsc::Sender<UpdateEvent>,
    update_rx: mpsc::Receiver<UpdateEvent>,
    update_busy: bool,
    update_info: Option<UpdateInfo>,
    show_update: bool,
    update_message: String,
    shot: Option<Screenshot>,
}

fn app_path(name: &str) -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(name)))
        .unwrap_or_else(|| PathBuf::from(name))
}

fn load_dark_mode() -> bool {
    std::fs::read_to_string(app_path(SETTINGS_FILE))
        .map(|text| text.trim() == "dark")
        .unwrap_or(false)
}

fn save_dark_mode(dark: bool) {
    let _ = std::fs::write(app_path(SETTINGS_FILE), if dark { "dark\n" } else { "light\n" });
}

// 호스트 이름 앞 상태 아이콘 색: 응답 성공은 파랑, 실패는 빨강, 결과 없음은 표시하지 않음
fn host_status_color(last_ok: Option<bool>) -> Option<egui::Color32> {
    match last_ok {
        Some(true) => Some(egui::Color32::from_rgb(0x1E, 0x88, 0xE5)),
        Some(false) => Some(egui::Color32::from_rgb(0xE5, 0x39, 0x35)),
        None => None,
    }
}

fn elapsed_ms(start: Instant) -> f32 {
    start.elapsed().as_secs_f64() as f32 * 1000.0
}

fn fmt_ms(ms: f32, high_res: bool) -> String {
    if high_res {
        format!("{ms:.3}")
    } else {
        format!("{ms:.0}")
    }
}

fn opt_ms(ms: Option<f32>, high_res: bool) -> String {
    ms.map(|v| fmt_ms(v, high_res)).unwrap_or_default()
}

fn fmt_time(t: Option<DateTime<Local>>) -> String {
    t.map(|v| v.format("%Y-%m-%d %H:%M:%S").to_string()).unwrap_or_default()
}

fn csv_field(text: &str) -> String {
    format!("\"{}\"", text.replace('"', "\"\""))
}

// CIDR(예: 192.168.0.0/24)을 주소 목록으로 펼친다. 16~32비트만 받는다
fn expand_cidr(text: &str, skip_first: bool, skip_last: bool) -> Option<Vec<Target>> {
    let (addr, prefix) = text.split_once('/')?;
    let ip: Ipv4Addr = addr.trim().parse().ok()?;
    let prefix: u32 = prefix.trim().parse().ok()?;
    if !(16..=32).contains(&prefix) {
        return None;
    }
    let size = 1u32 << (32 - prefix);
    let base = u32::from(ip) & !(size - 1);
    let mut list = Vec::new();
    for offset in 0..size {
        if (offset == 0 && skip_first) || (offset == size - 1 && skip_last) {
            continue;
        }
        list.push(Target {
            name: Ipv4Addr::from(base + offset).to_string(),
            port: None,
            description: String::new(),
        });
    }
    Some(list)
}

// 줄마다 "주소[:포트]"를 읽는다. 설명 형식을 켜면 뒤의 글자를 설명으로 쓴다
fn parse_targets(text: &str, use_desc: bool, skip_first: bool, skip_last: bool) -> Vec<Target> {
    text.lines()
        .flat_map(|line| {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                return Vec::new();
            }
            if let Some(list) = expand_cidr(line, skip_first, skip_last) {
                return list;
            }
            let (address, description) = if use_desc {
                match line.split_once(char::is_whitespace) {
                    Some((addr, desc)) => (addr, desc.trim().to_string()),
                    None => (line, String::new()),
                }
            } else {
                (line, String::new())
            };
            let (name, port) = match address.rsplit_once(':') {
                Some((host, port_text)) => match port_text.parse::<u16>() {
                    Ok(port) => (host.to_string(), Some(port)),
                    Err(_) => (address.to_string(), None),
                },
                None => (address.to_string(), None),
            };
            vec![Target { name, port, description }]
        })
        .collect()
}

fn status_text(code: u32) -> String {
    let en = match code {
        0 => "Success",
        11002 => "Destination Net Unreachable",
        11003 => "Destination Host Unreachable",
        11004 => "Destination Protocol Unreachable",
        11009 => "Packet Too Big",
        11010 => "Request Timeout",
        11013 => "TTL Expired In Transit",
        11014 => "TTL Expired In Reassemble",
        other => return fill(tr("Error {}"), &[&other]),
    };
    tr(en).to_string()
}

fn resolve(name: &str) -> Option<Ipv4Addr> {
    if let Ok(ip) = name.parse::<Ipv4Addr>() {
        return Some(ip);
    }
    (name, 0)
        .to_socket_addrs()
        .ok()?
        .find_map(|addr| match addr.ip() {
            IpAddr::V4(v4) => Some(v4),
            IpAddr::V6(_) => None,
        })
}

type Outcome = (bool, Option<f32>, Option<u8>, Option<Ipv4Addr>, String);

fn tcp_ping(ip: Ipv4Addr, port: u16, timeout_ms: u32) -> Outcome {
    let addr = SocketAddr::new(IpAddr::V4(ip), port);
    let start = Instant::now();
    match TcpStream::connect_timeout(&addr, Duration::from_millis(timeout_ms.max(1) as u64)) {
        Ok(_) => (true, Some(elapsed_ms(start)), None, Some(ip), status_text(0)),
        Err(e) if e.kind() == std::io::ErrorKind::TimedOut => {
            (false, None, None, None, status_text(11010))
        }
        Err(_) => (false, None, None, None, tr("Connection Failed").to_string()),
    }
}

fn icmp_ping(ip: Ipv4Addr, icmp: isize, timeout_ms: u32, size: u32, ip_options: Option<(u8, u8)>) -> Outcome {
    if icmp == -1 || icmp == 0 {
        return (false, None, None, None, tr("Ping Channel Failed").to_string());
    }
    let size = if size == 0 { DEFAULT_PING_SIZE } else { size.min(65_535) };
    let payload = vec![0x61u8; size as usize];
    let reply_bytes = std::mem::size_of::<IcmpEchoReply>() + size as usize + 8;
    let mut buffer = vec![0u64; reply_bytes / 8 + 1];
    let options = ip_options.map(|(ttl, flags)| IpOptionInformation {
        ttl,
        tos: 0,
        flags,
        options_size: 0,
        options_data: std::ptr::null_mut(),
    });
    let options_ptr = options
        .as_ref()
        .map_or(std::ptr::null(), |o| o as *const IpOptionInformation);
    let dest = u32::from_le_bytes(ip.octets());
    let start = Instant::now();
    // SAFETY: 응답 버퍼는 ICMP_ECHO_REPLY 크기 이상으로 잡았고 8바이트 정렬되어 있다.
    let count = unsafe {
        IcmpSendEcho(
            icmp,
            dest,
            payload.as_ptr() as *const c_void,
            size as u16,
            options_ptr,
            buffer.as_mut_ptr() as *mut c_void,
            reply_bytes as u32,
            timeout_ms,
        )
    };
    let elapsed = elapsed_ms(start);
    if count == 0 {
        let code = std::io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32;
        return (false, None, None, None, status_text(code));
    }
    // SAFETY: 위에서 응답이 돌아왔으므로 버퍼 앞부분은 ICMP_ECHO_REPLY이다.
    let reply = unsafe { &*(buffer.as_ptr() as *const IcmpEchoReply) };
    let reply_ip = Ipv4Addr::from(reply.address.to_le_bytes());
    if reply.status == 0 {
        (true, Some(elapsed), Some(reply.options.ttl), Some(reply_ip), status_text(0))
    } else {
        (false, None, None, Some(reply_ip), status_text(reply.status))
    }
}

fn do_ping(job: &Job, icmp: isize) -> PingResult {
    let at = Local::now();
    let Some(ip) = job.ip.or_else(|| resolve(&job.target.name)) else {
        return PingResult {
            host_id: job.host_id,
            ip: None,
            record: Record {
                at,
                ok: false,
                ms: None,
                ttl: None,
                reply: None,
                status: tr("Bad Host Name").to_string(),
            },
        };
    };
    let (ok, ms, ttl, reply, status) = match job.target.port {
        Some(port) => tcp_ping(ip, port, job.timeout_ms),
        None => icmp_ping(ip, icmp, job.timeout_ms, job.size, job.ip_options),
    };
    PingResult {
        host_id: job.host_id,
        ip: Some(ip),
        record: Record { at, ok, ms, ttl, reply, status },
    }
}

// 한 번의 라운드를 최대 MAX_CONCURRENT개의 스레드로 나눠 처리한다
fn run_round(jobs: Vec<Job>, tx: mpsc::Sender<PingResult>) {
    let count = jobs.len().min(MAX_CONCURRENT);
    let queue = Arc::new(Mutex::new(VecDeque::from(jobs)));
    let mut handles = Vec::new();
    for _ in 0..count {
        let queue = Arc::clone(&queue);
        let tx = tx.clone();
        handles.push(std::thread::spawn(move || {
            // SAFETY: 핑 채널은 스레드마다 한 번 열고 끝에 닫는다.
            let icmp = unsafe { IcmpCreateFile() };
            loop {
                let job = queue.lock().unwrap().pop_front();
                let Some(job) = job else { break };
                let _ = tx.send(do_ping(&job, icmp));
            }
            if icmp != -1 && icmp != 0 {
                // SAFETY: 위에서 연 핸들을 한 번만 닫는다.
                unsafe { IcmpCloseHandle(icmp) };
            }
        }));
    }
    for handle in handles {
        let _ = handle.join();
    }
}

fn setup_fonts(ctx: &egui::Context) {
    // Pretendard를 바이너리에 내장해 메뉴와 UI 전체의 기본 글꼴로 쓴다
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "pretendard".to_owned(),
        Arc::new(egui::FontData::from_static(include_bytes!(
            "../assets/fonts/Pretendard-Regular.ttf"
        ))),
    );
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        // 기본 글꼴보다 앞에 두어 Pretendard가 우선 쓰이게 한다
        fonts.families.entry(family).or_default().insert(0, "pretendard".to_owned());
    }
    // 내장 글꼴에 없는 글자는 Windows 기본 한글 글꼴로 이어 그린다
    if let Ok(bytes) = std::fs::read("C:/Windows/Fonts/malgun.ttf") {
        fonts
            .font_data
            .insert("malgun".to_owned(), Arc::new(egui::FontData::from_owned(bytes)));
        for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            fonts.families.entry(family).or_default().push("malgun".to_owned());
        }
    }
    ctx.set_fonts(fonts);
}

fn parse_version(text: &str) -> Option<(u64, u64, u64)> {
    let text = text.trim().trim_start_matches(['v', 'V']);
    let core = text.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

fn is_newer_version(remote: &str, current: &str) -> bool {
    match (parse_version(remote), parse_version(current)) {
        (Some(remote), Some(current)) => remote > current,
        _ => false,
    }
}

// Windows TLS(Schannel)를 쓰는 HTTP 에이전트
fn http_agent() -> Result<ureq::Agent, String> {
    let connector = ureq::native_tls::TlsConnector::new().map_err(|e| e.to_string())?;
    Ok(ureq::AgentBuilder::new()
        .tls_connector(Arc::new(connector))
        .build())
}

// 자동 업데이트는 실행 파일만 받는다. 설치 프로그램(.exe)을 앱으로 덮어쓰지 않도록 이름이 정확히 일치해야 한다
fn find_update_asset(assets: &[serde_json::Value]) -> Option<&serde_json::Value> {
    assets
        .iter()
        .find(|asset| asset["name"].as_str().is_some_and(|name| name.eq_ignore_ascii_case(UPDATE_ASSET)))
}

// GitHub Releases의 최신 릴리스를 확인하고 더 새 버전이 있으면 다운로드 정보를 돌려준다
fn check_update() -> Result<Option<UpdateInfo>, String> {
    let url = format!("https://api.github.com/repos/{GITHUB_REPO}/releases/latest");
    let response = http_agent()?
        .get(&url)
        .set("User-Agent", "MultiPing")
        .set("Accept", "application/vnd.github+json")
        .call();
    let response = match response {
        Ok(response) => response,
        // 릴리스가 아직 하나도 없으면 업데이트 없음으로 본다
        Err(ureq::Error::Status(404, _)) => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    let body = response.into_string().map_err(|e| e.to_string())?;
    let json: serde_json::Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    let version = json["tag_name"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .trim_start_matches(['v', 'V'])
        .to_string();
    if version.is_empty() || !is_newer_version(&version, CURRENT_VERSION) {
        return Ok(None);
    }
    let asset = json["assets"]
        .as_array()
        .and_then(|assets| find_update_asset(assets))
        .ok_or_else(|| fill(tr("release has no {} asset"), &[&UPDATE_ASSET]))?;
    let url = asset["browser_download_url"]
        .as_str()
        .ok_or_else(|| tr("release asset has no download URL").to_string())?
        .to_string();
    let notes = json["body"].as_str().unwrap_or_default().trim().to_string();
    Ok(Some(UpdateInfo { version, url, notes }))
}

fn download_update(info: &UpdateInfo, dest: &std::path::Path) -> Result<(), String> {
    let response = http_agent()?
        .get(&info.url)
        .set("User-Agent", "MultiPing")
        .call()
        .map_err(|e| e.to_string())?;
    let mut reader = response.into_reader();
    let mut file = std::fs::File::create(dest).map_err(|e| e.to_string())?;
    std::io::copy(&mut reader, &mut file).map_err(|e| e.to_string())?;
    drop(file);
    // PE 실행 파일인지 확인한다
    use std::io::Read;
    let mut head = [0u8; 2];
    std::fs::File::open(dest)
        .and_then(|mut f| f.read_exact(&mut head))
        .map_err(|e| e.to_string())?;
    if &head != b"MZ" {
        let _ = std::fs::remove_file(dest);
        return Err(tr("downloaded file is not a Windows executable").to_string());
    }
    Ok(())
}

// 현재 프로세스가 끝난 뒤 새 실행 파일로 교체하고 다시 시작하는 PowerShell 도우미를 띄운다
fn spawn_update_helper(new_exe: &std::path::Path) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let script_path = std::env::temp_dir().join(format!("multiping_update_{}.ps1", std::process::id()));
    let script = r#"param([int]$WaitPid, [string]$Target, [string]$Source)
for ($i = 0; $i -lt 200; $i++) {
    if (-not (Get-Process -Id $WaitPid -ErrorAction SilentlyContinue)) { break }
    Start-Sleep -Milliseconds 300
}
Start-Sleep -Milliseconds 300
for ($i = 0; $i -lt 30; $i++) {
    try {
        [System.IO.File]::Copy($Source, $Target, $true)
        Remove-Item -LiteralPath $Source -Force -ErrorAction SilentlyContinue
        break
    } catch {
        Start-Sleep -Milliseconds 500
    }
}
if (Test-Path -LiteralPath $Target) {
    Start-Process -FilePath $Target
}
Remove-Item -LiteralPath $MyInvocation.MyCommand.Path -Force -ErrorAction SilentlyContinue
"#;
    std::fs::write(&script_path, script).map_err(|e| e.to_string())?;
    let mut cmd = std::process::Command::new("powershell");
    cmd.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-File"])
        .arg(&script_path)
        .args(["-WaitPid", &std::process::id().to_string(), "-Target"])
        .arg(&exe)
        .arg("-Source")
        .arg(new_exe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.spawn().map_err(|e| e.to_string())?;
    Ok(())
}

impl App {
    fn new(shot_path: Option<PathBuf>) -> Self {
        let (tx, rx) = mpsc::channel();
        let (update_tx, update_rx) = mpsc::channel();
        let auto_check = shot_path.is_none();
        let list = std::fs::read_to_string(app_path(HOSTS_FILE))
            .unwrap_or_else(|_| SAMPLE_HOSTS.to_string());
        let mut app = App {
            hosts: Vec::new(),
            next_id: 1,
            show_options: true,
            list_text: list.clone(),
            applied_text: list,
            use_desc: false,
            skip_first: false,
            skip_last: true,
            start_immediately: false,
            remember_list: true,
            ping_every: true,
            interval_secs: DEFAULT_INTERVAL_SECS,
            timeout_ms: DEFAULT_TIMEOUT_MS,
            timeout_text: DEFAULT_TIMEOUT_MS.to_string(),
            ping_size: DEFAULT_PING_SIZE,
            resolve_every: false,
            use_ip_options: false,
            ttl: DEFAULT_TTL,
            dont_fragment: false,
            window_title: String::new(),
            shown_title: APP_TITLE.to_string(),
            high_res: true,
            running: false,
            last_round: None,
            tx,
            rx,
            selected: None,
            filter: Filter::All,
            message: String::new(),
            dark_mode: load_dark_mode(),
            applied_dark: None,
            update_tx,
            update_rx,
            update_busy: auto_check,
            update_info: None,
            show_update: false,
            update_message: String::new(),
            shot: shot_path.map(|path| Screenshot {
                path,
                frames: 0,
                requested: false,
                done: Arc::new(AtomicBool::new(false)),
            }),
        };
        app.rebuild_hosts();
        if app.start_immediately {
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

    fn new_host(&mut self, target: Target) -> Host {
        let id = self.next_id;
        self.next_id += 1;
        Host { id, target, ip: None, stats: Stats::default(), log: VecDeque::new(), last_ok: None }
    }

    // 목록을 다시 읽되 같은 호스트의 통계는 그대로 둔다
    fn rebuild_hosts(&mut self) {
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
        if self.selected.is_some_and(|id| !self.hosts.iter().any(|h| h.id == id)) {
            self.selected = None;
        }
    }

    // Start 를 누르면 목록을 적용하고, 켜져 있으면 파일로 저장한다
    fn apply_list(&mut self) {
        self.applied_text = self.list_text.clone();
        self.rebuild_hosts();
        if self.remember_list {
            self.message = match std::fs::write(app_path(HOSTS_FILE), &self.applied_text) {
                Ok(_) => fill(tr("{} host(s) applied and saved"), &[&self.hosts.len()]),
                Err(e) => fill(tr("Could not save the list: {}"), &[&e]),
            };
        } else {
            self.message = fill(tr("{} host(s) applied"), &[&self.hosts.len()]);
        }
    }

    fn reset_stats(&mut self) {
        for host in &mut self.hosts {
            host.stats = Stats::default();
            host.log.clear();
            host.last_ok = None;
        }
        self.message = tr("Statistics reset").to_string();
    }

    fn start_round(&mut self) {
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
        std::thread::spawn(move || run_round(jobs, tx));
    }

    fn drain_results(&mut self) {
        while let Ok(result) = self.rx.try_recv() {
            if let Some(host) = self.hosts.iter_mut().find(|h| h.id == result.host_id) {
                if result.ip.is_some() {
                    host.ip = result.ip;
                }
                host.stats.add(&result.record);
                host.last_ok = Some(result.record.ok);
                host.log.push_back(result.record);
                while host.log.len() > MAX_LOG_PER_HOST {
                    host.log.pop_front();
                }
            }
        }
    }

    fn save_csv(&mut self) {
        let path = app_path(&format!("pinginfo_export_{}.csv", Local::now().format("%Y%m%d%H%M%S")));
        let mut out = String::from("\u{feff}");
        out.push_str(&HOST_HEADERS.map(tr).join(","));
        out.push('\n');
        for h in &self.hosts {
            let s = &h.stats;
            let row = [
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
                csv_field(&opt_ms(s.last_ms, self.high_res)),
                csv_field(&s.last_ttl.map(|t| t.to_string()).unwrap_or_default()),
                csv_field(&s.average_ms().map(|v| fmt_ms(v, self.high_res)).unwrap_or_default()),
                csv_field(&opt_ms(s.min_ms, self.high_res)),
                csv_field(&opt_ms(s.max_ms, self.high_res)),
                csv_field(&h.target.description),
            ];
            out.push_str(&row.join(","));
            out.push('\n');
        }
        self.message = match std::fs::write(&path, out) {
            Ok(_) => fill(tr("Saved {}"), &[&path.display()]),
            Err(e) => fill(tr("Could not save CSV: {}"), &[&e]),
        };
    }

    fn dialog(&mut self, ctx: &egui::Context) {
        let mut action: Option<DialogAction> = None;
        let mut open = self.show_options;
        egui::Window::new(tr("Ping Options"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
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
                        if let Ok(v) = self.timeout_text.trim().parse::<u32>() {
                            self.timeout_ms = v.clamp(1, 60_000);
                        }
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
                self.show_options = false;
                self.running = true;
                self.last_round = None;
            }
            Some(DialogAction::Cancel) => {
                self.list_text = self.applied_text.clone();
                self.show_options = false;
            }
            None => {}
        }
    }

    fn check_updates(&mut self) {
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

    fn start_update_download(&mut self) {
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
            let dest = std::env::temp_dir().join(format!("MultiPing-{}.update.exe", info.version));
            let result = download_update(&info, &dest).map(|_| dest);
            let _ = tx.send(UpdateEvent::Downloaded { result });
        });
    }

    fn poll_updates(&mut self, ctx: &egui::Context) {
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

    fn update_dialog(&mut self, ctx: &egui::Context) {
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
                save_dark_mode(self.dark_mode);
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

        // 핑 라운드 시작 (간격마다, 또는 한 번만)
        if self.running {
            let interval = Duration::from_secs(self.interval_secs as u64);
            match self.last_round {
                None => {
                    self.last_round = Some(Instant::now());
                    self.start_round();
                }
                Some(t) if self.ping_every && t.elapsed() >= interval => {
                    self.last_round = Some(Instant::now());
                    self.start_round();
                }
                _ => {}
            }
            if !self.ping_every {
                self.running = false;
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
                    ui.checkbox(&mut self.high_res, tr("High Resolution Ping Time"));
                    ui.checkbox(&mut self.dark_mode, tr("Dark Mode"));
                });
                ui.menu_button(tr("Options"), |ui| {
                    if ui.button(tr("Ping Options")).clicked() {
                        self.show_options = true;
                        ui.close();
                    }
                    if ui.button(tr("Start Pinging")).clicked() {
                        self.running = true;
                        self.last_round = None;
                        ui.close();
                    }
                    if ui.button(tr("Stop Pinging")).clicked() {
                        self.running = false;
                        ui.close();
                    }
                });
                ui.menu_button(tr("Help"), |ui| {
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
                if ui.button(tr("Ping Options")).clicked() {
                    self.show_options = true;
                }
                if ui.button(tr("Start Pinging")).clicked() {
                    self.running = true;
                    self.last_round = None;
                }
                if ui.button(tr("Stop Pinging")).clicked() {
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
                if ui.selectable_label(self.dark_mode, tr("Dark Mode")).clicked() {
                    self.dark_mode = !self.dark_mode;
                }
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
            let Some(host) = self.hosts.iter().find(|h| h.id == id) else {
                return;
            };
            ui.label(fill(
                tr("{}: {} pings logged, showing the latest {}"),
                &[&host.target.name, &host.log.len(), &SHOW_LOG_ROWS.min(host.log.len())],
            ));
            egui::ScrollArea::vertical().show(ui, |ui| {
                egui::Grid::new("log_grid").striped(true).num_columns(5).show(ui, |ui| {
                    for title in ["Sent On", "Reply IP Address", "Ping Time", "Ping TTL", "Ping Status"] {
                        ui.strong(tr(title));
                    }
                    ui.end_row();
                    for r in host.log.iter().rev().take(SHOW_LOG_ROWS) {
                        ui.label(r.at.format("%Y-%m-%d %H:%M:%S").to_string());
                        ui.label(r.reply.map(|i| i.to_string()).unwrap_or_default());
                        ui.label(opt_ms(r.ms, self.high_res));
                        ui.label(r.ttl.map(|t| t.to_string()).unwrap_or_default());
                        ui.label(&r.status);
                        ui.end_row();
                    }
                });
            });
        });

        egui::CentralPanel::default().show(ui, |ui| {
            let mut clicked: Option<u64> = None;
            egui::ScrollArea::both().show(ui, |ui| {
                egui::Grid::new("host_grid").striped(true).num_columns(HOST_HEADERS.len()).show(ui, |ui| {
                    for title in HOST_HEADERS {
                        ui.strong(tr(title));
                    }
                    ui.end_row();
                    for h in self.hosts.iter().filter(|h| self.filter.allows(h.last_ok)) {
                        let s = &h.stats;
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
                        ui.label(h.ip.map(|i| i.to_string()).unwrap_or_default());
                        ui.label(s.last_reply.map(|i| i.to_string()).unwrap_or_default());
                        ui.label(s.succeed.to_string());
                        ui.label(s.failed.to_string());
                        ui.label(s.shown_streak.to_string());
                        ui.label(s.max_streak.to_string());
                        ui.label(s.percent_failed());
                        ui.label(s.sent.to_string());
                        ui.label(&s.last_status);
                        ui.label(opt_ms(s.last_ms, self.high_res));
                        ui.label(s.last_ttl.map(|t| t.to_string()).unwrap_or_default());
                        ui.label(s.average_ms().map(|v| fmt_ms(v, self.high_res)).unwrap_or_default());
                        ui.label(opt_ms(s.min_ms, self.high_res));
                        ui.label(opt_ms(s.max_ms, self.high_res));
                        ui.label(&h.target.description);
                        ui.label(fmt_time(s.last_succeed_on));
                        ui.label(fmt_time(s.last_failed_on));
                        ui.end_row();
                    }
                });
            });
            if let Some(id) = clicked {
                self.selected = Some(id);
            }
        });

        if self.show_options {
            self.dialog(&ctx);
        }
        self.update_dialog(&ctx);
    }
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    let shot_path = args
        .iter()
        .position(|a| a == "--screenshot")
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from);

    let mut viewport = egui::ViewportBuilder::default()
        .with_title(APP_TITLE)
        .with_inner_size([1200.0, 700.0]);
    if shot_path.is_some() {
        // 사진 찍기 모드: 포커스를 빼앗지 않고 다른 창 뒤에서도 그린다
        viewport = viewport.with_active(false);
        #[cfg(windows)]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        APP_TITLE,
        options,
        Box::new(move |cc| {
            cc.egui_ctx.set_visuals(if load_dark_mode() {
                egui::Visuals::dark()
            } else {
                egui::Visuals::light()
            });
            setup_fonts(&cc.egui_ctx);
            Ok(Box::new(App::new(shot_path)))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hosts_with_port_and_description() {
        let targets = parse_targets("# 주석\n8.8.8.8 DNS\nexample.com:443 웹\n\n", true, false, false);
        assert_eq!(targets.len(), 2);
        assert_eq!(targets[0].name, "8.8.8.8");
        assert_eq!(targets[0].port, None);
        assert_eq!(targets[0].description, "DNS");
        assert_eq!(targets[1].name, "example.com");
        assert_eq!(targets[1].port, Some(443));
    }

    #[test]
    fn description_is_ignored_when_format_is_off() {
        let targets = parse_targets("example.com:443\n# 주석\n", false, false, false);
        assert_eq!(targets.len(), 1);
        assert_eq!(targets[0].name, "example.com");
        assert_eq!(targets[0].port, Some(443));
        assert_eq!(targets[0].description, "");
    }

    #[test]
    fn cidr_expands_and_skips_network_and_broadcast() {
        let all = parse_targets("192.168.0.0/30", false, false, false);
        assert_eq!(all.len(), 4);
        assert_eq!(all[0].name, "192.168.0.0");
        let trimmed = parse_targets("192.168.0.0/30", false, true, true);
        assert_eq!(trimmed.len(), 2);
        assert_eq!(trimmed[0].name, "192.168.0.1");
        assert_eq!(trimmed[1].name, "192.168.0.2");
    }

    #[test]
    fn percent_and_average_follow_original_rules() {
        let mut s = Stats::default();
        let at = Local::now();
        let ok = |ms: f32| Record { at, ok: true, ms: Some(ms), ttl: Some(64), reply: None, status: String::new() };
        let bad = Record { at, ok: false, ms: None, ttl: None, reply: None, status: String::new() };
        s.add(&ok(10.0));
        s.add(&ok(30.0));
        s.add(&bad);
        assert_eq!(s.percent_failed(), "33.33%");
        assert_eq!(s.average_ms(), Some(20.0));
        assert_eq!(s.max_streak, 1);
        assert_eq!(Stats::default().percent_failed(), "");
    }

    #[test]
    fn icmp_loopback_answers() {
        // SAFETY: 테스트에서 핑 핸들을 열고 바로 닫는다.
        let icmp = unsafe { IcmpCreateFile() };
        let (ok, ms, _, _, status) = icmp_ping(Ipv4Addr::LOCALHOST, icmp, 1000, 32, None);
        unsafe { IcmpCloseHandle(icmp) };
        assert!(ok, "loopback ping failed: {status}");
        assert!(ms.is_some());
    }

    #[test]
    fn version_comparison_handles_v_prefix_and_missing_parts() {
        assert!(is_newer_version("v0.1.2", "0.1.1"));
        assert!(is_newer_version("0.2", "0.1.9"));
        assert!(is_newer_version("1.0.0", "0.9.9"));
        assert!(!is_newer_version("v0.1.0", "0.1.0"));
        assert!(!is_newer_version("0.1.0", "0.1.1"));
        assert!(!is_newer_version("not-a-version", "0.1.0"));
        assert_eq!(parse_version("v1.2.3-rc1"), Some((1, 2, 3)));
    }

    #[test]
    fn update_asset_never_selects_the_installer() {
        let assets = vec![
            serde_json::json!({"name": "MultiPingSetup-v0.1.4.exe"}),
            serde_json::json!({"name": "Pretendard-LICENSE.txt"}),
            serde_json::json!({"name": "MultiPing.exe"}),
        ];
        assert_eq!(find_update_asset(&assets).unwrap()["name"], "MultiPing.exe");
        let without_app = &assets[..2];
        assert!(find_update_asset(without_app).is_none());
    }

    #[test]
    fn host_status_colors_are_blue_red_and_none() {
        assert_eq!(host_status_color(Some(true)), Some(egui::Color32::from_rgb(0x1E, 0x88, 0xE5)));
        assert_eq!(host_status_color(Some(false)), Some(egui::Color32::from_rgb(0xE5, 0x39, 0x35)));
        assert_eq!(host_status_color(None), None);
    }

    #[test]
    fn korean_table_covers_every_header_and_keeps_placeholders() {
        for h in HOST_HEADERS {
            assert!(korean(h).is_some(), "번역 없음: {h}");
        }
        for en in ["{} | {} item(s) | {}", "MultiPing v{} is available (current: v{}).", "Error {}"] {
            assert_eq!(korean(en).unwrap().matches("{}").count(), en.matches("{}").count());
        }
        assert_eq!(korean("no such text"), None);
    }

    #[test]
    fn fill_replaces_placeholders_in_order() {
        assert_eq!(fill("{} | 항목 {}개 | {}", &[&"핑 중", &3, &""]), "핑 중 | 항목 3개 | ");
        assert_eq!(fill("no slots", &[&1]), "no slots");
    }
}
