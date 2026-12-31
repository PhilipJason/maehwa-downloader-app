# Windows 릴리스와 앱 업데이트

저장소는 https://github.com/PhilipJason/maehwa-downloader-app 입니다.

## 최초 한 번 설정

1. GitHub 저장소의 Settings → Secrets and variables → Actions → New repository secret에서 `TAURI_SIGNING_PRIVATE_KEY`를 만듭니다.
2. 로컬 `.tauri-keys/maehwa.key` 파일 전체를 값으로 사용합니다. 이 키는 공개하거나 커밋하지 마세요. 생성 시 암호를 설정하지 않았습니다. 암호화된 안전한 위치에 별도로 백업하세요.
3. YouTube 검색을 릴리스에서도 사용하려면 `MAEHWA_YOUTUBE_API_KEY` Secret을 추가합니다. Google Cloud에서 해당 API로 키를 제한하세요. 앱에 내장된 키는 바이너리에서 추출될 수 있습니다.

GitHub CLI가 설치되어 로그인된 경우 PowerShell에서 개인 키를 화면에 표시하지 않고 등록할 수 있습니다.

```powershell
Get-Content -Raw .tauri-keys/maehwa.key | gh secret set TAURI_SIGNING_PRIVATE_KEY --repo PhilipJason/maehwa-downloader-app
```

개인 키와 대응하는 공개 키는 `src-tauri/tauri.conf.json`에 등록되어 있습니다. 키를 바꾸면 기존 설치본에서 이후 업데이트를 검증할 수 없습니다.

## 릴리스

1. `package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`의 버전을 동일하게 올리고 커밋해 푸시합니다.
2. 해당 버전의 태그를 푸시합니다. 예를 들어 0.1.4는 다음과 같습니다.

```powershell
git tag v0.1.4
git push origin v0.1.4
```

Actions가 Windows NSIS 설치 파일, 서명 및 `latest.json`을 생성해 릴리스에 게시합니다. 첫 0.1.4는 수동으로 설치해야 합니다. 이후 버전은 설정 → 정보 → 업데이트 확인에서 설치할 수 있습니다. 대기 또는 실행 중인 다운로드가 있으면 업데이트 설치를 차단합니다.

릴리스 빌드는 yt-dlp와 FFmpeg 파일을 공식 준비 스크립트로 받습니다. 대용량 실행 파일과 서명 개인 키는 Git에 포함하지 않습니다.