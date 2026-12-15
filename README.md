# MultiPing (rust-ping)

Rust + egui(eframe)로 만든 Windows용 멀티 호스트 핑 모니터입니다.

## 기능

- 여러 호스트(ICMP 핑, `주소:포트` 형식의 TCP 연결 핑)를 주기적으로 측정
- 호스트별 성공/실패 횟수, 실패율, 연속 실패, 평균/최소/최대 응답 시간 표시
- 호스트별 상세 핑 로그와 실패 호스트 필터
- 호스트 표 열 제목을 누르면 정렬 (다시 누르면 역순, `View > Original Order`로 원래 순서). 숫자·시간·IP는 값 순서로 비교
- 설치 프로그램도 Windows 표시 언어에 따라 한국어/영어로 표시
- CIDR(`192.168.0.0/24`, 16~32비트) 입력 지원
- Ping Options 대화상자 (간격, 제한 시간, 패킷 크기, TTL, Don't Fragment 등)
- CSV 내보내기 (호스트 요약, `File > Save Selected Host Log to CSV`로 선택한 호스트의 전체 핑 기록)
- 핑 기록은 원본처럼 전체 합계 5만 건까지 보관 (통계는 계속 누적)
- 화면 언어 자동 선택: Windows 표시 언어가 한국어면 한글 메뉴, 그 외는 영문 메뉴 (CSV 머리글과 핑 상태 글도 같은 언어). 환경 변수 `MULTIPING_LANG=ko` 또는 `en`으로 강제할 수 있음
- 다크 모드 (`View > Dark Mode` 또는 도구줄 버튼)
- Ping Options 전체와 다크 모드를 실행 파일 옆 `pinginfo_settings.txt`에 `key=value` 형식으로 저장. "바로 핑 시작"을 켜 두면 다음 실행 때 옵션 창 없이 바로 시작
- 프로그램 아이콘: `assets/icon/make_icon.py`로 만들고 `build.rs`가 exe에 넣음

## 빌드 및 실행

```powershell
cargo run --release
```

테스트:

```powershell
cargo test
```

## 참고

- Windows 전용입니다 (`iphlpapi`의 `IcmpSendEcho` 사용).
- `MECHANICS.md`와 `mechanics.json`에는 원본 NirSoft PingInfoView의 동작 분석 기록이 담겨 있습니다.
- UI 글꼴은 [Pretendard](https://github.com/orioncactus/pretendard) Regular를 바이너리에 내장해 사용합니다 (SIL Open Font License 1.1, `assets/fonts/Pretendard-LICENSE.txt`). 내장 글꼴에 없는 글자는 `C:/Windows/Fonts/malgun.ttf`로 대체합니다.

## 자동 업데이트

- 앱은 시작할 때 GitHub Releases의 최신 릴리스를 확인하고, 더 새 버전이 있으면 `Update Available` 창을 띄웁니다.
- `Update and Restart`를 누르면 새 버전 설치 프로그램 `MultiPingSetup-v<버전>.exe`를 내려받아 앱을 닫고 무음 설치(`/VERYSILENT`)한 뒤 다시 실행합니다.
- `Help > Check for Updates...`에서 수동으로 확인할 수도 있습니다.
- 같은 저장소의 GitHub Releases에 `MultiPingSetup-v<버전>.exe`와 `MultiPingSetup-v<버전>.exe.sha256` 자산이 올라가 있어야 합니다. 받은 파일의 SHA-256이 다르면 설치하지 않습니다.
- 0.1.6 이하는 예전 방식(`MultiPing.exe` 교체)이라 0.1.7 이후로 자동 업데이트되지 않습니다. 한 번은 새 설치 프로그램을 직접 실행해야 합니다.

## Windows 설치 및 제거

- GitHub Releases의 `MultiPingSetup-v<버전>.exe`를 실행해 설치합니다.
- 기본 설치는 관리자 권한이 필요 없는 사용자별 설치이며, 시작 메뉴 바로 가기를 만듭니다. 바탕 화면 바로 가기는 설치 중 선택할 수 있습니다.
- Windows의 `설정 > 앱 > 설치된 앱` 또는 설치 폴더의 제거 프로그램으로 제거할 수 있습니다.
- 제거해도 호스트 목록, 설정, CSV 내보내기 파일은 보존됩니다.
- 설치된 앱도 기존 자동 업데이트를 사용할 수 있습니다.

## 릴리스 자동화

- `main` 브랜치에 푸시하면 GitHub Actions(`.github/workflows/release.yml`)가 `cargo test`와 Windows용 릴리스 빌드를 실행합니다.
- 릴리스 버전은 `Cargo.toml`의 패키지 버전과 같으며, 새 릴리스를 만들 때마다 버전을 올린 뒤 `main`에 푸시합니다.
- GitHub Releases에 Inno Setup으로 만든 `MultiPingSetup-v<버전>.exe`, 그 체크섬 `MultiPingSetup-v<버전>.exe.sha256`, `Pretendard-LICENSE.txt`를 게시합니다. 단일 실행 파일은 배포하지 않습니다.
- CI는 `Swatinem/rust-cache`로 컴파일 결과를 재사용하고, 테스트를 `cargo test --release`로 돌려 릴리스 빌드와 결과를 공유합니다.
