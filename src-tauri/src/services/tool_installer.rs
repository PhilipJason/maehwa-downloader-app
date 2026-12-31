use std::{fs, io, path::{Path, PathBuf}, process::Command, time::{SystemTime, UNIX_EPOCH}};

use reqwest::blocking::Client;

const YTDLP_URL: &str = "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe";
const FFMPEG_RELEASE: &str = "https://api.github.com/repos/BtbN/FFmpeg-Builds/releases/latest";

fn download(client: &Client, url: &str, dest: &Path) -> Result<(), String> {
    let mut response = client.get(url).send().map_err(|e| format!("도구 다운로드 요청 실패: {e}"))?;
    if !response.status().is_success() { return Err(format!("도구 서버 응답 오류: HTTP {}", response.status())); }
    let mut file = fs::File::create(dest).map_err(|e| format!("임시 파일 생성 실패: {e}"))?;
    io::copy(&mut response, &mut file).map_err(|e| format!("도구 파일 저장 실패: {e}"))?;
    Ok(())
}

fn find_file(root: &Path, name: &str) -> Option<PathBuf> {
    let entries = fs::read_dir(root).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.file_name().is_some_and(|file| file.eq_ignore_ascii_case(name)) && path.is_file() { return Some(path); }
        if path.is_dir() { if let Some(found) = find_file(&path, name) { return Some(found); } }
    }
    None
}

fn verify(executable: &Path, arg: &str) -> Result<String, String> {
    let mut command = Command::new(executable);
    super::process::hide_console(&mut command);
    let output = command.arg(arg).output().map_err(|e| format!("도구 실행 확인 실패: {e}"))?;
    if !output.status.success() { return Err(format!("도구 버전 확인 실패: {}", String::from_utf8_lossy(&output.stderr).trim())); }
    Ok(String::from_utf8_lossy(&output.stdout).lines().next().unwrap_or("").trim().to_string())
}

pub fn install_or_update(data_dir: &Path) -> Result<(String, String), String> {
    install_with_proxy(data_dir, None)
}
pub fn install_with_proxy(data_dir: &Path, proxy: Option<&str>) -> Result<(String, String), String> {
    if !cfg!(windows) { return Err("자동 도구 설치는 현재 Windows에서만 지원합니다.".into()); }
    let mut builder = Client::builder().timeout(std::time::Duration::from_secs(900)).user_agent("MAEHWA-Downloader-Desktop").no_proxy();
    if let Some(proxy) = proxy { builder = builder.proxy(reqwest::Proxy::all(proxy).map_err(|_| "프록시 설정 오류")?); }
    let client = builder.build().map_err(|_| "도구 다운로드 연결 준비 실패")?;
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
    let work = data_dir.join(format!("tools-install-{stamp}"));
    let stage = data_dir.join(format!("bin-stage-{stamp}"));
    fs::create_dir_all(&work).map_err(|e| format!("도구 임시 폴더 생성 실패: {e}"))?;
    fs::create_dir_all(&stage).map_err(|e| format!("도구 설치 폴더 생성 실패: {e}"))?;
    let result = (|| {
        let ytdlp_download = work.join("yt-dlp.exe");
        let ffmpeg_archive = work.join("ffmpeg.zip");
        download(&client, YTDLP_URL, &ytdlp_download)?;
        let release: serde_json::Value = client.get(FFMPEG_RELEASE).send()
            .and_then(|r| r.error_for_status()).map_err(|_| "FFmpeg 릴리스 조회 실패")?
            .json().map_err(|_| "FFmpeg 릴리스 응답 오류")?;
        let ffmpeg_url = release["assets"].as_array().and_then(|assets| assets.iter().find(|asset| {
            let name = asset["name"].as_str().unwrap_or("");
            (name.starts_with("ffmpeg-N-") && name.ends_with("-win64-lgpl.zip")) ||
                name == "ffmpeg-master-latest-win64-lgpl.zip"
        })).and_then(|asset| asset["browser_download_url"].as_str()).ok_or("Windows LGPL FFmpeg ZIP을 찾지 못했습니다.")?;
        download(&client, ffmpeg_url, &ffmpeg_archive)?;
        let extracted = work.join("ffmpeg");
        fs::create_dir_all(&extracted).map_err(|e| e.to_string())?;
        let mut tar = Command::new("tar.exe");
        super::process::hide_console(&mut tar);
        let status = tar.args(["-xf"]).arg(&ffmpeg_archive).arg("-C").arg(&extracted).status().map_err(|e| format!("Windows ZIP 압축 해제 도구를 실행할 수 없습니다: {e}"))?;
        if !status.success() { return Err("FFmpeg 압축 파일을 해제하지 못했습니다.".into()); }
        let ffmpeg = find_file(&extracted, "ffmpeg.exe").ok_or("FFmpeg 패키지에 ffmpeg.exe가 없습니다.")?;
        let ffprobe = find_file(&extracted, "ffprobe.exe").ok_or("FFmpeg 패키지에 ffprobe.exe가 없습니다.")?;
        fs::copy(&ytdlp_download, stage.join("yt-dlp.exe")).map_err(|e| format!("yt-dlp 설치 파일 복사 실패: {e}"))?;
        fs::copy(ffmpeg, stage.join("ffmpeg.exe")).map_err(|e| format!("FFmpeg 설치 파일 복사 실패: {e}"))?;
        fs::copy(ffprobe, stage.join("ffprobe.exe")).map_err(|e| format!("FFprobe 설치 파일 복사 실패: {e}"))?;
        let yt_dlp_version = verify(&stage.join("yt-dlp.exe"), "--version")?;
        let ffmpeg_version = verify(&stage.join("ffmpeg.exe"), "-version")?;
        let _ffprobe_version = verify(&stage.join("ffprobe.exe"), "-version")?;
        let license_dir = stage.join("licenses");
        fs::create_dir_all(&license_dir).map_err(|e| e.to_string())?;
        let release: serde_json::Value = client.get("https://api.github.com/repos/yt-dlp/yt-dlp/releases/latest").header("User-Agent", "MAEHWA-Downloader-Desktop").send().and_then(|r| r.error_for_status()).map_err(|e| format!("yt-dlp 라이선스 버전 조회 실패: {e}"))?.json().map_err(|e| e.to_string())?;
        let tag = release.get("tag_name").and_then(serde_json::Value::as_str).ok_or("yt-dlp 릴리스 버전을 확인할 수 없습니다.")?;
        download(&client, &format!("https://raw.githubusercontent.com/yt-dlp/yt-dlp/{tag}/LICENSE"), &license_dir.join("yt-dlp-license.txt"))?;
        download(&client, &format!("https://raw.githubusercontent.com/yt-dlp/yt-dlp/{tag}/THIRD_PARTY_LICENSES.txt"), &license_dir.join("yt-dlp-third-party-licenses.txt"))?;
        if let Some(license) = find_file(&extracted, "LICENSE.txt") { let _ = fs::copy(license, license_dir.join("ffmpeg-license.txt")); }
        let manifest = serde_json::json!({"ytDlpVersion": yt_dlp_version, "ytDlpSource": YTDLP_URL, "ffmpegVersion": ffmpeg_version, "ffmpegSource": ffmpeg_url, "ffmpegBuildSource": "https://github.com/BtbN/FFmpeg-Builds", "ffmpegUpstreamSource": "https://github.com/FFmpeg/FFmpeg"});
        fs::write(stage.join("manifest.json"), serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?).map_err(|e| format!("도구 버전 기록 저장 실패: {e}"))?;
        let destination = data_dir.join("bin");
        let backup = data_dir.join(format!("bin-backup-{stamp}"));
        if destination.exists() { fs::rename(&destination, &backup).map_err(|e| format!("기존 도구를 안전하게 보관할 수 없습니다: {e}"))?; }
        if let Err(error) = fs::rename(&stage, &destination) {
            if backup.exists() { let _ = fs::rename(&backup, &destination); }
            return Err(format!("새 도구를 적용하지 못했습니다. 기존 도구는 보존했습니다: {error}"));
        }
        if backup.exists() { let _ = fs::remove_dir_all(backup); }
        Ok((destination.join("yt-dlp.exe").to_string_lossy().into_owned(), destination.join("ffmpeg.exe").to_string_lossy().into_owned()))
    })();
    let _ = fs::remove_dir_all(work);
    let _ = fs::remove_dir_all(stage);
    result
}
