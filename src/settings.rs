// 실행 파일 옆 설정 파일과 호스트 목록 파일을 읽고 쓰는 모듈
use crate::*;

pub(crate) fn app_path(name: &str) -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(name)))
        .unwrap_or_else(|| PathBuf::from(name))
}

pub(crate) fn load_dark_mode() -> bool {
    std::fs::read_to_string(app_path(SETTINGS_FILE))
        .map(|text| text.trim() == "dark")
        .unwrap_or(false)
}

pub(crate) fn save_dark_mode(dark: bool) {
    let _ = std::fs::write(app_path(SETTINGS_FILE), if dark { "dark\n" } else { "light\n" });
}
