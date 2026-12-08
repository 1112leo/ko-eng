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
- OS별 CI 구성

아직 상주 앱, 설치 프로그램, 자동 업데이트 스케줄링·설치·재실행, 자동 시작, 자동 교정, 확장 및 웹은 구현되지 않았습니다. 실행 가능한 정식 배포본이 아닙니다.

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
