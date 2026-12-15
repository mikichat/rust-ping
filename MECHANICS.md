# 핑 모니터 동작 설계 (원본 분석 기록)

원본: `PingInfoView.exe` (NirSoft 3.25, x64). 원본은 UPX로 압축되어 있어, 원본 파일의 사본을 정적으로 풀어(`upx -d`, 실행하지 않음) 얻은 복사본을 분석했다. 아래 주소는 **풀린 복사본** 기준이다.
원본 코드는 옮기지 않았고, 아래 값과 규칙만 보고 새로 작성했다.

## 1. 설정 기본값 (함수 0x1400026e4 — 설정 읽기 시 기본값 지정)

| 설정 | 기본값 | 쓰임 | 앱에서 |
| --- | --- | --- | --- |
| PingEverySeconds | 30 | 핑 주기(초) | 기본 30초 |
| PingTimeout | 1000 | 제한 시간(ms) | 기본 1000 ms |
| PingSize | 32 | 패킷 크기(바이트) | 기본 32 바이트 |
| TTL | 64 | 보낼 TTL (키 문자열 `TTL`, 0x14001ed00) | Use IP Options를 켰을 때만 이 값을 보냄 (끄면 Windows 기본값) |
| MaxConcurrentPings | 100 | 동시 핑 수 | 100개 스레드 상한 |
| MaxAccumulatedPings | 50000 | 누적 핑 기록 상한 | 호스트마다 5만 건 상한 (원본은 전체 합계 상한이라 차이가 있음) |
| HighResolutionTimer | 1 (켜짐) | 소수점 3자리 시간 표시 | 기본 켜짐 |
| ConsecutiveFailedTrigger | 1 | 연속 실패 경고 기준 | 표시만 함 (경고음·명령은 없음) |
| StartPingImmediately | 0 | 시작 시 바로 핑 여부 | 꺼짐: 사용자가 시작을 누름 |
| RememberHosts | 1 | 호스트 목록 저장 | 목록을 파일로 저장하고 다음 실행 때 읽음 |

참고: 도움말(readme)에는 동시 핑 기본값이 500이라고 적혀 있지만, 코드의 기본값은 100이다. 코드를 따랐다.

## 2. 핑 한 번 보내기 (함수 0x14000d160 — 핑 작업 한 건)

- 패킷 크기가 0이면 32 바이트, 65535보다 크면 65535로 자른다.
- 주소가 포트 있는 형식이면 TCP 연결 핑, 아니면 ICMP 핑.
- 이름을 IP로 바꾸지 못하면 "잘못된 호스트 이름"으로 실패 처리한다.
- ICMP는 `IcmpSendEcho` (함수 0x14000cdf8 래퍼)를 호출한다. 응답 시간은 시계로 잰 시간이다.
- 시간 단위 변환: 경과 시간 × 1000 (상수 1000.0, 주소 0x140021468 확인됨) = ms.

## 3. TCP 연결 핑 (함수 0x14001c5f8)

- 소켓을 열고 연결한 뒤 기다린다. 제한 시간이 지나면 WSAETIMEDOUT(0x274c)으로 보고 "시간 초과"로 처리한다.
- 성공하면 연결까지 걸린 시간(ms)을 응답 시간으로 쓴다.

## 4. 주기 (함수 0x140018b5c — 창 메시지 처리, WM_TIMER 분기)

- 핑 중이면 마지막 라운드 시작 후 `간격 × 1000` ms가 지났을 때 새 라운드를 시작한다.
- 멈춤 판단 기준 (원본): `(간격 + 10) × 1000 + 제한 시간` ms. 앱에서는 이 검사를 넣지 않았다 (단순화). 라운드는 이전 라운드가 끝나기를 기다리지 않고 간격마다 시작한다.

## 5. 표 칸 계산 (함수 0x1400034c0 — 칸 번호별 글자 만들기)

칸 번호와 원본 계산 규칙은 다음과 같다.

- 성공 횟수: 성공 카운터 (필드 +0x644). 실패 횟수: 실패 카운터 (+0x648). 총 전송: 총 카운터 (+0x640).
- 실패율 (칸 8): `실패 × 100 / 총 전송`, 상수 100.0 (주소 0x140021480 확인됨), 소수 둘째 자리 `%0.2f`. 값이 `0.00`이면 `0`으로 쓰고 뒤에 `%`를 붙인다. 총 전송이 0이면 빈칸.
- 평균 (칸 13): 성공한 응답 시간의 합 / 성공 횟수. 성공이 없으면 빈칸.
- 최소 / 최대 (칸 17, 18): 성공한 응답 시간 중 최소·최대 값.
- 응답 시간 글자 (함수 0x140003478): 고해상도 켜짐 `%0.3f`, 꺼짐 `%0.0f`.
- 연속 실패 (칸 5): 실패가 이어지면 현재 연속 수를 보이고, 성공이 나와도 마지막 값을 그대로 둔다 (도움말 1.65 버전 기록과 일치).
- 최대 연속 실패 (칸 6)와 그때의 시각 (칸 7): 연속 수가 최대를 넘을 때만 갱신.
- 마지막 성공 / 마지막 실패 시각: 각 결과가 나온 시각.

## 6. 상태 글자 (함수 0x140002158 — 상태 번호 → 글자)

원본은 상태 번호에 600을 더해 프로그램 내부 문자열 표에서 글자를 찾는다. 앱은 Windows IP 상태 번호를 직접 쓴다.

| 상태 번호 | 뜻 | 앱 글자 |
| --- | --- | --- |
| 0 | 성공 | 성공 |
| 11010 | 요청 시간 초과 | 시간 초과 |
| 11003 | 목적지 호스트 도달 불가 | 목적지 호스트 도달 불가 |
| 11002 | 목적지 네트워크 도달 불가 | 목적지 네트워크 도달 불가 |
| 11004 | 목적지 프로토콜 도달 불가 | 목적지 프로토콜 도달 불가 |
| 11009 | 패킷이 너무 큼 | 패킷이 너무 큼 |
| 11013 | TTL 만료 (경로 중간) | TTL 만료 (경로 중간) |
| 11014 | TTL 만료 (재조립) | TTL 만료 (재조립) |

- 글자 목록은 원본 문자열 표에서 확인했다 (Destination Host Unreachable, Request Timeout, TTL Expired In Transit 등). 앱도 이 영어 글자를 그대로 쓴다.
- 번호 대응은 Windows 공개 상태 번호 기준이다 (추정). 미확인 항목은 `core_unknowns`에 기록했다.

## 7. 화면 구성 (원본 이름 그대로)

- 메뉴: File, Edit, View, Options, Help. 도구줄: Ping Options, Start Pinging, Stop Pinging, 표시 필터.
- 시작할 때 `Ping Options` 창이 열린다 (원본과 같이 "Start pinging immediately..."를 켜면 열리지 않음).
- `Ping Options` 창: Addresses list to ping, Use IP-Host Description format, Start pinging immediately..., Remember addresses list, Ping again every... (seconds), Ping Timeout (in ms), Ping Size (in bytes), Resolve host name to IP address on every ping, Use IP Options (Time To Live, Don't Fragment), Window Title, Start, Cancel.
- Start: 목록을 적용하고 핑을 시작하며 창을 닫는다. Cancel: 입력한 목록을 버리고 닫는다.
- 위쪽 표: 원본 칸 이름 18개 (Host Name ... Last Failed On). 아래 표: Sent On, Reply IP Address, Ping Time, Ping TTL, Ping Status.
- Use IP-Host Description format을 켜면 `주소[:포트] 설명`에서 뒤의 글자를 설명으로 쓴다. 끄면 줄 전체를 주소로 본다. `#`으로 시작하는 줄은 무시.
- Ping again every...를 끄면 Start 때 한 번만 핑한다.
- Use IP Options를 켜면 TTL과 Don't Fragment를 핑 패킷에 실어 보낸다. 끄면 Windows 기본값을 쓴다.
- Window Title에 글을 넣으면 창 제목이 바뀐다 (비우면 PingInfoView).

## 8. 원본과 다른 점 (의도적으로 뺀 것)

- CIDR 범위: `192.168.0.0/24` 형식만 받고 16~32 비트만 허용한다 (원본은 제한이 없음). Skip the first/last address 기본값은 원본 코드와 같다 (첫 주소 끔, 마지막 주소 켬).
- 빼기: IPv6 (Allow IPv6 addresses와 그 관련 항목), 원본 출처 주소 선택 (Source Address, Source IPv4 Address: ICMP 호출에 출처를 지정하는 코드를 넣지 않음), 트레이 아이콘, 경고음, 실패 시 명령 실행, 자동 내보내기, 사용자 정의 우클릭 메뉴, 다국어 파일, 범위 `a-b` 형식.
- 단순화: 메뉴는 열고 누르는 기본 항목만 있다. 내보내기는 CSV 한 가지 형식만 있다. 표 칸 값은 원본과 같은 계산을 따른다.
- 원본 관찰로 못 확인한 것 (`core_unknowns` 참고): 결과를 기록하는 콜백 함수, 상태 번호와 글자의 정확한 대응, 메뉴 표시 모드 값, 원본이 "Use IP Options"를 끌 때 실제로 보내는 TTL.
- 최대 누적 기록(5만 건)은 호스트마다 따로 센다. 원본은 전체 합계로 센다.

## 9. 검증

- `cargo test`: 호스트 줄 파싱 (설명 켬/끔), 실패율·평균 계산, 루프백 ICMP 핑 (4건 통과).
- `--screenshot` 실행: 120프레임 뒤 PNG 저장 후 종료 확인 (app/shots/now.png).
