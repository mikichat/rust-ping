# 📡 MultiPing (rust-ping)

Rust + egui(eframe)로 만든 **Windows용 멀티 호스트 핑 모니터**입니다.
여러 서버·장비에 주기적으로 핑을 보내고, 성공/실패와 응답 시간을 한 표에서 봅니다.

## ✨ 기능

- 🌐 **여러 호스트 동시 측정**: ICMP 핑, `주소:포트` 형식이면 TCP 연결 핑
- 🧮 **CIDR 입력**: `192.168.0.0/24`처럼 대역을 넣으면 주소 목록으로 펼침 (16~32비트, `/31`·`/32` 지원, 설명 붙이기 가능)
- 📊 **통계 표**: 성공/실패 횟수, 실패율, 연속 실패, 평균/최소/최대 응답 시간, 마지막 성공·실패 시각
- 🔵🔴 **상태 표시**: 호스트 이름 앞 점이 파랑이면 마지막 핑 성공, 빨강이면 실패
- ↕️ **정렬**: 열 제목을 누르면 정렬, 다시 누르면 역순 (`View > Original Order`로 원래 순서). 숫자·시간·IP는 값 순서로 비교
- 🔍 **필터**: 모든 호스트 / 실패한 호스트만 / 성공한 호스트만
- 📜 **상세 기록**: 호스트를 누르면 아래에 핑 기록 표시 (전체 합계 5만 건까지 보관, 통계는 계속 누적)
- 💾 **CSV 내보내기**: 호스트 요약, 또는 선택한 호스트의 전체 핑 기록
- ⚙️ **Ping Options**: 간격, 제한 시간, 패킷 크기, TTL, Don't Fragment, 창 제목
- 🧠 **설정 기억**: 옵션과 다크 모드를 `pinginfo_settings.txt`에 저장. "바로 핑 시작"을 켜 두면 다음 실행 때 옵션 창 없이 시작
- 🇰🇷 **한글/영문 자동 선택**: Windows 표시 언어가 한국어면 한글 화면, 그 외는 영문 (설치 프로그램 포함). `MULTIPING_LANG=ko` 또는 `en`으로 강제 가능
- 🎛️ **아이콘 도구줄**: ⚙ 핑 옵션, ▶ 핑 시작(초록), ■ 핑 중지(빨강). 지금 상태에서 누를 수 없는 버튼은 흐리게 표시
- 🌙 **다크 모드**: 도구줄의 슬라이드 스위치 또는 `View > Dark Mode`
- 📖 **사용 안내**: `도움말 > 사용 안내` (영문 `Help > User Guide`)에서 앱 안에서 바로 확인
- 🔄 **자동 업데이트**: 새 버전 설치 프로그램을 받아 SHA-256 확인 후 조용히 설치

## 🚀 빠른 사용법

1. **설치**: [Releases](https://github.com/mikichat/rust-ping/releases)에서 `MultiPingSetup-v<버전>.exe`를 받아 실행합니다. 관리자 권한이 필요 없습니다.
2. **호스트 입력**: 처음 뜨는 `핑 옵션` 창에 주소를 한 줄에 하나씩 적습니다.
   ```text
   8.8.8.8
   example.com
   192.168.0.10:443
   192.168.0.0/28
   ```
3. **시작**: `시작`을 누르면 핑을 보냅니다. `다시 핑하는 간격`마다 반복합니다.
4. **확인**: 표에서 실패한 호스트를 찾고, 호스트를 눌러 아래에서 기록을 봅니다.
5. **저장**: `파일` 메뉴에서 CSV로 저장합니다. 파일은 프로그램 폴더에 생깁니다.

## 🛠️ 빌드 및 실행

```powershell
cargo run --release      # 실행
cargo test --release     # 테스트 (CI와 같은 설정)
cargo test cidr          # 이름 일부로 테스트 하나만 실행
```

- Windows 전용입니다 (`iphlpapi`의 `IcmpSendEcho` 사용).
- 릴리스 빌드는 콘솔 창 없이 실행됩니다. 디버그 빌드는 오류 출력을 보려고 콘솔을 띄웁니다.
- 아이콘은 `assets/icon/make_icon.py`로 만들고 `build.rs`가 exe에 넣습니다 (Windows SDK의 `rc.exe` 필요).

## 🔄 자동 업데이트

- 앱은 시작할 때 GitHub Releases의 최신 버전을 확인하고, 새 버전이 있으면 `업데이트 있음` 창을 띄웁니다.
- `업데이트 후 다시 시작`을 누르면 `MultiPingSetup-v<버전>.exe`와 `.sha256`을 받습니다. SHA-256이 맞으면 앱을 닫고 무음 설치(`/VERYSILENT`)한 뒤 다시 실행합니다.
- `Help > Check for Updates...`로 직접 확인할 수도 있습니다.
- ✅ 0.1.7 → 0.1.8 자동 업데이트를 실제로 확인했습니다. 호스트 목록과 설정은 그대로 유지됩니다.
- ⚠️ 0.1.6 이하는 예전 방식이라 자동 업데이트되지 않습니다. 새 설치 프로그램을 한 번 직접 실행해 주세요.

## 📦 설치 및 제거

- 사용자별 설치(`%LOCALAPPDATA%\Programs\MultiPing`)이며 시작 메뉴 바로 가기를 만듭니다. 바탕 화면 바로 가기는 설치 중 선택합니다.
- `설정 > 앱 > 설치된 앱`에서 제거합니다.
- 제거해도 호스트 목록, 설정, CSV 파일은 남습니다.

## 🤖 릴리스 자동화

- `main`에 push하면 GitHub Actions(`.github/workflows/release.yml`)가 테스트, 릴리스 빌드, 설치 프로그램 빌드 후 GitHub Release를 게시합니다.
- 릴리스 버전은 `Cargo.toml`의 `version`입니다. 새 릴리스마다 버전을 올립니다.
- 게시 파일: `MultiPingSetup-v<버전>.exe`, `MultiPingSetup-v<버전>.exe.sha256`, `Pretendard-LICENSE.txt` (단일 exe는 배포하지 않음).
- ⚡ `Swatinem/rust-cache`와 `cargo test --release`로 빌드 시간을 약 6~9분에서 약 2분으로 줄였습니다.

## 📝 참고

- `MECHANICS.md`, `mechanics.json`: 원본 NirSoft PingInfoView 동작 분석 기록
- 글꼴: [Pretendard](https://github.com/orioncactus/pretendard) Regular 내장 (SIL Open Font License 1.1, `assets/fonts/Pretendard-LICENSE.txt`). 없는 글자는 `C:/Windows/Fonts/malgun.ttf`로 대체
