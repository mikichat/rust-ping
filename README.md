# MultiPing (rust-ping)

Rust + egui(eframe)로 만든 Windows용 멀티 호스트 핑 모니터입니다.

## 기능

- 여러 호스트(ICMP 핑, `주소:포트` 형식의 TCP 연결 핑)를 주기적으로 측정
- 호스트별 성공/실패 횟수, 실패율, 연속 실패, 평균/최소/최대 응답 시간 표시
- 호스트별 상세 핑 로그와 실패 호스트 필터
- CIDR(`192.168.0.0/24`, 16~32비트) 입력 지원
- Ping Options 대화상자 (간격, 제한 시간, 패킷 크기, TTL, Don't Fragment 등)
- CSV 내보내기
- 다크 모드 (`View > Dark Mode` 또는 도구줄 버튼, 설정은 실행 파일 옆 `pinginfo_settings.txt`에 저장)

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
- `Update and Restart`를 누르면 `MultiPing.exe`를 내려받아 재시작 시 실행 파일을 교체합니다.
- `Help > Check for Updates...`에서 수동으로 확인할 수도 있습니다.
- 같은 저장소의 GitHub Releases에 `MultiPing.exe` 자산이 올라가 있어야 합니다.

## 릴리스 자동화

- `main` 브랜치에 푸시하면 GitHub Actions(`.github/workflows/release.yml`)가 Windows용 릴리스를 빌드합니다.
- `cargo test`는 워크플로에 포함되어 있지 않으므로, 필요하면 로컬에서 먼저 실행하세요.
- 빌드 버전은 `Cargo.toml`의 major.minor에 실행 번호를 붙인 `v<major>.<minor>.<run_number>`로 정해지며, GitHub Releases에 `MultiPing.exe`로 게시됩니다.
