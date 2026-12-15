// GitHub Releases에서 새 버전을 확인하고 내려받아 교체하는 자동 업데이트 모듈
use crate::*;

#[derive(Clone)]
pub(crate) struct UpdateInfo {
    pub(crate) version: String,
    pub(crate) url: String,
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
pub(crate) fn http_agent() -> Result<ureq::Agent, String> {
    let connector = ureq::native_tls::TlsConnector::new().map_err(|e| e.to_string())?;
    Ok(ureq::AgentBuilder::new()
        .tls_connector(Arc::new(connector))
        .build())
}

// 자동 업데이트는 실행 파일만 받는다. 설치 프로그램(.exe)을 앱으로 덮어쓰지 않도록 이름이 정확히 일치해야 한다
pub(crate) fn find_update_asset(assets: &[serde_json::Value]) -> Option<&serde_json::Value> {
    assets
        .iter()
        .find(|asset| asset["name"].as_str().is_some_and(|name| name.eq_ignore_ascii_case(UPDATE_ASSET)))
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

pub(crate) fn download_update(info: &UpdateInfo, dest: &std::path::Path) -> Result<(), String> {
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
pub(crate) fn spawn_update_helper(new_exe: &std::path::Path) -> Result<(), String> {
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
