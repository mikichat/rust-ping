// GitHub Releases에서 새 버전 설치 프로그램을 확인·검증하고 조용히 설치하는 자동 업데이트 모듈
use crate::*;
use sha2::{Digest, Sha256};

#[derive(Clone)]
pub(crate) struct UpdateInfo {
    pub(crate) version: String,
    pub(crate) url: String,
    pub(crate) sha256_url: String,
    pub(crate) notes: String,
}

pub(crate) enum UpdateEvent {
    UpToDate { manual: bool },
    Available { info: UpdateInfo },
    Error { message: String, manual: bool },
    Downloaded { result: Result<PathBuf, String> },
}

pub(crate) fn parse_version(text: &str) -> Option<(u64, u64, u64)> {
    let text = text.trim().trim_start_matches(['v', 'V']);
    let core = text.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

pub(crate) fn is_newer_version(remote: &str, current: &str) -> bool {
    match (parse_version(remote), parse_version(current)) {
        (Some(remote), Some(current)) => remote > current,
        _ => false,
    }
}

// Windows TLS(Schannel)를 쓰는 HTTP 에이전트
// 연결 10초, 읽기·쓰기 30초 제한을 둬서 멈춘 응답이 업데이트를 영원히 붙잡지 않게 한다
pub(crate) fn http_agent() -> Result<ureq::Agent, String> {
    let connector = ureq::native_tls::TlsConnector::new().map_err(|e| e.to_string())?;
    Ok(ureq::AgentBuilder::new()
        .tls_connector(Arc::new(connector))
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(30))
        .timeout_write(Duration::from_secs(30))
        .build())
}

// 릴리스에 올라가는 설치 프로그램 이름 (release.yml의 MultiPingSetup-v<버전>.exe와 같아야 한다)
pub(crate) fn installer_asset_name(version: &str) -> String {
    format!("MultiPingSetup-v{version}.exe")
}

// 설치 프로그램 옆에 올라가는 SHA-256 체크섬 자산 이름
pub(crate) fn checksum_asset_name(version: &str) -> String {
    format!("{}.sha256", installer_asset_name(version))
}

// 해당 버전의 설치 프로그램 자산만 고른다. 이름이 정확히 일치해야 한다
pub(crate) fn find_update_asset<'a>(assets: &'a [serde_json::Value], version: &str) -> Option<&'a serde_json::Value> {
    find_asset_named(assets, &installer_asset_name(version))
}

fn find_asset_named<'a>(assets: &'a [serde_json::Value], name: &str) -> Option<&'a serde_json::Value> {
    assets
        .iter()
        .find(|asset| asset["name"].as_str().is_some_and(|asset_name| asset_name.eq_ignore_ascii_case(name)))
}

// 체크섬 파일 내용(예: "<hex>  MultiPing.exe\n")의 첫 토큰을 소문자 SHA-256 16진수 64자로 꺼낸다
fn parse_checksum_text(text: &str) -> Option<String> {
    let token = text.split_whitespace().next()?;
    let valid = token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit());
    valid.then(|| token.to_ascii_lowercase())
}

// 바이트의 SHA-256을 소문자 16진수 문자열로 만든다
fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

// 바이트의 SHA-256이 기대한 16진수 값과 대소문자를 무시하고 같은지 본다
fn sha256_matches(bytes: &[u8], expected_hex: &str) -> bool {
    sha256_hex(bytes).eq_ignore_ascii_case(expected_hex)
}

// GitHub Releases의 최신 릴리스를 확인하고 더 새 버전이 있으면 다운로드 정보를 돌려준다
pub(crate) fn check_update() -> Result<Option<UpdateInfo>, String> {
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
    let installer_name = installer_asset_name(&version);
    let asset = json["assets"]
        .as_array()
        .and_then(|assets| find_update_asset(assets, &version))
        .ok_or_else(|| fill(tr("release has no {} asset"), &[&installer_name]))?;
    let url = asset["browser_download_url"]
        .as_str()
        .ok_or_else(|| tr("release asset has no download URL").to_string())?
        .to_string();
    // 체크섬이 없는 릴리스는 내용을 검증할 수 없으므로 업데이트를 제공하지 않는다
    let checksum_name = checksum_asset_name(&version);
    let checksum_asset = json["assets"]
        .as_array()
        .and_then(|assets| find_asset_named(assets, &checksum_name))
        .ok_or_else(|| fill(tr("release has no {} asset"), &[&checksum_name]))?;
    let sha256_url = checksum_asset["browser_download_url"]
        .as_str()
        .ok_or_else(|| tr("release asset has no download URL").to_string())?
        .to_string();
    let notes = json["body"].as_str().unwrap_or_default().trim().to_string();
    Ok(Some(UpdateInfo { version, url, sha256_url, notes }))
}

pub(crate) fn download_update(info: &UpdateInfo, dest: &std::path::Path) -> Result<(), String> {
    let agent = http_agent()?;
    // 설치 프로그램을 받기 전에 기대 체크섬을 먼저 받는다
    let checksum_text = agent
        .get(&info.sha256_url)
        .set("User-Agent", "MultiPing")
        .call()
        .map_err(|e| e.to_string())?
        .into_string()
        .map_err(|e| e.to_string())?;
    let expected = parse_checksum_text(&checksum_text)
        .ok_or_else(|| tr("release checksum file is not a valid SHA-256 digest").to_string())?;
    let response = agent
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
    // 릴리스 체크섬과 같은지 확인한다. 다르면 실행하지 않도록 파일을 지운다
    let bytes = std::fs::read(dest).map_err(|e| e.to_string())?;
    if !sha256_matches(&bytes, &expected) {
        let _ = std::fs::remove_file(dest);
        return Err(tr("downloaded file failed SHA-256 verification").to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // "abc"의 SHA-256 (FIPS 180-2 시험 벡터)
    const ABC_SHA256: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    #[test]
    fn sha256_hex_matches_known_digests() {
        assert_eq!(sha256_hex(b"abc"), ABC_SHA256);
        assert_eq!(sha256_hex(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
    }

    #[test]
    fn checksum_text_yields_lowercase_first_token() {
        assert_eq!(parse_checksum_text(&format!("{ABC_SHA256}  MultiPing.exe\n")).as_deref(), Some(ABC_SHA256));
        assert_eq!(parse_checksum_text(&format!("{}\r\n", ABC_SHA256.to_uppercase())).as_deref(), Some(ABC_SHA256));
        assert_eq!(parse_checksum_text(&format!("  {ABC_SHA256}")).as_deref(), Some(ABC_SHA256));
    }

    #[test]
    fn checksum_text_rejects_malformed_digests() {
        assert_eq!(parse_checksum_text(""), None);
        assert_eq!(parse_checksum_text("  \n"), None);
        assert_eq!(parse_checksum_text("abc123  MultiPing.exe"), None);
        assert_eq!(parse_checksum_text(&format!("{}zz", &ABC_SHA256[..62])), None);
    }

    #[test]
    fn mismatched_bytes_fail_verification() {
        assert!(sha256_matches(b"abc", ABC_SHA256));
        assert!(sha256_matches(b"abc", &ABC_SHA256.to_uppercase()));
        assert!(!sha256_matches(b"abd", ABC_SHA256));
    }

    #[test]
    fn checksum_asset_is_matched_exactly() {
        let assets = vec![
            serde_json::json!({"name": "MultiPingSetup-v0.2.0.exe.sha256"}),
            serde_json::json!({"name": "MultiPingSetup-v0.2.0.exe.sha256.txt"}),
        ];
        let name = checksum_asset_name("0.2.0");
        assert_eq!(find_asset_named(&assets, &name).unwrap()["name"], "MultiPingSetup-v0.2.0.exe.sha256");
        assert!(find_update_asset(&assets[..1], "0.2.0").is_none());
    }
}

// 현재 프로세스가 끝난 뒤 받은 설치 프로그램을 조용히 실행하고, 끝나면 앱을 다시 시작하는 PowerShell 도우미를 띄운다
pub(crate) fn spawn_update_helper(installer: &std::path::Path) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let script_path = std::env::temp_dir().join(format!("multiping_update_{}.ps1", std::process::id()));
    let script = r#"param([int]$WaitPid, [string]$Target, [string]$Source)
for ($i = 0; $i -lt 200; $i++) {
    if (-not (Get-Process -Id $WaitPid -ErrorAction SilentlyContinue)) { break }
    Start-Sleep -Milliseconds 300
}
Start-Sleep -Milliseconds 300
# 무음 설치: 이전 설치 폴더를 그대로 쓰고, 끝날 때까지 기다린다
Start-Process -FilePath $Source -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait
Remove-Item -LiteralPath $Source -Force -ErrorAction SilentlyContinue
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
        .arg(installer);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.spawn().map_err(|e| e.to_string())?;
    Ok(())
}
