# ko-eng

Windows, macOS, 브라우저용 초경량 한·영 입력 교정기.

`dkssudgktpdy` → 안녕하세요 · `ㅗ디ㅣㅐ` → hello

## 개발 상태 (0.0.1)
- Rust 순수 변환 엔진 및 CLI
- Ed25519 서명된 업데이트 manifest 검증, 버전·플랫폼 확인, SHA-256 및 크기 검증
- 선택적 HTTPS 다운로드 모듈, 크기 제한 및 검증된 임시 파일 보관
- 버전별 업데이트 파일 보관 및 활성/대기 상태 전환·복구 저널 (실제 설치/실행 미연동)
- 검증된 단일 실행 파일의 시험 실행 및 자체 테스트 (실제 설치/재실행 미연동)
- Windows/macOS 단일 CLI 실행 파일 교체·백업·복구 및 재실행 시험 모듈 (정식 앱 미연동)
- Windows Win32 트레이 / macOS AppKit 메뉴 막대, 단일 인스턴스 상주, 사용자 로그인 자동 시작 등록/해제
- 앱 시작 시 1회 및 수동 요청 시 서명된 업데이트 정보 확인 (주기 타이머 없음) (별도 일회성 worker)
- 상주 앱의 네이티브 UI 준비 완료 신호 및 종료된 상주 실행 파일 교체/재시작용 개발 API
- 업데이트 중 신규 일반 실행을 막는 공통 OS 파일 잠금 및 독점 인계 개발 API
- 기존 상주 앱 정상 종료 요청용 일회성 파이프 및 OS 실제 프로세스 종료 확인 (개발용 연결)
- OS별 CI 구성

상주 앱과 자동 시작 등록은 개발용 구현입니다. 설치 프로그램, 실제 업데이트 적용의 제품 연결 및 실제 상주 재시작 검증, 정식 서명, 자동 교정, 확장 및 웹은 미구현입니다. 실행 가능한 정식 배포본이 아닙니다.

## 데스크톱 개발용 실행 (Windows/macOS)
```sh
cargo build --workspace --all-features
cargo run -p ko-eng-desktop
```
트레이/메뉴 막대에서 업데이트 확인, 로그인 자동 시작, 종료를 선택합니다. 자동 시작은 사용자가 켜야 등록됩니다. 개발 빌드의 등록을 해제한 뒤 파일을 이동/삭제하세요. 릴리스 공개키를 빌드에 넣지 않으면 업데이트 확인 worker를 시작하지 않습니다. 정상 유휴 상태에서 업데이트 타이머를 사용하지 않습니다. 앱 종료 시 진행 중인 확인 worker를 취소합니다. 실제 로그인 테스트와 자원 실측은 아직 필요합니다.

개발 빌드에서만 `cargo run -p ko-eng-desktop -- --resident-handoff-probe`로 실제 GUI 종료·동일 버전 재시작을 시험할 수 있습니다. 먼저 workspace를 빌드하고 기존 상주 앱을 종료해야 합니다. 파일 교체/네트워크 요청은 수행하지 않습니다.

## 개발
Rust stable 및 Cargo가 필요합니다.

```sh
cargo test --workspace --all-features
cargo run -p ko-eng -- ko dkssudgktpdy
cargo run -p ko-eng -- en 안녕하세요
```

업데이트 검증 규격과 배포 승인 조건: [docs/RELEASE.md](docs/RELEASE.md).
전체 개발 방향: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

입력 기록을 저장하거나 전송하지 않습니다. 실제 상주 입력 처리 기능은 아직 없습니다.

기반 동결 기준과 미검증 항목: [docs/FOUNDATION.md](docs/FOUNDATION.md).
