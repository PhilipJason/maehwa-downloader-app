# MAEHWA Downloader Desktop

YouTube 동영상을 검색하고, 다운로드가 허용된 미디어를 Windows PC에 저장하는 데스크톱 앱입니다. Tauri 2, Rust, Vanilla TypeScript로 구성되어 있습니다.

## 주요 기능

- YouTube 검색, URL 조회, 동영상 상세 정보 및 최근 검색 기록
- yt-dlp를 이용한 영상·오디오 다운로드와 FFmpeg 병합
- 다운로드 옵션, 대기열, 실시간 진행 상황, 취소·재시도 및 작업 순서 변경
- SQLite 다운로드 기록과 검색 기록
- 다크·라이트 테마, 언어 및 다운로드 환경설정
- 앱 전용 도구 확인·설치·업데이트와 로그 관리
- GitHub Releases 기반 서명된 앱 업데이트
- 시작 화면과 상단 오른쪽 알림 토스트
- 영상 길이, 업로드 기간, 자막 및 결과 개수 검색 필터
- 접을 수 있는 사이드바와 사용자 지정 앱바, 강조 색 및 드롭다운
- 한 화면 대시보드와 개선된 검색 결과 목록

현재 릴리스는 **0.2.2**입니다. 변경 내역은 [CHANGELOG.md](CHANGELOG.md)에서 확인할 수 있습니다.

다운로드는 로컬에서 실행됩니다. DRM이나 접근 제한을 우회하는 기능은 제공하지 않습니다.

## 설치 및 사용

1. [GitHub Releases](https://github.com/PhilipJason/maehwa-downloader-app/releases)에서 Windows 설치 파일을 확인합니다.
2. 앱을 설치한 뒤 설정 → 로컬 도구에서 yt-dlp와 FFmpeg 상태를 확인합니다. 도구가 누락되었으면 같은 화면에서 설치·업데이트·복구를 실행합니다.
3. 검색 페이지에서 검색어나 YouTube 동영상 URL을 입력합니다.
4. 동영상 상세 페이지에서 다운로드 옵션을 선택하고 대기열에 추가합니다.
5. 다운로드 페이지에서 진행 상황을, 기록 페이지에서 완료 결과를 확인합니다.

검색에는 YouTube Data API v3 키가 필요합니다. 릴리스 빌드에는 Rust 백엔드용 키가 포함될 수 있습니다. 키는 바이너리에서 추출될 수 있으므로 Google Cloud에서 API 제한과 할당량을 설정하세요.

## 개발 환경

Windows에서 Node.js 22, Rust stable, Tauri 2 Windows 빌드 환경과 WebView2가 필요합니다.

```powershell
npm.cmd ci
npm.cmd run prepare:tools
npm.cmd run tauri -- dev
```

`prepare:tools`는 릴리스용 yt-dlp, FFmpeg, FFprobe 및 관련 자료를 `src-tauri/resources/tools`에 준비합니다. 네트워크 연결이 필요합니다. 앱 실행 시에도 내장 도구를 확인하고 필요한 경우 앱 전용 도구 설치를 시도합니다.

로컬 검색 테스트에는 실행 환경의 `MAEHWA_YOUTUBE_API_KEY`를 설정하세요. 실제 키를 소스나 Git에 넣지 마세요. 빌드 시 같은 환경변수를 사용하면 키가 Rust 바이너리에 포함됩니다.

### 자동 배포

PowerShell에서 프로젝트 폴더를 열고 다음 명령을 실행합니다.

```powershell
npm.cmd run release
```

버전 자동 선택, 빌드와 테스트, 변경 기록 갱신, 커밋, 태그 푸시를 진행합니다.
공개 배포 전 변경 목록을 확인하고 `y`를 입력해야 합니다.
특정 버전은 `npm.cmd run release -- -Version 0.2.3`, 계획만 확인하려면
`npm.cmd run release -- -Plan`을 사용하세요.
새 이미지나 기타 파일은 필요에 따라 먼저 Git에 추가하세요. 이 스크립트는 추적 파일 변경과
`src`, `scripts`, `.github` 아래의 새 코드 파일을 포함합니다.
게시 결과는 GitHub Actions와 Releases에서 확인합니다.
태그 푸시 후 Windows 빌드와 릴리스 게시가 끝나야 앱에서 새 버전을 감지합니다.
배포 명령은 Actions 상태를 기다리고 공개 설치 파일, 서명과 매니페스트를 확인한 뒤 완료를 표시합니다.
최대 25분 동안 확인하며 실패하거나 확인 시간이 초과되면 Actions 링크를 표시합니다.
릴리스 스크립트는 설치 파일명과 서명 파일명의 공백을 점으로 바꿔 업데이트 주소와 일치시킵니다.
업데이트가 실패하면 Releases의 `latest.json` 버전과 설치 파일 URL이 실제 자산을 가리키는지 확인하세요.

### 빌드와 검사

```powershell
npm.cmd run build
cargo check --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml
```

Windows 설치 파일이 필요할 때만 다음 명령을 실행합니다.

```powershell
npm.cmd run tauri -- build --bundles nsis
```

서명된 업데이트 빌드에는 별도의 서명 키 설정이 필요합니다. 자세한 절차는 [Windows 릴리스 안내](docs/RELEASING.md)를 참고하세요.

## 프로젝트 구조

| 경로 | 역할 |
| --- | --- |
| `src/` | 페이지, 설정, 대기열, 테마, 알림 UI |
| `src-tauri/src/commands/` | Tauri IPC 명령 |
| `src-tauri/src/services/` | YouTube API, 다운로드 프로세스, 도구 설치, 로그 |
| `src-tauri/src/database/` | SQLite 초기화 및 기록·대기열 저장 |
| `src-tauri/src/models/` | 설정과 다운로드 데이터 모델 |
| `scripts/` | 도구 준비 및 업데이트 매니페스트 생성 |
| `.github/workflows/` | Windows 릴리스 자동화 |

설정, 데이터베이스와 로그는 앱 데이터 디렉터리에 저장됩니다. 위치는 설정 → 데이터에서 확인할 수 있습니다.

## 릴리스와 보안

- 버전 태그를 푸시하면 GitHub Actions가 Windows NSIS 설치 파일과 업데이트 서명, `latest.json`을 게시하도록 구성되어 있습니다.
- 서명 개인 키와 YouTube API 키는 GitHub Actions Secrets로 관리합니다. 개인 키, 환경 파일, 대화 기록은 커밋하지 마세요.
- 도구의 출처와 버전은 준비 과정에서 기록됩니다. 라이선스는 앱 설정 → 정보에서 확인할 수 있습니다. 재배포 시 각 구성 요소의 라이선스 조건을 확인하세요.
- 자세한 변경 사항은 [CHANGELOG.md](CHANGELOG.md)를 참고하세요.
