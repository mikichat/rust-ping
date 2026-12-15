# 작업 체크리스트

## UI 언어 자동 선택 (완료)
- [x] 한글 Windows → 한글, 그 외 → 영문 (`src/i18n.rs`)

## 개선 1~12 + 아이콘 (2026-12-15)
- [x] 12. 모듈 분리 (메인 세션, 커밋 0eda11a)
- [x] 의존성 선반영: sha2, winresource, egui_extras
- [ ] A (app.rs, settings.rs): 1 CSV 칸, 2 옵션 저장, 3 라운드 겹침, 5 BOM·전체 5만 건 상한, 9 id 맵·가상화 표, 10 호스트 로그 CSV, 11 제한 시간 입력 검증
- [ ] B (net.rs): 8 DNS 제한 시간
- [ ] C (targets.rs): 4 CIDR 설명·/31·/32
- [ ] D (update.rs, release.yml): 6 HTTP 제한 시간, 7 SHA-256 검증
- [ ] E (assets/icon, build.rs, installer): 아이콘 제작·실행 파일 내장
- [ ] 메인: 브랜치 병합, 새 문자열 번역 추가, 창 아이콘, 미사용 상수 정리
- [ ] `cargo test`, `cargo build`, 두 언어 스크린샷 확인
- [ ] README/CLAUDE.md 갱신, 버전 0.1.5, push
