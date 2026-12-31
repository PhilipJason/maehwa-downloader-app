use tauri::State;
use crate::{AppState, services::{ytdlp, ffmpeg}};
fn effective_path(configured:Option<String>,data_dir:&std::path::Path,name:&str)->Option<String>{configured.or_else(||{let bin=data_dir.join("bin");for file in if cfg!(windows){vec![format!("{name}.exe"),name.to_string()]}else{vec![name.to_string()]}{let candidate=bin.join(file);if candidate.is_file(){return Some(candidate.to_string_lossy().into_owned())}}None})}
#[tauri::command] pub async fn check_ytdlp(state: State<'_, AppState>) -> Result<crate::models::tool_status::ToolStatus, String> { let configured = state.settings.lock().map_err(|_| "설정 잠금 오류")?.ytdlp_path.clone();let path=effective_path(configured,&state.data_dir,"yt-dlp"); let status = tauri::async_runtime::spawn_blocking(move || ytdlp::check(path.as_deref())).await.map_err(|e| e.to_string())?; state.log(if status.status == "ready" { "INFO" } else { "WARN" }, "tool", &format!("yt-dlp check: {}", status.status)); Ok(status) }
#[tauri::command] pub async fn check_ffmpeg(state: State<'_, AppState>) -> Result<crate::models::tool_status::ToolStatus, String> { let configured = state.settings.lock().map_err(|_| "설정 잠금 오류")?.ffmpeg_path.clone();let path=effective_path(configured,&state.data_dir,"ffmpeg"); let status = tauri::async_runtime::spawn_blocking(move || ffmpeg::check(path.as_deref())).await.map_err(|e| e.to_string())?; state.log(if status.status == "ready" { "INFO" } else { "WARN" }, "tool", &format!("FFmpeg check: {}", status.status)); Ok(status) }

#[tauri::command]
pub async fn install_or_update_tools(state: State<'_, AppState>) -> Result<String, String> {
    let data_dir = state.data_dir.clone();
    let proxy = state.settings.lock().map_err(|_| "설정 잠금 오류")?.proxy().map(str::to_owned);
    let (ytdlp_path, ffmpeg_path) = tauri::async_runtime::spawn_blocking(move || crate::services::tool_installer::install_with_proxy(&data_dir, proxy.as_deref())).await.map_err(|e| e.to_string())??;
    let mut settings = state.settings.lock().map_err(|_| "설정 잠금 오류")?;
    settings.ytdlp_path = Some(ytdlp_path);
    settings.ffmpeg_path = Some(ffmpeg_path);
    settings.validate()?;
    settings.save(&state.data_dir)?;
    drop(settings);
    state.log("INFO", "tool", "yt-dlp and LGPL FFmpeg installed or updated from upstream releases");
    Ok("yt-dlp와 FFmpeg 설치 및 버전 확인을 마쳤습니다.".into())
}

#[tauri::command]
pub async fn check_ffprobe(state: State<'_, AppState>) -> Result<crate::models::tool_status::ToolStatus, String> {
    let configured = state.settings.lock().map_err(|_| "설정 잠금 오류")?.ffmpeg_path.clone();
    let path = effective_path(configured, &state.data_dir, "ffmpeg");
    tauri::async_runtime::spawn_blocking(move || {
        use crate::models::tool_status::ToolStatus;
        use std::path::PathBuf;
        let probe = if let Some(ffmpeg) = path {
            PathBuf::from(ffmpeg).with_file_name(if cfg!(windows) { "ffprobe.exe" } else { "ffprobe" })
        } else {
            match crate::services::process::find_executable(None, "ffprobe") {
                Ok(path) => path,
                Err(error) => return ToolStatus { name: "FFprobe".into(), installed: false, executable_path: None, version: None, status: "missing".into(), error: Some(error) },
            }
        };
        if !probe.is_file() { return ToolStatus { name: "FFprobe".into(), installed: false, executable_path: Some(probe.to_string_lossy().into_owned()), version: None, status: "missing".into(), error: Some("FFmpeg와 같은 폴더에 ffprobe가 없습니다.".into()) }; }
        match crate::services::process::run_version(&probe, "-version") {
            Ok(version) => ToolStatus { name: "FFprobe".into(), installed: true, executable_path: Some(probe.to_string_lossy().into_owned()), version: Some(version), status: "ready".into(), error: None },
            Err(error) => ToolStatus { name: "FFprobe".into(), installed: true, executable_path: Some(probe.to_string_lossy().into_owned()), version: None, status: "error".into(), error: Some(error) },
        }
    }).await.map_err(|_| "FFprobe 확인 작업 실패".into())
}