$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

$repoRoot = Split-Path -Parent $PSScriptRoot
$resourceRoot = Join-Path $repoRoot 'src-tauri\resources\tools'
$workRoot = Join-Path $env:TEMP ('maehwa-tools-' + [guid]::NewGuid().ToString('N'))
$stageRoot = Join-Path $workRoot 'stage'
$currentStage = '임시 작업 폴더 생성'
New-Item -ItemType Directory -Force -Path $stageRoot | Out-Null

function Assert-DownloadedFile {
    param([string]$Path, [string]$Label)

    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        throw "$Label 다운로드 단계: 파일이 생성되지 않았습니다. 경로=$Path"
    }
    $downloaded = Get-Item -LiteralPath $Path
    if ($downloaded.Length -le 0) {
        throw "$Label 다운로드 단계: 파일 크기가 0바이트입니다. 경로=$Path"
    }
    Write-Host "$Label 다운로드 확인: $($downloaded.Length) bytes"
}

function Get-FileSha256 {
    param([string]$Path)

    $stream = [System.IO.File]::OpenRead($Path)
    $sha = [System.Security.Cryptography.SHA256]::Create()
    try {
        $hashBytes = $sha.ComputeHash($stream)
        return ([BitConverter]::ToString($hashBytes)).Replace('-', '')
    } finally {
        $sha.Dispose()
        $stream.Dispose()
    }
}

function Invoke-NativeVersion {
    param([string]$Label, [string]$ExecutablePath, [string]$Argument)

    if (-not (Test-Path -LiteralPath $ExecutablePath -PathType Leaf)) {
        throw "$Label 실행 검증 단계: 실행 파일이 없습니다. 경로=$ExecutablePath"
    }

    $stderrPath = Join-Path $workRoot ("native-stderr-" + [guid]::NewGuid().ToString('N') + '.txt')
    try {
        # Capture stdout directly and redirect stderr to a file. Avoid piping the
        # native process through Select-Object, which can close its output early.
        $nativeStdout = & $ExecutablePath $Argument 2> $stderrPath
        $nativeExitCode = $LASTEXITCODE

        $stdoutText = (@($nativeStdout | ForEach-Object { [string]$_ }) -join [Environment]::NewLine).Trim()
        $stderrText = ''
        if (Test-Path -LiteralPath $stderrPath -PathType Leaf) {
            $stderrContent = Get-Content -LiteralPath $stderrPath -Raw -ErrorAction SilentlyContinue
            if ($null -ne $stderrContent) { $stderrText = ([string]$stderrContent).Trim() }
        }

        if ($null -eq $nativeExitCode -or $nativeExitCode -ne 0) {
            throw "$Label 실행 검증 단계: 종료 코드가 정상(0)이 아닙니다. exitCode=$nativeExitCode; stderr=$stderrText"
        }
        if ([string]::IsNullOrWhiteSpace($stdoutText)) {
            throw "$Label 실행 검증 단계: 종료 코드는 0이지만 표준 출력에 버전 문자열이 없습니다. stderr=$stderrText"
        }

        $versionLine = $stdoutText -split '\r?\n' | Where-Object { -not [string]::IsNullOrWhiteSpace($_) } | Select-Object -First 1
        if ([string]::IsNullOrWhiteSpace($versionLine)) {
            throw "$Label 실행 검증 단계: 버전 문자열 추출에 실패했습니다. stdout=$stdoutText"
        }
        $version = $versionLine.Trim()
        Write-Host "$Label 실행 검증 통과: $version (exitCode=$nativeExitCode)"
        return $version
    } catch {
        if ($_.Exception.Message -like "$Label 실행 검증 단계:*") { throw }
        throw "$Label 실행 검증 단계: 네이티브 프로그램 실행 중 예외가 발생했습니다. $($_.Exception.Message)"
    } finally {
        Remove-Item -LiteralPath $stderrPath -Force -ErrorAction SilentlyContinue
    }
}

try {
    $headers = @{ 'User-Agent' = 'MAEHWA-Downloader-Desktop' }
    $currentStage = 'yt-dlp 최신 릴리스 조회'
    $ytDlpRelease = Invoke-RestMethod -Headers $headers -Uri 'https://api.github.com/repos/yt-dlp/yt-dlp/releases/latest'
    $ytDlpAsset = $ytDlpRelease.assets | Where-Object { $_.name -eq 'yt-dlp.exe' } | Select-Object -First 1
    if (-not $ytDlpAsset) { throw 'yt-dlp 최신 Windows 실행 파일을 찾지 못했습니다.' }
    $ytDlpUrl = $ytDlpAsset.browser_download_url
    $ytDlpLicenseUrl = "https://raw.githubusercontent.com/yt-dlp/yt-dlp/$($ytDlpRelease.tag_name)/THIRD_PARTY_LICENSES.txt"
    $ytDlpMainLicenseUrl = "https://raw.githubusercontent.com/yt-dlp/yt-dlp/$($ytDlpRelease.tag_name)/LICENSE"

    $currentStage = 'FFmpeg 최신 릴리스 조회'
    $ffmpegRelease = Invoke-RestMethod -Headers $headers -Uri 'https://api.github.com/repos/BtbN/FFmpeg-Builds/releases/latest'
    $ffmpegAsset = $ffmpegRelease.assets | Where-Object { $_.name -match '^ffmpeg-N-.*-win64-lgpl\.zip$' -or $_.name -eq 'ffmpeg-master-latest-win64-lgpl.zip' } | Select-Object -First 1
    if (-not $ffmpegAsset) { throw 'BtbN 최신 Windows x64 LGPL FFmpeg ZIP을 찾지 못했습니다.' }
    $ffmpegUrl = $ffmpegAsset.browser_download_url

    $ytDlp = Join-Path $stageRoot 'yt-dlp.exe'
    $ffmpegZip = Join-Path $workRoot 'ffmpeg.zip'
    $currentStage = 'yt-dlp 다운로드'
    Invoke-WebRequest -Uri $ytDlpUrl -OutFile $ytDlp
    Assert-DownloadedFile -Path $ytDlp -Label 'yt-dlp'
    $currentStage = 'FFmpeg ZIP 다운로드'
    Invoke-WebRequest -Uri $ffmpegUrl -OutFile $ffmpegZip
    Assert-DownloadedFile -Path $ffmpegZip -Label 'FFmpeg ZIP'

    $currentStage = 'GitHub SHA-256 검증'
    $assetsToVerify = @(
        [pscustomobject]@{ Metadata = $ytDlpAsset; File = $ytDlp }
        [pscustomobject]@{ Metadata = $ffmpegAsset; File = $ffmpegZip }
    )
    foreach ($asset in $assetsToVerify) {
        $digest = [string]$asset.Metadata.digest
        if (-not [string]::IsNullOrWhiteSpace($digest) -and $digest -like 'sha256:*') {
            $expected = $digest.Substring(7).ToUpperInvariant()
            $actual = Get-FileSha256 -Path $asset.File
            if ($actual -ne $expected) { throw "SHA-256 검증 실패: $($asset.Metadata.name)" }
            Write-Host "SHA-256 검증 통과: $($asset.Metadata.name)"
        }
    }

    $currentStage = 'FFmpeg ZIP 압축 해제'
    $ffmpegExtract = Join-Path $workRoot 'ffmpeg'
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    [System.IO.Compression.ZipFile]::ExtractToDirectory($ffmpegZip, $ffmpegExtract)
    $ffmpeg = Get-ChildItem -LiteralPath $ffmpegExtract -Filter 'ffmpeg.exe' -File -Recurse | Select-Object -First 1
    $ffprobe = Get-ChildItem -LiteralPath $ffmpegExtract -Filter 'ffprobe.exe' -File -Recurse | Select-Object -First 1
    if (-not $ffmpeg -or -not $ffprobe) { throw '압축 해제된 FFmpeg 패키지에서 ffmpeg.exe 또는 ffprobe.exe를 찾지 못했습니다.' }
    $ffmpegStaged = Join-Path $stageRoot 'ffmpeg.exe'
    $ffprobeStaged = Join-Path $stageRoot 'ffprobe.exe'
    Copy-Item -LiteralPath $ffmpeg.FullName -Destination $ffmpegStaged
    Copy-Item -LiteralPath $ffprobe.FullName -Destination $ffprobeStaged
    Assert-DownloadedFile -Path $ffmpegStaged -Label 'ffmpeg.exe 복사'
    Assert-DownloadedFile -Path $ffprobeStaged -Label 'ffprobe.exe 복사'

    $currentStage = 'yt-dlp 버전 실행 검증'
    $ytDlpVersion = Invoke-NativeVersion -Label 'yt-dlp' -ExecutablePath $ytDlp -Argument '--version'
    $currentStage = 'FFmpeg 버전 실행 검증'
    $ffmpegVersion = Invoke-NativeVersion -Label 'FFmpeg' -ExecutablePath $ffmpegStaged -Argument '-version'
    $currentStage = 'FFprobe 버전 실행 검증'
    $ffprobeVersion = Invoke-NativeVersion -Label 'FFprobe' -ExecutablePath $ffprobeStaged -Argument '-version'
    $ffmpegSourceCommit = $null
    if ($ffmpegVersion -match 'g(?<commit>[0-9a-f]{7,40})') { $ffmpegSourceCommit = $Matches.commit }

    $currentStage = '라이선스 자료 다운로드 및 복사'
    $licenses = Join-Path $stageRoot 'licenses'
    New-Item -ItemType Directory -Force -Path $licenses | Out-Null
    $ytDlpThirdPartyLicense = Join-Path $licenses 'yt-dlp-third-party-licenses.txt'
    $ytDlpMainLicense = Join-Path $licenses 'yt-dlp-license.txt'
    Invoke-WebRequest -Uri $ytDlpLicenseUrl -OutFile $ytDlpThirdPartyLicense
    Assert-DownloadedFile -Path $ytDlpThirdPartyLicense -Label 'yt-dlp third-party license'
    Invoke-WebRequest -Uri $ytDlpMainLicenseUrl -OutFile $ytDlpMainLicense
    Assert-DownloadedFile -Path $ytDlpMainLicense -Label 'yt-dlp license'
    $ffmpegLicenses = Get-ChildItem -LiteralPath $ffmpegExtract -File -Recurse | Where-Object { $_.Name -match '^(LICENSE|COPYING|NOTICE).*' }
    foreach ($license in $ffmpegLicenses) { Copy-Item -LiteralPath $license.FullName -Destination (Join-Path $licenses ("ffmpeg-" + $license.Name)) -Force }

    $currentStage = '도구 버전 매니페스트 생성'
    $manifest = [ordered]@{
        builtAtUtc = [DateTime]::UtcNow.ToString('o')
        ytDlpRelease = $ytDlpRelease.tag_name
        ffmpegRelease = $ffmpegRelease.tag_name
        ffmpegSourceCommit = $ffmpegSourceCommit
        ffmpegSource = if ($ffmpegSourceCommit) { "https://github.com/FFmpeg/FFmpeg/tree/$ffmpegSourceCommit" } else { 'https://github.com/FFmpeg/FFmpeg' }
        ffmpegBuildSource = 'https://github.com/BtbN/FFmpeg-Builds'
        tools = @(
            [ordered]@{ name = 'yt-dlp'; version = $ytDlpVersion; source = $ytDlpUrl; license = 'Unlicense; see licenses/yt-dlp-license.txt and licenses/yt-dlp-third-party-licenses.txt' },
            [ordered]@{ name = 'FFmpeg'; version = $ffmpegVersion; source = $ffmpegUrl; license = 'BtbN win64 LGPL build; see licenses/ffmpeg-*' },
            [ordered]@{ name = 'FFprobe'; version = $ffprobeVersion; source = $ffmpegUrl; license = 'BtbN win64 LGPL build; see licenses/ffmpeg-*' }
        )
    }
    $manifestPath = Join-Path $stageRoot 'manifest.json'
    $manifest | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath $manifestPath -Encoding utf8
    Assert-DownloadedFile -Path $manifestPath -Label 'manifest.json 생성'
    @'
MAEHWA Downloader Desktop includes yt-dlp, FFmpeg, and FFprobe as separate executable programs.

yt-dlp is distributed under the Unlicense. The release executable also includes third-party components; see the license files in licenses/.
FFmpeg and FFprobe are sourced from the BtbN Windows x64 LGPL build; see the available upstream license files in licenses/.

Exact versions and upstream release URLs are recorded in manifest.json. Upstream sources:
https://github.com/yt-dlp/yt-dlp
https://github.com/BtbN/FFmpeg-Builds
https://ffmpeg.org/legal.html
'@ | Set-Content -LiteralPath (Join-Path $stageRoot 'THIRD_PARTY_NOTICES.txt') -Encoding utf8

    $currentStage = '배포 리소스 교체 및 백업 정리'
    $parent = Split-Path -Parent $resourceRoot
    New-Item -ItemType Directory -Force -Path $parent | Out-Null
    $backupRoot = "$resourceRoot.previous"
    if (Test-Path -LiteralPath $backupRoot) { Remove-Item -LiteralPath $backupRoot -Recurse -Force }
    if (Test-Path -LiteralPath $resourceRoot) { Move-Item -LiteralPath $resourceRoot -Destination $backupRoot }
    try {
        Move-Item -LiteralPath $stageRoot -Destination $resourceRoot
        if (Test-Path -LiteralPath $backupRoot) { Remove-Item -LiteralPath $backupRoot -Recurse -Force }
    } catch {
        if ((Test-Path -LiteralPath $backupRoot) -and -not (Test-Path -LiteralPath $resourceRoot)) { Move-Item -LiteralPath $backupRoot -Destination $resourceRoot }
        throw
    }
    Write-Host "도구 패키징 완료: yt-dlp $ytDlpVersion; $ffmpegVersion; $ffprobeVersion"
} catch {
    Write-Error "도구 준비 실패 [$currentStage]: $($_.Exception.Message)"
    throw
} finally {
    if (Test-Path -LiteralPath $workRoot) { Remove-Item -LiteralPath $workRoot -Recurse -Force }
}
