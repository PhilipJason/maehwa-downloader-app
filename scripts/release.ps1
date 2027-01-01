param(
  [string]$Version,
  [string]$Notes = "앱 개선 및 오류 수정",
  [switch]$Plan
)

$ErrorActionPreference = 'Stop'
Set-Location (Split-Path -Parent $PSScriptRoot)

function Invoke-ReleaseGit {
  & git @args
  if ($LASTEXITCODE -ne 0) { throw "Git 명령이 실패했습니다. 종료 코드 $LASTEXITCODE" }
}

function Set-ReleaseFile {
  param([string]$Path, [string]$Content)
  [IO.File]::WriteAllText((Join-Path (Get-Location) $Path), $Content, (New-Object Text.UTF8Encoding($false)))
}

$branch = (Invoke-ReleaseGit branch --show-current).Trim()
if ($branch -ne 'main') { throw 'main 브랜치에서 실행하세요.' }
& git diff --cached --quiet
if ($LASTEXITCODE -ne 0) { throw '이미 스테이징한 변경 사항을 먼저 정리하세요.' }

if (!$Plan) {
  Invoke-ReleaseGit fetch origin main --tags
  $counts = (Invoke-ReleaseGit rev-list --left-right --count HEAD...origin/main).Trim() -split '\s+'
  if ($counts[1] -ne '0') { throw '원격 main에 새 변경이 있습니다. 먼저 동기화하세요.' }
}

$packageVersion = (Get-Content -Raw package.json | ConvertFrom-Json).version
$tags = @(Invoke-ReleaseGit tag --list 'v*' | Where-Object { $_ -match '^v\d+\.\d+\.\d+$' } |
  ForEach-Object { [version]$_.Substring(1) } | Sort-Object -Descending)
$latest = if ($tags.Count) { $tags[0] } else { [version]'0.0.0' }
if (!$Version) {
  $current = [version]$packageVersion
  $Version = if ($current -gt $latest) { $packageVersion } else { '{0}.{1}.{2}' -f $latest.Major,$latest.Minor,($latest.Build + 1) }
}
if ($Version -notmatch '^\d+\.\d+\.\d+$' -or [version]$Version -le $latest) {
  throw "버전은 최신 태그 $latest 보다 높은 x.y.z 형식이어야 합니다."
}
Write-Host "배포 버전 v$Version"
Invoke-ReleaseGit status --short
if ($Plan) { Write-Host '계획만 확인했습니다. 파일과 Git 상태는 변경하지 않았습니다.'; exit 0 }
$answer = Read-Host '표시된 추적 파일 변경과 src/scripts의 새 코드 파일을 포함해 공개 배포할까요? (y/N)'
if ($answer -ne 'y') { Write-Host '취소했습니다.'; exit 0 }

& npm.cmd version $Version --no-git-tag-version --allow-same-version --ignore-scripts
if ($LASTEXITCODE -ne 0) { throw 'npm 버전 변경 실패' }
$tauri = Get-Content -Raw -Encoding UTF8 src-tauri/tauri.conf.json
$tauriPattern = [regex]'("version"\s*:\s*")[^"]+(")'
$tauri = $tauriPattern.Replace($tauri, ('${1}' + $Version + '${2}'), 1)
Set-ReleaseFile 'src-tauri/tauri.conf.json' $tauri
$cargo = Get-Content -Raw -Encoding UTF8 src-tauri/Cargo.toml
$cargoPattern = [regex]'(?m)^version\s*=\s*"[^"]+"'
$cargo = $cargoPattern.Replace($cargo, "version = `"$Version`"", 1)
Set-ReleaseFile 'src-tauri/Cargo.toml' $cargo
$changelog = Get-Content -Raw -Encoding UTF8 CHANGELOG.md
if ($changelog -notmatch "(?m)^## $([regex]::Escape($Version))\s*$") {
  $entry = "## $Version`r`n`r`n- $Notes`r`n`r`n"
  $headingPattern = [regex]'(?m)^(## )'
  $changelog = $headingPattern.Replace($changelog, [System.Text.RegularExpressions.MatchEvaluator]{ param($m) $entry + $m.Value }, 1)
  Set-ReleaseFile 'CHANGELOG.md' $changelog
}

& npm.cmd run build
if ($LASTEXITCODE -ne 0) { throw '프론트엔드 빌드 실패' }
& cargo check --manifest-path src-tauri/Cargo.toml
if ($LASTEXITCODE -ne 0) { throw 'Rust 검사 실패' }
& cargo test --manifest-path src-tauri/Cargo.toml --lib
if ($LASTEXITCODE -ne 0) { throw 'Rust 테스트 실패' }

Invoke-ReleaseGit add -u
$newFiles = @(Invoke-ReleaseGit ls-files --others --exclude-standard -- src scripts .github |
  Where-Object { $_ -match '\.(ts|css|rs|ps1|yml|yaml)$' })
if ($newFiles.Count) { Invoke-ReleaseGit add -- @newFiles }
Invoke-ReleaseGit diff --cached --stat
$name = & git config user.name
$email = & git config user.email
$identity = @()
if (!$name -or !$email) {
  $name = (Invoke-ReleaseGit log -1 '--format=%an').Trim()
  $email = (Invoke-ReleaseGit log -1 '--format=%ae').Trim()
  $identity = @('-c', "user.name=$name", '-c', "user.email=$email")
}
Invoke-ReleaseGit @identity commit -m "Release $Version"
Invoke-ReleaseGit @identity tag -a "v$Version" -m "Release $Version"
Invoke-ReleaseGit push --atomic origin main "v$Version"
Write-Host "v$Version 태그 푸시 완료. Windows 설치 파일은 아직 게시되지 않았습니다."
Write-Host 'GitHub Actions 빌드에는 보통 수 분에서 10분 이상 걸릴 수 있습니다. 게시 완료까지 확인합니다.'

$remote = (Invoke-ReleaseGit remote get-url origin).Trim()
if ($remote -notmatch 'github\.com[/:]([^/]+)/([^/]+?)(?:\.git)?$') {
  Write-Host 'GitHub 저장소 주소를 확인하지 못했습니다. Actions에서 직접 확인하세요.'
  exit 0
}
$repo = "$($matches[1])/$($matches[2])"
$sha = (Invoke-ReleaseGit rev-parse HEAD).Trim()
$actionsUrl = "https://github.com/$repo/actions"
$releaseUrl = "https://github.com/$repo/releases/tag/v$Version"
$headers = @{ 'User-Agent'='Maehwa-Release'; Accept='application/vnd.github+json'; 'Cache-Control'='no-cache' }
$deadline = (Get-Date).AddMinutes(25)
$started = Get-Date
$lastStatus = ''
Write-Host "Actions: $actionsUrl"
while ((Get-Date) -lt $deadline) {
  try {
    $runs = Invoke-RestMethod -Uri "https://api.github.com/repos/$repo/actions/workflows/release-windows.yml/runs?event=push&head_sha=$sha&per_page=20" -Headers $headers -TimeoutSec 20
    $run = @($runs.workflow_runs | Where-Object { $_.head_branch -eq "v$Version" }) | Select-Object -First 1
    if ($run) {
      $status = "$($run.status):$($run.conclusion)"
      if ($status -ne $lastStatus) {
        Write-Host "Actions 상태 $status"
        Write-Host $run.html_url
        $lastStatus = $status
      }
      if ($run.status -eq 'completed') {
        if ($run.conclusion -ne 'success') {
          throw "RELEASE_FAILED: Windows 빌드가 $($run.conclusion) 상태로 끝났습니다. $($run.html_url)"
        }
        $release = Invoke-RestMethod -Uri "https://api.github.com/repos/$repo/releases/tags/v$Version" -Headers $headers -TimeoutSec 20
        $assets = @($release.assets.name)
        if (!$release.draft -and !$release.prerelease -and ($assets -contains 'latest.json') -and
          (@($assets | Where-Object { $_ -like '*-setup.exe' }).Count -eq 1) -and
          (@($assets | Where-Object { $_ -like '*-setup.exe.sig' }).Count -eq 1)) {
          $manifest = Invoke-RestMethod -Uri "https://github.com/$repo/releases/download/v$Version/latest.json" -Headers $headers -TimeoutSec 20
          if ($manifest.version -ne $Version) { throw '매니페스트 버전 반영 대기 중' }
          $installer = @($release.assets | Where-Object { $_.name -like '*-setup.exe' })[0]
          if ($manifest.platforms.'windows-x86_64'.url -ne $installer.browser_download_url) {
            throw '매니페스트 설치 파일 주소 불일치'
          }
          $null = Invoke-WebRequest -Method Head -Uri $installer.browser_download_url -TimeoutSec 30 -UseBasicParsing
          Write-Host "배포 완료 v$Version"
          Write-Host "설치 파일 및 업데이트 매니페스트 확인 $releaseUrl"
          exit 0
        }
      }
    }
  } catch {
    if ($_.Exception.Message -like 'RELEASE_FAILED:*') { throw $_.Exception.Message }
    Write-Host 'GitHub 상태 조회 또는 게시 확인을 재시도합니다.'
  }
  $elapsed = [int]((Get-Date) - $started).TotalMinutes
  Write-Host "게시 확인 대기 중 · 경과 $elapsed 분"
  Start-Sleep -Seconds 45
}
Write-Host "태그는 푸시됐지만 25분 안에 게시 완료를 확인하지 못했습니다. $actionsUrl"
exit 1
