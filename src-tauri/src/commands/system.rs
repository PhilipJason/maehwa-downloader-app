use serde::Serialize;
use tauri::{AppHandle, State};
use crate::AppState;
#[derive(Serialize)] #[serde(rename_all="camelCase")] pub struct SystemInfo { os: String, arch: String, app_data_dir: String, download_dir: Option<String> }
#[tauri::command] pub fn get_system_info(app: AppHandle, state: State<'_, AppState>) -> Result<SystemInfo, String> { let info = SystemInfo { os: format!("{} {}", std::env::consts::OS, os_version()), arch: std::env::consts::ARCH.into(), app_data_dir: state.data_dir.to_string_lossy().into_owned(), download_dir: dirs::download_dir().map(|p|p.to_string_lossy().into_owned()) }; let _ = app; Ok(info) }
fn os_version() -> String { if cfg!(windows) { "Windows".into() } else { "".into() } }
#[tauri::command] pub fn get_app_version(app: AppHandle) -> String { app.package_info().version.to_string() }

#[tauri::command]
pub fn get_open_source_notices() -> &'static str {
    include_str!("../../resources/tools/THIRD_PARTY_NOTICES.txt")
}
#[tauri::command]
pub fn get_license_text(name: String, app: AppHandle, state: State<'_, AppState>) -> Result<String, String> {
    use tauri::Manager;
    let file = match name.as_str() {
        "ytdlp" => "yt-dlp-license.txt",
        "ytdlp_dependencies" => "yt-dlp-third-party-licenses.txt",
        "ffmpeg" => "ffmpeg-LICENSE.txt",
        _ => return Err("지원하지 않는 라이선스입니다.".into()),
    };
    let mut candidates = vec![state.data_dir.join("bin").join("licenses").join(file)];
    if let Ok(root) = app.path().resource_dir() {
        candidates.push(root.join("resources/tools/licenses").join(file));
        candidates.push(root.join("tools/licenses").join(file));
    }
    candidates.into_iter().find_map(|path| std::fs::read_to_string(path).ok())
        .ok_or_else(|| "라이선스 파일을 찾을 수 없습니다.".into())
}
