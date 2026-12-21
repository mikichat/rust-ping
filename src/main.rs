// 여러 호스트를 주기적으로 핑하고 통계 표와 상세 로그를 보여주는 데스크톱 핑 모니터
// 릴리스 빌드는 콘솔 창 없이 실행한다 (디버그 빌드는 eprintln 출력을 보려고 콘솔 유지)
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod favorites;
mod i18n;
mod net;
mod settings;
mod stats;
mod targets;
mod update;
pub(crate) use app::*;
pub(crate) use favorites::*;
pub(crate) use i18n::*;
pub(crate) use net::*;
pub(crate) use settings::*;
pub(crate) use stats::*;
pub(crate) use targets::*;
pub(crate) use update::*;

pub(crate) use chrono::{DateTime, Local};
pub(crate) use eframe::egui;
pub(crate) use std::collections::VecDeque;
pub(crate) use std::ffi::c_void;
pub(crate) use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream, ToSocketAddrs};
pub(crate) use std::path::PathBuf;
pub(crate) use std::sync::atomic::{AtomicBool, Ordering};
pub(crate) use std::sync::{mpsc, Arc, Mutex, OnceLock};
pub(crate) use std::time::{Duration, Instant};

// 원본 기본값 (MECHANICS.md 참고)
pub(crate) const DEFAULT_INTERVAL_SECS: u32 = 30;
pub(crate) const DEFAULT_TIMEOUT_MS: u32 = 1000;
pub(crate) const DEFAULT_PING_SIZE: u32 = 32;
pub(crate) const DEFAULT_TTL: u32 = 64;
pub(crate) const MAX_CONCURRENT: usize = 100;
pub(crate) const APP_TITLE: &str = "MultiPing";
pub(crate) const GITHUB_REPO: &str = "mikichat/rust-ping";
pub(crate) const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

pub(crate) const HOSTS_FILE: &str = "pinginfo_hosts.txt";
pub(crate) const SETTINGS_FILE: &str = "pinginfo_settings.txt";
pub(crate) const FAVORITES_FILE: &str = "pinginfo_favorites.json";
pub(crate) const SAMPLE_HOSTS: &str = "8.8.8.8\n1.1.1.1\n";

pub(crate) const HOST_HEADERS: [&str; 18] = [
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
    // 창 제목줄과 작업 표시줄 아이콘 (exe 파일 아이콘은 build.rs가 넣는다)
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon/multiping.png")) {
        viewport = viewport.with_icon(icon);
    }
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
    fn update_asset_selects_only_the_matching_installer() {
        let assets = vec![
            serde_json::json!({"name": "MultiPingSetup-v0.1.9.exe"}),
            serde_json::json!({"name": "MultiPingSetup-v0.2.0.exe.sha256"}),
            serde_json::json!({"name": "Pretendard-LICENSE.txt"}),
            serde_json::json!({"name": "MultiPingSetup-v0.2.0.exe"}),
        ];
        assert_eq!(find_update_asset(&assets, "0.2.0").unwrap()["name"], "MultiPingSetup-v0.2.0.exe");
        assert!(find_update_asset(&assets[..3], "0.2.0").is_none());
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
