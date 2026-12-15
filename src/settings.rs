// 실행 파일 옆 설정 파일을 읽고 쓰는 모듈 (핑 옵션과 화면 설정, key=value 한 줄씩)
use crate::*;
use std::str::FromStr;

pub(crate) fn app_path(name: &str) -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(name)))
        .unwrap_or_else(|| PathBuf::from(name))
}

// 저장하는 설정 전체: 핑 옵션, 다크 모드, 고해상도 표시
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Settings {
    pub(crate) use_desc: bool,
    pub(crate) skip_first: bool,
    pub(crate) skip_last: bool,
    pub(crate) start_immediately: bool,
    pub(crate) remember_list: bool,
    pub(crate) ping_every: bool,
    pub(crate) interval_secs: u32,
    pub(crate) timeout_ms: u32,
    pub(crate) ping_size: u32,
    pub(crate) resolve_every: bool,
    pub(crate) use_ip_options: bool,
    pub(crate) ttl: u32,
    pub(crate) dont_fragment: bool,
    pub(crate) window_title: String,
    pub(crate) dark_mode: bool,
    pub(crate) high_res: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            use_desc: false,
            skip_first: false,
            skip_last: true,
            start_immediately: false,
            remember_list: true,
            ping_every: true,
            interval_secs: DEFAULT_INTERVAL_SECS,
            timeout_ms: DEFAULT_TIMEOUT_MS,
            ping_size: DEFAULT_PING_SIZE,
            resolve_every: false,
            use_ip_options: false,
            ttl: DEFAULT_TTL,
            dont_fragment: false,
            window_title: String::new(),
            dark_mode: false,
            high_res: true,
        }
    }
}

// 설정 텍스트를 읽는다. 예전 형식(dark 또는 light 한 단어)도 다크 모드로 받는다.
// 모르는 키와 잘못된 값은 무시하고 기본값을 쓴다.
pub(crate) fn parse_settings(text: &str) -> Settings {
    let mut s = Settings::default();
    for line in text.trim_start_matches('\u{feff}').lines() {
        match line.trim() {
            "dark" => s.dark_mode = true,
            "light" => s.dark_mode = false,
            _ => {
                if let Some((key, value)) = line.split_once('=') {
                    apply_setting(&mut s, key.trim(), value);
                }
            }
        }
    }
    s
}

fn apply_setting(s: &mut Settings, key: &str, value: &str) {
    let v = value.trim();
    match key {
        "use_desc" => assign(&mut s.use_desc, v),
        "skip_first" => assign(&mut s.skip_first, v),
        "skip_last" => assign(&mut s.skip_last, v),
        "start_immediately" => assign(&mut s.start_immediately, v),
        "remember_list" => assign(&mut s.remember_list, v),
        "ping_every" => assign(&mut s.ping_every, v),
        "interval_secs" => assign_in(&mut s.interval_secs, v, 1, 86_400),
        "timeout_ms" => assign_in(&mut s.timeout_ms, v, 1, 60_000),
        "ping_size" => assign_in(&mut s.ping_size, v, 0, 65_535),
        "resolve_every" => assign(&mut s.resolve_every, v),
        "use_ip_options" => assign(&mut s.use_ip_options, v),
        "ttl" => assign_in(&mut s.ttl, v, 1, 255),
        "dont_fragment" => assign(&mut s.dont_fragment, v),
        // 창 제목은 앞뒤 공백까지 그대로 둔다
        "window_title" => s.window_title = value.to_string(),
        "dark_mode" => assign(&mut s.dark_mode, v),
        "high_res" => assign(&mut s.high_res, v),
        _ => {}
    }
}

fn assign<T: FromStr>(slot: &mut T, value: &str) {
    if let Ok(v) = value.parse() {
        *slot = v;
    }
}

fn assign_in<T: FromStr + PartialOrd>(slot: &mut T, value: &str, lo: T, hi: T) {
    if let Ok(v) = value.parse::<T>() {
        if (lo..=hi).contains(&v) {
            *slot = v;
        }
    }
}

// 설정을 key=value 한 줄씩 적는다. 창 제목의 줄바꿈은 공백으로 바꾼다
pub(crate) fn serialize_settings(s: &Settings) -> String {
    let Settings {
        use_desc,
        skip_first,
        skip_last,
        start_immediately,
        remember_list,
        ping_every,
        interval_secs,
        timeout_ms,
        ping_size,
        resolve_every,
        use_ip_options,
        ttl,
        dont_fragment,
        window_title,
        dark_mode,
        high_res,
    } = s;
    let window_title = window_title.replace(['\r', '\n'], " ");
    format!(
        "use_desc={use_desc}\nskip_first={skip_first}\nskip_last={skip_last}\n\
         start_immediately={start_immediately}\nremember_list={remember_list}\n\
         ping_every={ping_every}\ninterval_secs={interval_secs}\ntimeout_ms={timeout_ms}\n\
         ping_size={ping_size}\nresolve_every={resolve_every}\nuse_ip_options={use_ip_options}\n\
         ttl={ttl}\ndont_fragment={dont_fragment}\nwindow_title={window_title}\n\
         dark_mode={dark_mode}\nhigh_res={high_res}\n"
    )
}

pub(crate) fn load_settings() -> Settings {
    std::fs::read_to_string(app_path(SETTINGS_FILE))
        .map(|text| parse_settings(&text))
        .unwrap_or_default()
}

pub(crate) fn save_settings(s: &Settings) -> std::io::Result<()> {
    std::fs::write(app_path(SETTINGS_FILE), serialize_settings(s))
}

pub(crate) fn load_dark_mode() -> bool {
    load_settings().dark_mode
}

#[cfg(test)]
mod tests {
    use super::*;

    fn custom_settings() -> Settings {
        Settings {
            use_desc: true,
            skip_first: true,
            skip_last: false,
            start_immediately: true,
            remember_list: false,
            ping_every: false,
            interval_secs: 45,
            timeout_ms: 2500,
            ping_size: 1200,
            resolve_every: true,
            use_ip_options: true,
            ttl: 128,
            dont_fragment: true,
            window_title: "Office = HQ".to_string(),
            dark_mode: true,
            high_res: false,
        }
    }

    #[test]
    fn settings_round_trip_keeps_every_field() {
        let s = custom_settings();
        assert_eq!(parse_settings(&serialize_settings(&s)), s);
        assert_eq!(parse_settings(&serialize_settings(&Settings::default())), Settings::default());
    }

    #[test]
    fn legacy_dark_and_light_words_still_load() {
        assert!(parse_settings("dark\n").dark_mode);
        assert!(!parse_settings("light\n").dark_mode);
        assert!(parse_settings("\u{feff}dark").dark_mode);
        assert_eq!(parse_settings("dark\r\n"), Settings { dark_mode: true, ..Settings::default() });
        assert!(!parse_settings("").dark_mode);
    }

    #[test]
    fn bad_or_unknown_values_fall_back_to_defaults() {
        let s = parse_settings("interval_secs=0\ntimeout_ms=abc\nttl=300\nunknown=1\n");
        assert_eq!(s, Settings::default());
    }

    #[test]
    fn window_title_newlines_are_flattened() {
        let s = Settings { window_title: "a\nb".to_string(), ..Settings::default() };
        assert_eq!(parse_settings(&serialize_settings(&s)).window_title, "a b");
    }
}
