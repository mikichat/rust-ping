// Windows 타깃을 빌드할 때 실행 파일에 프로그램 아이콘 리소스를 넣는 빌드 스크립트.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/icon/multiping.ico");

    // 빌드 호스트가 아니라 타깃 OS 기준으로 판단한다.
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "windows" {
        return;
    }

    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/icon/multiping.ico");
    res.compile().unwrap_or_else(|e| {
        panic!(
            "Windows 아이콘 리소스 컴파일에 실패했습니다 (assets/icon/multiping.ico, rc.exe/windres 확인): {e}"
        )
    });
}
