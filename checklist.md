# 작업 체크리스트

## UI 언어 자동 선택 (한글 Windows → 한글, 그 외 → 영문)
- [x] 화면 문자열 전체 목록과 한글 번역 확보 (Haiku 서브에이전트)
- [x] Windows UI 언어 감지 (`GetUserDefaultUILanguage`, 주 언어 0x12 = 한국어)
- [x] `tr()` 번역 함수와 한글 표 추가, UI 문자열 연결
- [x] 단위 테스트: 영문 모드는 원문 그대로, 한글 모드는 번역
- [x] `cargo test`, `cargo build` 통과
- [x] 한글 Windows에서 스크린샷으로 확인

## 개선점 조사
- [x] main.rs 개선 후보 목록 (Haiku 서브에이전트)
- [x] 사용자에게 보고
