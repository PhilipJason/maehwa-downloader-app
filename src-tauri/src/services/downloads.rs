use std::{
    fs,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{Arc, Mutex},
    thread,
    time::{SystemTime, UNIX_EPOCH},
};

use tauri::{AppHandle, Emitter};

use crate::{
    database::{connection, queue},
    models::{
        app_settings::AppSettings,
        download::{DownloadManager, DownloadRequest, DownloadSnapshot, DownloadTask},
    },
    services::{audit, process, youtube},
};

static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

fn now_id() -> String {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or_default();
    format!("dl-{ms}-{}", NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
}

fn validate_request(request: &DownloadRequest) -> Result<(), String> {
    if !["video", "audio"].contains(&request.media_type.as_str()) {
        return Err("미디어 형식이 올바르지 않습니다.".into());
    }
    let formats: &[&str] = if request.media_type == "video" { &["mp4", "webm"] } else { &["mp3", "m4a"] };
    if !formats.contains(&request.format.as_str()) {
        return Err("선택한 파일 형식을 지원하지 않습니다.".into());
    }
    if !["best", "2160", "1440", "1080", "720", "480"].contains(&request.resolution.as_str()) {
        return Err("지원하지 않는 해상도입니다.".into());
    }
    if !["0", "320K", "192K", "128K"].contains(&request.audio_quality.as_str()) {
        return Err("지원하지 않는 오디오 품질입니다.".into());
    }
    if request.output_dir.as_deref().is_some_and(|p| p.len() > 2048) {
        return Err("저장 경로가 너무 깁니다.".into());
    }
    if request.file_name.as_deref().is_some_and(|n| n.chars().count() > 160) {
        return Err("파일명은 160자 이내여야 합니다.".into());
    }
    Ok(())
}

fn choose_output(request: &DownloadRequest, settings: &AppSettings) -> Result<PathBuf, String> {
    let path = request
        .output_dir
        .as_deref()
        .filter(|p| !p.trim().is_empty())
        .or(settings.download_path.as_deref())
        .map(PathBuf::from)
        .or_else(dirs::download_dir)
        .unwrap_or_else(|| std::env::temp_dir().join("MAEHWA Downloader"));
    fs::create_dir_all(&path).map_err(|e| format!("저장 폴더를 만들 수 없습니다: {e}"))?;
    if !path.is_dir() {
        return Err("저장 경로가 폴더가 아닙니다.".into());
    }
    let probe = path.join(format!(".maehwa-write-{}", now_id()));
    fs::OpenOptions::new().write(true).create_new(true).open(&probe)
        .map_err(|e| format!("저장 폴더에 쓸 수 없습니다: {e}"))?;
    let _ = fs::remove_file(probe);
    std::path::absolute(path).map_err(|e| format!("저장 폴더 경로 확인 실패: {e}"))
}

fn valid_task_id(id: &str) -> bool {
    id.starts_with("dl-") && id.len() < 64 && id[3..].split('-').count() == 2
        && id[3..].bytes().all(|b| b.is_ascii_digit() || b == b'-')
}

fn work_dir(output: &Path, id: &str) -> Result<PathBuf, String> {
    if !valid_task_id(id) { return Err("작업 ID가 올바르지 않습니다.".into()); }
    Ok(output.join(format!(".maehwa-{id}")))
}

fn clean_work_dir(output: &Path, id: &str) -> Result<(), String> {
    let path = work_dir(output, id)?;
    match fs::symlink_metadata(&path) {
        Ok(metadata) if metadata.is_dir() && !metadata.file_type().is_symlink() =>
            fs::remove_dir_all(path).map_err(|e| format!("임시 폴더 정리 실패: {e}")),
        Ok(_) => Err("임시 경로가 작업 폴더가 아닙니다.".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("임시 폴더 확인 실패: {e}")),
    }
}

fn check_disk_space(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetDiskFreeSpaceExW(path: *const u16, available: *mut u64, total: *mut u64, free: *mut u64) -> i32;
        }
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        let mut available = 0;
        if unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut available, std::ptr::null_mut(), std::ptr::null_mut()) } == 0 {
            return Err("저장 공간을 확인할 수 없습니다.".into());
        }
        if available < 16 * 1024 * 1024 { return Err("디스크 공간이 부족합니다. 저장 공간을 확보하세요.".into()); }
    }
    #[cfg(not(windows))]
    let _ = path;
    Ok(())
}

fn same_download(task: &DownloadTask, request: &DownloadRequest, video_id: &str) -> bool {
    ["queued", "preparing", "downloading"].contains(&task.snapshot.status.as_str())
        && task.snapshot.video_id == video_id
        && task.request.media_type == request.media_type && task.request.format == request.format
        && task.request.resolution == request.resolution && task.request.audio_quality == request.audio_quality
        && task.request.output_dir == request.output_dir && task.request.file_name == request.file_name
}

fn download_error(text: &str, code: Option<i32>) -> String {
    let lower = text.to_ascii_lowercase();
    if lower.contains("no space left") || lower.contains("not enough space") || lower.contains("disk full") || lower.contains("errno 28") {
        "디스크 공간이 부족합니다. 저장 공간을 확보한 뒤 다시 시도하세요.".into()
    } else if lower.contains("permission denied") || lower.contains("access is denied") {
        "저장 경로에 접근할 수 없습니다. 폴더 권한을 확인하세요.".into()
    } else if lower.contains("403") || lower.contains("forbidden") {
        "동영상 서버가 요청을 거부했습니다(HTTP 403). 영상의 접근 권한을 확인하세요.".into()
    } else if lower.contains("timed out") || lower.contains("connection") || lower.contains("network") || lower.contains("getaddrinfo") {
        "네트워크 연결에 실패했습니다. 연결 상태를 확인한 뒤 다시 시도하세요.".into()
    } else if lower.contains("unavailable") || lower.contains("unsupported url") {
        "동영상을 사용할 수 없거나 URL을 지원하지 않습니다.".into()
    } else if lower.contains("ffmpeg") {
        "FFmpeg 처리에 실패했습니다. 도구 상태와 저장 공간을 확인하세요.".into()
    } else {
        format!("yt-dlp 작업이 실패했습니다(종료 코드 {code:?}). 도구 상태와 연결을 확인하세요.")
    }
}

fn output_template(request: &DownloadRequest, video_id: &str) -> String {
    let stem = request.file_name.as_deref().unwrap_or("").trim();
    if stem.is_empty() {
        let ext = if request.media_type == "audio" { request.format.as_str() } else { "%(ext)s" };
        return match request.filename_mode.as_deref() {
            Some("title") => format!("%(title).200B.{ext}"),
            Some("id") => format!("{video_id}.{ext}"),
            _ => format!("%(title).200B [{video_id}].{ext}"),
        };
    }
    let safe: String = stem
        .chars()
        .map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c })
        .collect();
    let safe = safe.trim().trim_matches('.');
    let safe = if safe.is_empty() { format!("video-{video_id}") } else { safe.replace('%', "%%") };
    if request.media_type == "audio" {
        format!("{safe}.{}", request.format)
    } else {
        format!("{safe}.%(ext)s")
    }
}

fn video_format_selector(format: &str, resolution: &str) -> String {
    let height = if resolution == "best" { String::new() } else { format!("[height<={resolution}]") };
    match format {
        // High-resolution streams may use VP9 or AV1. FFmpeg can mux them into MP4.
        "mp4" if matches!(resolution, "best" | "2160" | "1440") =>
            format!("bestvideo{height}+bestaudio[ext=m4a]/bestvideo{height}+bestaudio/best{height}[ext=mp4]"),
        // Prefer H.264 video with AAC audio for broad MP4 player compatibility.
        "mp4" => format!("bestvideo{height}[ext=mp4][vcodec^=avc1]+bestaudio[ext=m4a]/best{height}[ext=mp4][acodec^=mp4a]"),
        // Keep WebM video and audio in WebM-compatible containers/codecs.
        _ => format!("bestvideo{height}[ext=webm]+bestaudio[ext=webm]/best{height}[ext=webm]"),
    }
}

fn parse_progress(line: &str, snapshot: &mut DownloadSnapshot) {
    let values: Vec<&str> = line.split('|').collect();
    if values.len() < 5 { return; }
    snapshot.progress = values[0]
        .trim()
        .trim_end_matches('%')
        .parse::<f64>()
        .unwrap_or(snapshot.progress)
        .clamp(0.0, 100.0);
    let optional_value = |value: &str| { let value=value.trim(); if value.is_empty() || value=="NA" { None } else { Some(value.to_string()) } };
    snapshot.speed = optional_value(values[1]);
    snapshot.eta = optional_value(values[2]);
    snapshot.downloaded_bytes = values[3].trim().parse().unwrap_or(snapshot.downloaded_bytes);
    snapshot.total_bytes = values[4].trim().parse().ok();
    snapshot.status = "downloading".into();
}

fn decode_process_line(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn handle_output_line(line: &str, task: &Arc<Mutex<DownloadTask>>) -> bool {
    let Ok(mut task) = task.lock() else { return false };
    if let Some(title) = line.strip_prefix("MAEHWA_TITLE|") {
        task.snapshot.title = title.trim().to_string();
        true
    } else if let Some(path) = line.strip_prefix("MAEHWA_FILE|") {
        task.snapshot.output_path = Some(path.trim().to_string());
        true
    } else if let Some(progress) = line.strip_prefix("MAEHWA_PROGRESS|") {
        parse_progress(progress, &mut task.snapshot);
        true
    } else {
        false
    }
}

fn save_terminal(data_dir: &Path, task: &DownloadTask) {
        let snapshot = &task.snapshot;
        let size = if snapshot.status == "completed" {
            snapshot.output_path.as_deref().and_then(|path| fs::metadata(path).ok()).filter(|m| m.is_file()).map(|m| m.len())
        } else { None };
        let result = connection::insert_download(
            &data_dir.join("maehwa.sqlite3"),
            &snapshot.id,
            &snapshot.title,
            &snapshot.url,
            &snapshot.video_id,
            snapshot.output_path.as_deref(),
            &snapshot.media_type,
            &snapshot.format,
            &snapshot.resolution,
            size,
            &snapshot.status,
            snapshot.error.as_deref(),
        );
        if result.is_err() { audit::write(data_dir, "ERROR", "download", "다운로드 결과를 데이터베이스에 저장하지 못했습니다."); }
}

fn finish_before_spawn(manager: &DownloadManager, data_dir: &Path, task: &Arc<Mutex<DownloadTask>>, error: String) {
    if manager.shutting_down.load(std::sync::atomic::Ordering::SeqCst) { return; }
    if let Ok(mut task) = task.lock() {
        if task.cancelled {
            task.snapshot.status = "cancelled".into();
            task.snapshot.error = Some("사용자가 작업을 취소했습니다.".into());
        } else {
            task.snapshot.status = "failed".into();
            task.snapshot.error = Some(error);
        }
        save_terminal(data_dir, &task);
    }
}

pub fn add(
    app: AppHandle,
    manager: &DownloadManager,
    data_dir: PathBuf,
    settings: AppSettings,
    mut request: DownloadRequest,
) -> Result<DownloadSnapshot, String> {
    validate_request(&request)?;
    let video_id = youtube::extract_video_id(&request.url)?;
    let output = choose_output(&request, &settings)?;
    check_disk_space(&output)?;
    request.url = format!("https://www.youtube.com/watch?v={video_id}");
    request.output_dir = Some(output.to_string_lossy().into_owned());
    let mut tasks = manager.tasks.lock().map_err(|_| "대기열 잠금 오류")?;
    if tasks.iter().any(|job| job.lock().map(|task| same_download(&task, &request, &video_id)).unwrap_or(false)) {
        return Err("같은 동영상과 옵션의 다운로드가 이미 대기 중이거나 실행 중입니다.".into());
    }
    let job = Arc::new(Mutex::new(DownloadTask {
        snapshot: DownloadSnapshot {
            id: now_id(),
            title: "대기 중".into(),
            url: request.url.clone(),
            video_id,
            media_type: request.media_type.clone(),
            format: request.format.clone(),
            resolution: if request.media_type == "audio" { request.audio_quality.clone() } else { request.resolution.clone() },
            status: "queued".into(),
            progress: 0.0,
            speed: None,
            eta: None,
            downloaded_bytes: 0,
            total_bytes: None,
            output_path: Some(output.to_string_lossy().into_owned()),
            error: None,
        },
        request,
        process: None,
        cancelled: false,
    }));
    let task = job.lock().map_err(|_| "작업 잠금 오류")?;
    let snapshot = task.snapshot();
    let db = data_dir.join("maehwa.sqlite3");
    connection::insert_download(&db, &snapshot.id, &snapshot.title, &snapshot.url, &snapshot.video_id, snapshot.output_path.as_deref(), &snapshot.media_type, &snapshot.format, &snapshot.resolution, None, "queued", None)?;
    if let Err(error) = queue::save_request(&db, &snapshot.id, &task.request) {
        let _ = connection::update_download_status(&db, &snapshot.id, "failed", Some("대기열 요청 저장 실패"));
        return Err(error);
    }
    drop(task);
    tasks.push(job);
    drop(tasks);
    audit::write(&data_dir, "INFO", "download", "다운로드 작업이 대기열에 추가되었습니다.");
    schedule(app, manager.clone(), data_dir, settings);
    Ok(snapshot)
}

fn reserve_slots(manager: &DownloadManager) -> Vec<Arc<Mutex<DownloadTask>>> {
    if manager.shutting_down.load(std::sync::atomic::Ordering::SeqCst) { return Vec::new(); }
    let limit = manager.limit();
    {
        let Ok(tasks) = manager.tasks.lock() else { return Vec::new() };
        let active = tasks
            .iter()
            .filter(|job| job.lock().map(|j| ["preparing", "downloading"].contains(&j.snapshot.status.as_str())).unwrap_or(false))
            .count();
        let mut slots = limit.saturating_sub(active);
        let mut ready = Vec::new();
        for job in tasks.iter() {
            if slots == 0 { break; }
            if let Ok(mut task) = job.lock() {
                if task.snapshot.status == "queued" {
                    task.snapshot.status = "preparing".into();
                    ready.push(Arc::clone(job));
                    slots -= 1;
                }
            }
        }
        ready
    }
}

pub fn schedule(app: AppHandle, manager: DownloadManager, data_dir: PathBuf, settings: AppSettings) {
    let selected = reserve_slots(&manager);
    let _ = app.emit("download-queue-changed", ());
    let mut skipped = false;
    for job in selected {
        let saved = job.lock().map_err(|_| "작업 잠금 오류".to_string()).and_then(|task|
            connection::update_download_status(&data_dir.join("maehwa.sqlite3"), &task.snapshot.id, "preparing", None));
        if saved.is_err() {
            finish_before_spawn(&manager, &data_dir, &job, "대기열 상태를 저장하지 못했습니다.".into());
            skipped = true;
            continue;
        }
        let app = app.clone();
        let manager = manager.clone();
        let data_dir = data_dir.clone();
        let settings = settings.clone();
        thread::spawn(move || run_job(app, manager, data_dir, settings, job));
    }
    if skipped { schedule(app, manager, data_dir, settings); }
}

fn schedule_next(app: AppHandle, manager: DownloadManager, data_dir: PathBuf, settings: AppSettings) {
    schedule(app, manager, data_dir, settings);
}

fn run_job(app: AppHandle, manager: DownloadManager, data_dir: PathBuf, settings: AppSettings, job: Arc<Mutex<DownloadTask>>) {
    let (request, video_id, output, was_cancelled) = match job.lock() {
        Ok(task) => (
            task.request.clone(),
            task.snapshot.video_id.clone(),
            PathBuf::from(task.request.output_dir.as_deref().unwrap_or("")),
            task.cancelled,
        ),
        Err(_) => return,
    };
    if was_cancelled {
        if manager.shutting_down.load(std::sync::atomic::Ordering::SeqCst) { return; }
        finish_before_spawn(&manager, &data_dir, &job, "작업이 취소되었습니다.".into());
        schedule_next(app, manager, data_dir, settings);
        return;
    }
    let ytdlp = match process::find_executable_with_app_dir(settings.ytdlp_path.as_deref(), "yt-dlp", &data_dir.join("bin")) {
        Ok(path) => path,
        Err(error) => {
            finish_before_spawn(&manager, &data_dir, &job, error);
            schedule_next(app, manager, data_dir, settings);
            return;
        }
    };
    let ffmpeg = match process::find_executable_with_app_dir(settings.ffmpeg_path.as_deref(), "ffmpeg", &data_dir.join("bin")) {
        Ok(path) => path,
        Err(_) => {
            finish_before_spawn(&manager, &data_dir, &job, "FFmpeg를 찾지 못했습니다. 영상 병합과 오디오 추출에 필요하므로 설정 경로나 앱 도구 폴더에 설치하세요.".into());
            schedule_next(app, manager, data_dir, settings);
            return;
        }
    };

    let id = match job.lock() { Ok(task) => task.snapshot.id.clone(), Err(_) => return };
    let setup = (|| -> Result<PathBuf, String> {
        check_disk_space(&output)?;
        clean_work_dir(&output, &id)?;
        let work = work_dir(&output, &id)?;
        fs::create_dir(&work).map_err(|e| format!("임시 폴더 생성 실패: {e}"))?;
        Ok(work)
    })();
    let work = match setup {
        Ok(work) => work,
        Err(error) => {
            finish_before_spawn(&manager, &data_dir, &job, error);
            schedule_next(app, manager, data_dir, settings);
            return;
        }
    };

    let mut command = Command::new(ytdlp);
    process::hide_console(&mut command);
    command
        .arg("--no-playlist")
        .arg("--newline")
        .arg("--no-colors")
        .arg("--no-overwrites")
        .arg("--progress")
        .arg("--progress-delta")
        .arg("0.2")
        .arg("--ffmpeg-location")
        .arg(ffmpeg)
        .arg("--progress-template")
        .arg("download:MAEHWA_PROGRESS|%(progress._percent_str)s|%(progress._speed_str)s|%(progress._eta_str)s|%(progress.downloaded_bytes)s|%(progress.total_bytes_estimate)s")
        .arg("--print")
        .arg("before_dl:MAEHWA_TITLE|%(title)s")
        .arg("--print")
        .arg("after_move:MAEHWA_FILE|%(filepath)s")
        .arg("--output")
        .arg(output_template(&request, &video_id))
        .arg("--paths").arg(format!("home:{}", output.display()))
        .arg("--paths").arg(format!("temp:{}", work.display()))
        .arg("--no-warnings")
        .arg("--encoding")
        .arg("utf-8")
        .env("PYTHONIOENCODING", "utf-8")
        .env("PYTHONUTF8", "1");
    command.arg("--proxy").arg(settings.proxy().unwrap_or(""));
    if request.media_type == "video" {
        let format = video_format_selector(&request.format, &request.resolution);
        command.arg("--format").arg(format).arg("--merge-output-format").arg(&request.format);
    } else {
        command.arg("--extract-audio").arg("--audio-format").arg(&request.format).arg("--audio-quality").arg(&request.audio_quality);
    }
    command.arg(&request.url).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut task_guard = match job.lock() { Ok(task) => task, Err(_) => return };
    if task_guard.cancelled || manager.shutting_down.load(std::sync::atomic::Ordering::SeqCst) {
        drop(task_guard);
        let _ = clean_work_dir(&output, &id);
        if !manager.shutting_down.load(std::sync::atomic::Ordering::SeqCst) {
            finish_before_spawn(&manager, &data_dir, &job, "작업이 취소되었습니다.".into());
            schedule_next(app, manager, data_dir, settings);
        }
        return;
    }
    if connection::update_download_status(&data_dir.join("maehwa.sqlite3"), &task_guard.snapshot.id, "downloading", None).is_err() {
        drop(task_guard);
        let _ = clean_work_dir(&output, &id);
        finish_before_spawn(&manager, &data_dir, &job, "다운로드 상태를 저장하지 못했습니다.".into());
        schedule_next(app, manager, data_dir, settings);
        return;
    }
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => {
            drop(task_guard);
            let _ = clean_work_dir(&output, &id);
            finish_before_spawn(&manager, &data_dir, &job, format!("yt-dlp 실행 실패: {error}"));
            schedule_next(app, manager, data_dir, settings);
            return;
        }
    };
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let child = match process::ProcessTree::attach(child) {
        Ok(tree) => Arc::new(Mutex::new(tree)),
        Err(error) => {
            drop(task_guard);
            let _ = clean_work_dir(&output, &id);
            finish_before_spawn(&manager, &data_dir, &job, format!("다운로드 프로세스 관리 실패: {error}"));
            schedule_next(app, manager, data_dir, settings);
            return;
        }
    };
    task_guard.process = Some(Arc::clone(&child));
    drop(task_guard);
    let stderr_text = Arc::new(Mutex::new(String::new()));
    let stderr_copy = Arc::clone(&stderr_text);
    let stderr_job = Arc::clone(&job);
    let stderr_app = app.clone();
    let stderr_thread = thread::spawn(move || {
        if let Some(mut stream) = stderr {
            let mut text = String::new();
            let mut reader = BufReader::new(&mut stream);
            let mut bytes = Vec::new();
            loop {
                bytes.clear();
                match reader.read_until(b'\n', &mut bytes) {
                    Ok(0) => break,
                    Ok(_) => {
                        let line = decode_process_line(&bytes);
                        if handle_output_line(&line, &stderr_job) {
                            let _ = stderr_app.emit("download-queue-changed", ());
                            continue;
                        }
                        if text.len() < 12_000 { text.push_str(&line); }
                    }
                    Err(error) => {
                        if text.len() < 12_000 { text.push_str(&format!("\n[stderr read error: {error}]")); }
                        break;
                    }
                }
            }
            if let Ok(mut output) = stderr_copy.lock() { *output = text; }
        }
    });
    if let Some(stdout) = stdout {
        let mut reader = BufReader::new(stdout);
        let mut bytes = Vec::new();
        loop {
            bytes.clear();
            match reader.read_until(b'\n', &mut bytes) {
                Ok(0) => break,
                Ok(_) => {
                    if handle_output_line(&decode_process_line(&bytes), &job) {
                        let _ = app.emit("download-queue-changed", ());
                    }
                }
                Err(error) => {
                    if let Ok(mut task) = job.lock() { task.snapshot.error = Some(format!("yt-dlp 출력 스트림 읽기 실패: {error}")); }
                    break;
                }
            }
        }
    }
    let result = loop {
        let state = match child.lock() {
            Ok(mut child) => child.try_wait().map_err(|e| e.to_string()),
            Err(_) => Err("프로세스 잠금 오류".to_string()),
        };
        match state {
            Ok(Some(status)) => break Ok(status),
            Ok(None) => thread::sleep(std::time::Duration::from_millis(80)),
            Err(error) => break Err(error),
        }
    };
    let _ = stderr_thread.join();
    // Ensure any remaining FFmpeg children have exited before removing work files.
    if let Ok(mut tree) = child.lock() { let _ = tree.kill(); }
    drop(child);
    if clean_work_dir(&output, &id).is_err() {
        audit::write(&data_dir, "WARN", "download", "다운로드 임시 폴더를 정리하지 못했습니다.");
    }
    if let Ok(mut task) = job.lock() {
        task.process = None;
        let was_cancelled = task.cancelled;
        match result {
            Ok(status) if status.success() && !was_cancelled && task.snapshot.output_path.as_deref().is_some_and(|p| Path::new(p).is_file()) => {
                task.snapshot.status = "completed".into();
                task.snapshot.progress = 100.0;
                task.snapshot.speed = None;
                task.snapshot.eta = None;
                if let Some(path) = task.snapshot.output_path.as_deref() {
                    if let Ok(metadata) = fs::metadata(path) {
                        if metadata.is_file() {
                            task.snapshot.downloaded_bytes = metadata.len();
                            task.snapshot.total_bytes = Some(metadata.len());
                        }
                    }
                }
            }
            Ok(status) if status.success() && !was_cancelled => {
                task.snapshot.status = "failed".into();
                task.snapshot.error = Some("yt-dlp가 완료 파일을 반환하지 않았습니다.".into());
            }
            Ok(_) if was_cancelled => {
                task.snapshot.status = "cancelled".into();
                task.snapshot.error = Some("사용자가 작업을 취소했습니다.".into());
            }
            Ok(status) => {
                task.snapshot.status = "failed".into();
                let text = stderr_text.lock().map(|v| v.trim().to_string()).unwrap_or_default();
                task.snapshot.error = Some(download_error(&text, status.code()));
            }
            Err(error) => {
                task.snapshot.status = if was_cancelled { "cancelled" } else { "failed" }.into();
                task.snapshot.error = Some(error);
            }
        }
        if !(manager.shutting_down.load(std::sync::atomic::Ordering::SeqCst) && task.cancelled) {
            save_terminal(&data_dir, &task);
        }
    }
    if manager.shutting_down.load(std::sync::atomic::Ordering::SeqCst) && job.lock().map(|t| t.cancelled).unwrap_or(true) { return; }
    if let Ok(task) = job.lock() {
        audit::write(&data_dir, if task.snapshot.status == "failed" { "WARN" } else { "INFO" },
            "download", &format!("다운로드 작업 상태 {}", task.snapshot.status));
    }
    schedule_next(app, manager, data_dir, settings);
}

pub fn restore(manager: &DownloadManager, data_dir: &Path) -> Result<(), String> {
    let db = data_dir.join("maehwa.sqlite3");
    let saved = queue::recover(&db)?;
    let mut tasks = manager.tasks.lock().map_err(|_| "대기열 잠금 오류")?;
    for row in saved {
        let valid = valid_task_id(&row.id) && validate_request(&row.request).is_ok()
            && youtube::extract_video_id(&row.request.url).is_ok()
            && row.request.output_dir.as_deref().is_some_and(|p| Path::new(p).is_absolute());
        if !valid {
            connection::update_download_status(&db, &row.id, "failed", Some("저장된 다운로드 요청이 올바르지 않습니다."))?;
            continue;
        }
        let video_id = youtube::extract_video_id(&row.request.url)?;
        let request = row.request;
        let snapshot = DownloadSnapshot {
            id: row.id, title: row.title, url: request.url.clone(), video_id,
            media_type: request.media_type.clone(), format: request.format.clone(),
            resolution: if request.media_type == "audio" { request.audio_quality.clone() } else { request.resolution.clone() },
            status: "queued".into(), progress: 0.0, speed: None, eta: None,
            downloaded_bytes: 0, total_bytes: None, output_path: request.output_dir.clone(), error: None,
        };
        tasks.push(Arc::new(Mutex::new(DownloadTask { snapshot, request, process: None, cancelled: false })));
    }
    Ok(())
}

pub fn persist_order(manager: &DownloadManager, data_dir: &Path) -> Result<(), String> {
    let tasks = manager.tasks.lock().map_err(|_| "대기열 잠금 오류")?;
    let ids = tasks.iter().filter_map(|t| t.lock().ok().map(|t| t.snapshot.id.clone())).collect::<Vec<_>>();
    queue::save_order(&data_dir.join("maehwa.sqlite3"), &ids)
}

pub fn cancel(manager: &DownloadManager, id: &str, data_dir: &Path) -> Result<(), String> {
    let tasks = manager.tasks.lock().map_err(|_| "대기열 잠금 오류")?;
    let job = tasks.iter().find(|j| j.lock().map(|t| t.snapshot.id == id).unwrap_or(false)).ok_or("다운로드 작업을 찾을 수 없습니다.")?;
    let mut task = job.lock().map_err(|_| "작업 잠금 오류")?;
    if task.snapshot.status == "queued" {
        connection::update_download_status(&data_dir.join("maehwa.sqlite3"), id, "cancelled", Some("사용자가 작업을 취소했습니다."))?;
        task.cancelled = true;
        task.snapshot.status = "cancelled".into();
        task.snapshot.error = Some("사용자가 작업을 취소했습니다.".into());
        return Ok(());
    }
    if ["preparing", "downloading"].contains(&task.snapshot.status.as_str()) {
        if let Some(child) = &task.process {
            let mut child = child.lock().map_err(|_| "프로세스 잠금 오류")?;
            if child.try_wait().map_err(|e| e.to_string())?.is_some() { return Err("다운로드가 마무리되고 있습니다.".into()); }
            child.kill().map_err(|e| format!("다운로드 취소 실패: {e}"))?;
        }
        task.cancelled = true;
        return Ok(());
    }
    Err("현재 작업을 취소할 수 없습니다.".into())
}

pub fn snapshot(manager: &DownloadManager) -> Result<Vec<DownloadSnapshot>, String> {
    manager.tasks.lock().map_err(|_| "대기열 잠금 오류".into()).map(|tasks| tasks.iter().filter_map(|task| task.lock().ok().map(|j| j.snapshot())).collect())
}

pub fn remove(manager: &DownloadManager, id: &str, data_dir: &Path) -> Result<(), String> {
    let mut tasks = manager.tasks.lock().map_err(|_| "대기열 잠금 오류")?;
    let index = tasks.iter().position(|task| task.lock().map(|j| j.snapshot.id == id).unwrap_or(false)).ok_or("다운로드 작업을 찾을 수 없습니다.")?;
    let status = tasks[index].lock().map_err(|_| "작업 잠금 오류")?.snapshot.status.clone();
    if ["preparing", "downloading"].contains(&status.as_str()) { return Err("실행 중인 작업은 먼저 취소해야 합니다.".into()); }
    if status == "queued" {
        connection::update_download_status(&data_dir.join("maehwa.sqlite3"), id, "cancelled", Some("대기열에서 제거했습니다."))?;
    }
    tasks.remove(index);
    Ok(())
}

pub fn retry(manager: &DownloadManager, id: &str, data_dir: &Path) -> Result<(), String> {
    let tasks = manager.tasks.lock().map_err(|_| "대기열 잠금 오류")?;
    let job = tasks.iter().find(|j| j.lock().map(|t| t.snapshot.id == id).unwrap_or(false)).ok_or("다운로드 작업을 찾을 수 없습니다.")?;
    let (request, video_id) = {
        let task = job.lock().map_err(|_| "작업 잠금 오류")?;
        (task.request.clone(), task.snapshot.video_id.clone())
    };
    if tasks.iter().any(|other| other.lock().map(|t| t.snapshot.id != id && same_download(&t, &request, &video_id)).unwrap_or(false)) {
        return Err("같은 다운로드가 이미 대기 중이거나 실행 중입니다.".into());
    }
    let mut task = job.lock().map_err(|_| "작업 잠금 오류")?;
    if task.snapshot.status != "failed" && task.snapshot.status != "cancelled" { return Err("실패 또는 취소된 작업만 다시 시도할 수 있습니다.".into()); }
    connection::update_download_status(&data_dir.join("maehwa.sqlite3"), id, "queued", None)?;
    task.snapshot.status = "queued".into();
    task.snapshot.progress = 0.0;
    task.snapshot.error = None;
    task.snapshot.downloaded_bytes = 0;
    task.snapshot.total_bytes = None;
    task.snapshot.speed = None;
    task.snapshot.eta = None;
    task.snapshot.output_path = task.request.output_dir.clone();
    task.cancelled = false;
    Ok(())
}

pub fn move_queue(manager: &DownloadManager, id: &str, direction: &str) -> Result<(), String> {
    let mut tasks = manager.tasks.lock().map_err(|_| "대기열 잠금 오류")?;
    let index = tasks.iter().position(|task| task.lock().map(|j| j.snapshot.id == id && j.snapshot.status == "queued").unwrap_or(false)).ok_or("대기 중인 작업을 찾을 수 없습니다.")?;
    let destination = match direction { "up" => index.saturating_sub(1), "down" => (index + 1).min(tasks.len().saturating_sub(1)), _ => return Err("순서 이동 방향이 올바르지 않습니다.".into()) };
    let task = tasks.remove(index);
    tasks.insert(destination, task);
    Ok(())
}

pub fn shutdown(manager: &DownloadManager, data_dir: &Path) {
    manager.shutting_down.store(true, std::sync::atomic::Ordering::SeqCst);
    let tasks = manager.tasks.lock().map(|jobs| jobs.clone()).unwrap_or_default();
    for job in tasks {
        if let Ok(mut task) = job.lock() {
            if ["queued", "preparing", "downloading"].contains(&task.snapshot.status.as_str()) {
                task.cancelled = true;
                if let Some(child) = &task.process { if let Ok(mut child) = child.lock() { let _ = child.kill(); let _ = child.wait(); } }
                let _ = connection::update_download_status(&data_dir.join("maehwa.sqlite3"), &task.snapshot.id, "queued", None);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(dir: &Path) -> DownloadRequest {
        DownloadRequest { url: "https://www.youtube.com/watch?v=abcdefghijk".into(),
            media_type: "video".into(), format: "mp4".into(), resolution: "720".into(),
            audio_quality: "0".into(), output_dir: Some(dir.to_string_lossy().into_owned()), file_name: None, filename_mode: None }
    }

    fn test_task(id: &str, dir: &Path) -> Arc<Mutex<DownloadTask>> {
        let req = request(dir);
        Arc::new(Mutex::new(DownloadTask {
            snapshot: DownloadSnapshot { id: id.into(), title: "test".into(), url: req.url.clone(),
                video_id: "abcdefghijk".into(), media_type: "video".into(), format: "mp4".into(),
                resolution: "720".into(), status: "queued".into(), progress: 0.0, speed: None,
                eta: None, downloaded_bytes: 0, total_bytes: None, output_path: req.output_dir.clone(), error: None },
            request: req, process: None, cancelled: false,
        }))
    }

    #[test]
    fn concurrent_reservations_respect_limit() {
        let manager = DownloadManager::new(2);
        for i in 0..8 { manager.tasks.lock().unwrap().push(test_task(&format!("dl-1-{i}"), Path::new("."))); }
        let mut threads = Vec::new();
        for _ in 0..8 {
            let manager = manager.clone();
            threads.push(thread::spawn(move || reserve_slots(&manager).len()));
        }
        assert_eq!(threads.into_iter().map(|t| t.join().unwrap()).sum::<usize>(), 2);
        manager.set_limit(1);
        assert!(reserve_slots(&manager).is_empty());
    }

    #[test]
    fn cancellation_retry_and_duplicate_detection() {
        let dir = std::env::temp_dir().join(now_id());
        fs::create_dir(&dir).unwrap();
        let db = dir.join("maehwa.sqlite3");
        connection::initialize(&db).unwrap();
        connection::insert_download(&db, "dl-1-1", "test", "https://youtu.be/abcdefghijk",
            "abcdefghijk", None, "video", "mp4", "720", None, "queued", None).unwrap();
        let manager = DownloadManager::new(1);
        let task = test_task("dl-1-1", Path::new("."));
        manager.tasks.lock().unwrap().push(task.clone());
        assert!(same_download(&task.lock().unwrap(), &request(Path::new(".")), "abcdefghijk"));
        cancel(&manager, "dl-1-1", &dir).unwrap();
        assert_eq!(task.lock().unwrap().snapshot.status, "cancelled");
        retry(&manager, "dl-1-1", &dir).unwrap();
        assert_eq!(task.lock().unwrap().snapshot.status, "queued");
        assert!(!task.lock().unwrap().cancelled);
        assert!(retry(&manager, "dl-1-1", &dir).is_err());
        task.lock().unwrap().snapshot.status = "failed".into();
        manager.tasks.lock().unwrap().push(test_task("dl-1-2", Path::new(".")));
        assert!(retry(&manager, "dl-1-1", &dir).is_err());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn restart_restores_requests_and_order_without_restoring_terminal_jobs() {
        let dir = std::env::temp_dir().join(now_id());
        fs::create_dir(&dir).unwrap();
        let db = dir.join("maehwa.sqlite3");
        connection::initialize(&db).unwrap();
        for (id, status) in [("dl-1-1", "downloading"), ("dl-1-2", "queued"), ("dl-1-3", "completed")] {
            let req = request(&dir);
            connection::insert_download(&db, id, "test", &req.url, "abcdefghijk",
                req.output_dir.as_deref(), "video", "mp4", "720", None, status, None).unwrap();
            queue::save_request(&db, id, &req).unwrap();
        }
        queue::save_order(&db, &["dl-1-2".into(), "dl-1-1".into()]).unwrap();
        connection::initialize(&db).unwrap();
        let restored = DownloadManager::new(1);
        restore(&restored, &dir).unwrap();
        let rows = snapshot(&restored).unwrap();
        assert_eq!(rows.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["dl-1-2", "dl-1-1"]);
        assert!(rows.iter().all(|r| r.status == "queued"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn cleanup_only_removes_the_owned_work_directory() {
        let dir = std::env::temp_dir().join(now_id());
        fs::create_dir(&dir).unwrap();
        let work = work_dir(&dir, "dl-1-1").unwrap();
        fs::create_dir(&work).unwrap();
        fs::write(work.join("part"), b"partial").unwrap();
        fs::write(dir.join("keep.mp4"), b"complete").unwrap();
        assert!(clean_work_dir(&dir, "../").is_err());
        clean_work_dir(&dir, "dl-1-1").unwrap();
        assert!(!work.exists());
        assert!(dir.join("keep.mp4").exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn external_errors_do_not_expose_process_output() {
        assert!(download_error("OSError: No space left on device", Some(1)).contains("디스크"));
        assert!(download_error("Connection timed out https://example.com/?token=secret", Some(1)).contains("네트워크"));
        assert!(!download_error("unexpected https://example.com/?token=secret", Some(1)).contains("secret"));
        assert!(download_error("HTTP Error 403: Forbidden", Some(1)).contains("403"));
    }

    #[test]
    fn parses_real_progress_template_fields() {
        let mut snapshot = DownloadSnapshot {
            id: "test".into(), title: "title".into(), url: "url".into(), video_id: "abcdefghijk".into(),
            media_type: "video".into(), format: "mp4".into(), resolution: "720".into(), status: "preparing".into(),
            progress: 0.0, speed: None, eta: None, downloaded_bytes: 0, total_bytes: None, output_path: None, error: None,
        };
        parse_progress(" 42.5%|1.2MiB/s|00:14|524288|1234567", &mut snapshot);
        assert_eq!(snapshot.status, "downloading");
        assert_eq!(snapshot.progress, 42.5);
        assert_eq!(snapshot.downloaded_bytes, 524288);
        assert_eq!(snapshot.total_bytes, Some(1234567));
    }

    #[test]
    fn process_output_with_non_utf8_bytes_is_still_decoded_and_drained() {
        let decoded = decode_process_line(&[b'M', b'A', 0xff, b'\n']);
        assert!(decoded.starts_with("MA"));
        assert!(decoded.contains('\u{fffd}'));
        assert!(decoded.ends_with('\n'));
    }

    #[test]
    fn rejects_invalid_format_and_sanitizes_file_names() {
        let request = DownloadRequest { url: "https://youtu.be/abcdefghijk".into(), media_type: "video".into(), format: "exe".into(), resolution: "720".into(), audio_quality: "0".into(), output_dir: None, file_name: None, filename_mode: None };
        assert!(validate_request(&request).is_err());
        let mut safe_request = request;
        safe_request.format = "mp4".into();
        safe_request.file_name = Some("..\\unsafe/name".into());
        assert_eq!(output_template(&safe_request, "abcdefghijk"), "_unsafe_name.%(ext)s");
    }

    #[test]
    fn automatic_filename_modes_respect_explicit_names() {
        let mut req = request(Path::new("."));
        req.filename_mode = Some("title".into());
        assert_eq!(output_template(&req, "abcdefghijk"), "%(title).200B.%(ext)s");
        req.filename_mode = Some("id".into());
        assert_eq!(output_template(&req, "abcdefghijk"), "abcdefghijk.%(ext)s");
        req.file_name = Some("custom".into());
        assert_eq!(output_template(&req, "abcdefghijk"), "custom.%(ext)s");
    }

    #[test]
    fn video_format_selection_matches_container_and_prefers_compatible_mp4_codecs() {
        assert_eq!(video_format_selector("mp4", "best"), "bestvideo+bestaudio[ext=m4a]/bestvideo+bestaudio/best[ext=mp4]");
        assert_eq!(video_format_selector("mp4", "2160"), "bestvideo[height<=2160]+bestaudio[ext=m4a]/bestvideo[height<=2160]+bestaudio/best[height<=2160][ext=mp4]");
        assert_eq!(video_format_selector("mp4", "720"), "bestvideo[height<=720][ext=mp4][vcodec^=avc1]+bestaudio[ext=m4a]/best[height<=720][ext=mp4][acodec^=mp4a]");
        assert_eq!(video_format_selector("webm", "1080"), "bestvideo[height<=1080][ext=webm]+bestaudio[ext=webm]/best[height<=1080][ext=webm]");
    }
}
