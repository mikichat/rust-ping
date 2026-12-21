// Windows 표시 언어에 맞춰 화면 문자열을 한글/영문으로 바꾸는 번역 모듈
use crate::*;

#[link(name = "kernel32")]
unsafe extern "system" {
    pub(crate) fn GetUserDefaultUILanguage() -> u16;
}

// 화면 언어: Windows 표시 언어가 한국어면 한글, 그 외는 영문.
// 환경 변수 MULTIPING_LANG=ko 또는 en으로 강제할 수 있다 (확인용).
pub(crate) fn is_korean() -> bool {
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
pub(crate) fn tr(en: &str) -> &str {
    if is_korean() { korean(en).unwrap_or(en) } else { en }
}

// 템플릿의 `{}` 자리를 순서대로 채운다 (번역된 문장은 format!에 쓸 수 없어서).
pub(crate) fn fill(template: &str, args: &[&dyn std::fmt::Display]) -> String {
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

pub(crate) fn korean(en: &str) -> Option<&'static str> {
    Some(match en {
        // 메뉴와 도구줄
        "File" => "파일",
        "Save Pings to CSV" => "핑 결과를 CSV로 저장",
        "Exit" => "끝내기",
        "Edit" => "편집",
        "Reset" => "초기화",
        "View" => "보기",
        "Original Order" => "원래 순서",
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
        "User Guide" => "사용 안내",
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
        "Favorites:" => "즐겨찾기:",
        "Favorites" => "즐겨찾기",
        "(none)" => "(없음)",
        "Select..." => "선택...",
        "Name" => "이름",
        "Add to Favorites" => "즐겨찾기에 추가",
        "Update Favorite" => "즐겨찾기 갱신",
        "Delete" => "삭제",
        "Add Current List to Favorites..." => "현재 목록을 즐겨찾기에 추가...",
        "Added favorite '{}'" => "즐겨찾기 '{}' 추가함",
        "Updated favorite '{}'" => "즐겨찾기 '{}' 갱신함",
        "Deleted favorite '{}'" => "즐겨찾기 '{}' 삭제함",
        "Loaded favorite '{}' ({} host(s))" => "즐겨찾기 '{}' 불러옴 (호스트 {}개)",
        "Could not save favorites: {}" => "즐겨찾기를 저장하지 못했습니다: {}",
        "Could not read the favorites file: {}" => "즐겨찾기 파일을 읽지 못했습니다: {}",
        "Favorites file could not be read, so favorites were not saved" => {
            "즐겨찾기 파일을 읽지 못해 즐겨찾기를 저장하지 않았습니다"
        }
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
        "{}: {} pings logged" => "{}: 핑 {}건 기록",
        "Save Selected Host Log to CSV" => "선택한 호스트 기록을 CSV로 저장",
        "Could not save settings: {}" => "설정을 저장하지 못했습니다: {}",
        "Could not read the hosts file: {}" => "호스트 파일을 읽지 못했습니다: {}",
        "Hosts file could not be read, so the list was not saved" => "호스트 파일을 읽지 못해 목록을 저장하지 않았습니다",
        "1~60000 ms" => "1~60000 ms 범위",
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
        "release checksum file is not a valid SHA-256 digest" => "릴리스 체크섬 파일이 올바른 SHA-256 값이 아닙니다",
        "downloaded file failed SHA-256 verification" => "받은 파일이 SHA-256 검증에 실패했습니다",
        // 사용 안내 창 (USER_GUIDE의 섹션 제목과 설명 줄)
        "📡 Add hosts" => "📡 호스트 추가",
        "Go to Options > Ping Options and type one address per line." => {
            "옵션 > 핑 옵션으로 가서 한 줄에 주소를 하나씩 입력합니다."
        }
        "host:port (for example server.com:443) checks a TCP connection instead of a ping." => {
            "host:port 형식(예: server.com:443)은 핑 대신 TCP 연결을 확인합니다."
        }
        "A range such as 192.168.0.0/24 adds every address in it." => {
            "192.168.0.0/24처럼 범위를 쓰면 그 안의 모든 주소를 추가합니다."
        }
        "Turn on 'Use IP-Host Description format' to add a description after an address, like 192.168.0.1 Router." => {
            "'IP-호스트 설명 형식 사용'을 켜면 주소 뒤에 띄어쓰기하고 설명을 쓸 수 있습니다 (예: 192.168.0.1 공유기)."
        }
        "▶ Start and stop" => "▶ 시작과 중지",
        "Use Start Pinging and Stop Pinging on the toolbar to begin or end." => {
            "도구줄의 핑 시작과 핑 중지로 시작하거나 멈춥니다."
        }
        "Turn on 'Ping again every...' in Ping Options to repeat pings every N seconds." => {
            "핑 옵션에서 '다시 핑하는 간격...'을 켜면 N초마다 다시 핑합니다."
        }
        "Ping Timeout and Ping Size set how long to wait for a reply and the size of each ping." => {
            "핑 제한 시간과 핑 크기는 응답을 기다리는 시간과 핑 한 번의 크기를 정합니다."
        }
        "📊 Read the table" => "📊 표 읽는 법",
        "A blue dot means the last ping succeeded. A red dot means it failed." => {
            "파란 점은 마지막 핑이 성공했다는 뜻이고, 빨간 점은 실패했다는 뜻입니다."
        }
        "Click a column title to sort. Click it again to reverse the order. View > Original Order restores it." => {
            "열 제목을 누르면 정렬하고, 다시 누르면 역순으로 정렬합니다. 보기 > 원래 순서로 되돌릴 수 있습니다."
        }
        "Click a host name to see its ping log at the bottom." => {
            "호스트 이름을 누르면 아래쪽에 그 호스트의 핑 기록이 나옵니다."
        }
        "Use the filter in the toolbar to show only failed or only succeeded hosts." => {
            "도구줄의 필터로 실패한 호스트나 성공한 호스트만 볼 수 있습니다."
        }
        "💾 Save results" => "💾 결과 저장",
        "File > Save Pings to CSV saves a summary of all hosts." => {
            "파일 > 핑 결과를 CSV로 저장하면 모든 호스트의 요약을 저장합니다."
        }
        "File > Save Selected Host Log to CSV saves the log of the host you selected." => {
            "파일 > 선택한 호스트 기록을 CSV로 저장하면 선택한 호스트의 기록을 저장합니다."
        }
        "Saved files are placed in the same folder as the program." => {
            "저장한 파일은 프로그램과 같은 폴더에 만들어집니다."
        }
        "⭐ Favorites" => "⭐ 즐겨찾기",
        "In Ping Options, type a name next to Favorites and press Add to Favorites to save the current list." => {
            "핑 옵션 창의 즐겨찾기 옆에 이름을 쓰고 '즐겨찾기에 추가'를 누르면 지금 목록이 저장됩니다."
        }
        "Pick a saved name from the list to load it, or press Delete to remove it." => {
            "저장한 이름을 목록에서 고르면 불러오고, '삭제'를 누르면 지웁니다."
        }
        "The Favorites menu loads a saved list and starts pinging right away." => {
            "즐겨찾기 메뉴에서 고르면 저장한 목록을 바로 적용해 핑을 시작합니다."
        }
        "⚙ Settings and language" => "⚙ 설정과 언어",
        "Ping Options and Dark Mode are remembered for next time." => {
            "핑 옵션과 다크 모드는 다음 실행 때도 기억합니다."
        }
        "Turn on 'Start pinging immediately without displaying this dialog-box' to skip this window next time." => {
            "'이 창을 띄우지 않고 바로 핑 시작'을 켜면 다음 실행부터 이 창 없이 바로 시작합니다."
        }
        "The language follows the Windows display language (Korean or English)." => {
            "화면 언어는 Windows 표시 언어를 따릅니다 (한국어 또는 영어)."
        }
        "⬆ Updates" => "⬆ 업데이트",
        "Help > Check for Updates... looks for a newer version." => {
            "도움말 > 업데이트 확인...에서 더 새로운 버전이 있는지 확인합니다."
        }
        "Update and Restart downloads it, checks its SHA-256 value, and installs it silently." => {
            "'업데이트 후 다시 시작'을 누르면 내려받아 SHA-256 값을 검사한 뒤 조용히 설치합니다."
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_user_guide_line_has_a_korean_entry() {
        assert!(korean("User Guide").is_some());
        for &(heading, lines) in USER_GUIDE {
            assert!(korean(heading).is_some(), "번역 없음: {heading}");
            for &line in lines {
                assert!(korean(line).is_some(), "번역 없음: {line}");
            }
        }
    }
}
