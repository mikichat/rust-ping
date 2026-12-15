# rust-ping (PingInfoView)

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
- 한글 표시를 위해 `C:/Windows/Fonts/malgun.ttf` 글꼴을 사용합니다.
