# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## 프로젝트

MultiPing — NirSoft PingInfoView를 Rust + eframe/egui로 다시 만든 Windows 전용 멀티 호스트 핑 모니터. 원본 코드는 옮기지 않고 분석한 값·규칙만 사용한다 (`MECHANICS.md`, `mechanics.json`에 원본 함수 주소와 기본값 근거가 있음). 동작을 바꿀 때는 먼저 `MECHANICS.md`의 해당 항목을 확인한다.

## 작업 방식 (Claude Code)

- 메인 세션은 Opus 5.5(`claude-opus-5-5`)로 오케스트레이션한다. 요구사항 해석, 작업 분해, 파일 소유권 배정, 결과 검토와 통합, 최종 `cargo test`/`cargo build` 검증을 맡는다.
- 독립적인 조사, 구현, 검증은 Haiku 5.5 서브에이전트(Agent 도구 `model: "haiku"`)로 병렬 처리한다.
- 병렬 작업은 모듈 파일 단위로 소유권을 나눈다 (아래 구조 참고). 한 파일은 한 작업자만 쓴다. `Cargo.toml`과 `src/main.rs`는 메인 세션이 맡는다. 작업자는 `isolation: "worktree"`로 따로 작업하고 메인 세션이 브랜치를 합친다.
- 각 지시에는 목표, 소유 파일, 범위 제외, 완료 조건, 검증 방법을 쓴다. 서브에이전트 결과는 메인 세션이 실제 파일과 빌드로 확인한 뒤 반영한다.
- `AGENTS.md`의 MiniMax 모델 지정은 다른 에이전트용이다. Claude Code 세션에서는 이 절을 따른다.

## 명령

```powershell
cargo build                      # 디버그 빌드
cargo run --release              # 실행
cargo test                       # 전체 테스트
cargo test cidr_expands          # 단일 테스트 (이름 일부로 필터)
cargo run -- --screenshot out.png  # 약 120프레임 뒤 창을 PNG로 저장하고 종료 (포커스 안 뺏음)
```

Rust 변경 후에는 `cargo test`와 `cargo build`를 둘 다 실행한다 (`AGENTS.md` 규칙). `icmp_ping` 루프백 테스트는 실제 `IcmpSendEcho`를 호출하므로 Windows에서만 통과한다.

## 구조

`src/main.rs`는 모듈 선언, 공용 `use`, 상수(`HOST_HEADERS` 등), 글꼴 설정, `main`, 기존 테스트만 둔다. 모듈은 `use crate::*;`로 서로의 `pub(crate)` 항목을 쓴다 (루트에서 `pub(crate) use <모듈>::*`로 다시 내보냄). 모듈: `app`(App, 화면), `net`(핑), `targets`(호스트·CIDR 파싱), `stats`(기록·통계), `settings`(설정·호스트 파일), `update`(자동 업데이트), `i18n`(번역). 큰 흐름은 다음과 같다.

- **핑 경로**: `App::start_round`가 호스트마다 `Job`을 만들어 스레드 하나에서 `run_round`를 돌린다. `run_round`는 최대 `MAX_CONCURRENT`(100)개 작업 스레드가 공유 큐에서 꺼내 `do_ping`을 실행하고, 결과를 `mpsc` 채널로 보낸다. UI 스레드는 매 프레임 `drain_results`로 채널을 비워 `Stats`와 호스트별 로그(`MAX_LOG_PER_HOST` 상한)를 갱신한다. 라운드는 이전 라운드 종료를 기다리지 않고 간격마다 시작한다.
- **ICMP/TCP**: `주소:포트` 형식이면 `tcp_ping`(연결 시간), 아니면 `icmp_ping`(`iphlpapi`의 `IcmpCreateFile`/`IcmpSendEcho`, FFI 구조체는 파일 상단 `#[repr(C)]`). ICMP 핸들은 작업 스레드마다 한 번 열고 닫는다.
- **호스트 입력**: `parse_targets`가 줄 단위 텍스트를 `Target`으로 바꾼다 (설명 칸, CIDR `expand_cidr` 16~32비트, 네트워크/브로드캐스트 주소 건너뛰기 옵션).
- **UI**: `impl eframe::App for App`의 `ui`가 메뉴·도구줄·호스트 표(`HOST_HEADERS` 18칸)·하단 상세 로그를 그린다. `App::dialog`는 원본과 같은 항목 이름의 Ping Options 창, `update_dialog`는 업데이트 창.
- **영속 파일**: 실행 파일 옆(`app_path`)에 `pinginfo_hosts.txt`, `pinginfo_settings.txt`(`key=value`, 옛 `dark`/`light` 한 줄 형식도 읽음), `pinginfo_export_*.csv`, `pinginfo_log_*.csv`(UTF-8 BOM)를 쓴다. 호스트 파일을 읽지 못하면 덮어쓰지 않는다.
- **아이콘**: `assets/icon/make_icon.py`가 `.ico`/`.png`를 만든다. `build.rs`(winresource, rc.exe 필요)가 exe에 넣고, 창 아이콘은 `main.rs`에서 png를 `include_bytes!`로 쓴다.
- **자동 업데이트**: GitHub Releases(`mikichat/rust-ping`)의 최신 릴리스를 `ureq`로 확인해 `MultiPingSetup-v<버전>.exe`와 `.sha256`을 받는다. SHA-256이 맞아야 하고 없으면 업데이트를 거부한다. 앱이 끝나면 PowerShell 도우미가 설치 프로그램을 `/VERYSILENT`로 실행하고 앱을 다시 띄운다. 결과는 `UpdateEvent` 채널로 UI에 전달한다.
- **화면 언어**: 모든 화면 문자열은 영문 원문을 `tr()`에 넘기고, 자리 채움 문장은 `fill(tr("... {} ..."), &[..])`로 만든다 (`format!`은 번역된 템플릿을 못 씀). 한글은 `korean()` match 표 한 곳에 있고, 표에 없으면 영문이 그대로 나온다. 언어는 `GetUserDefaultUILanguage` 주 언어 0x12로 판단하며 `MULTIPING_LANG=ko|en`으로 강제할 수 있다. 새 UI 문자열을 추가하면 표에도 넣는다.
- **글꼴**: `assets/fonts`의 Pretendard를 바이너리에 내장, 없는 글자는 `C:/Windows/Fonts/malgun.ttf`로 대체.

## 릴리스

- `main`에 푸시하면 `.github/workflows/release.yml`이 테스트, 릴리스 빌드, Inno Setup 설치 프로그램(`installer/MultiPing.iss`) 빌드 후 GitHub Release를 게시한다.
- 릴리스 버전은 `Cargo.toml`의 `version`이다. 새 릴리스마다 버전을 올린다. 자동 업데이트가 이 버전을 `CURRENT_VERSION`으로 비교한다.
- 릴리스 산출물은 `MultiPingSetup-v<버전>.exe`와 `.sha256`뿐이다 (단일 exe는 배포하지 않음). 설치 프로그램이 `target/release/pinginfoview.exe`를 `MultiPing.exe`로 이름을 바꿔 설치한다. 설치 프로그램 이름을 바꾸면 `update.rs`의 `installer_asset_name`도 같이 바꾼다.
- CI는 `Swatinem/rust-cache`와 `cargo test --release`로 의존 라이브러리 컴파일을 한 번만 한다.
