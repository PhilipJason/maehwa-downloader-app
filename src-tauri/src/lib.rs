mod commands;
mod database;
mod models;
mod services;

use std::{fs::{self, OpenOptions}, io::Write, path::PathBuf, sync::Mutex};
use tauri::Manager;
use models::app_settings::AppSettings;
use models::download::DownloadManager;

pub struct AppState {
    pub data_dir: PathBuf,
    pub settings: Mutex<AppSettings>,
    pub logger: Mutex<fs::File>,
    pub downloads: DownloadManager,
}

impl AppState {
    pub fn log(&self, level: &str, category: &str, message: &str) {
        let safe = services::audit::sanitize(message);
        let level = services::audit::sanitize(level);
        let category = services::audit::sanitize(category);
        if let Ok(mut file) = self.logger.lock() { let _ = writeln!(file, "{} [{}] [{}] {}", chrono_free_now(), level, category, safe); }
        let _ = database::connection::insert_log(&self.data_dir.join("maehwa.sqlite3"), &level, &category, &safe);
    }
}

fn chrono_free_now() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs().to_string()).unwrap_or_else(|_| "unknown".into())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            fs::create_dir_all(&data_dir)?;
            let log_path = data_dir.join("app.log");
            let logger = OpenOptions::new().create(true).append(true).open(log_path)?;
            let settings_path = data_dir.join("settings.json");
            let settings = match AppSettings::load(&settings_path) {
                Ok(settings) => settings,
                Err(error) => {
                    use std::io::Write;
                    let backup = data_dir.join(format!("settings-invalid-{}.json", chrono_free_now()));
                    let _ = fs::copy(&settings_path, backup);
                    let _ = writeln!(&logger, "Settings load failed: {error}. Using defaults; backup attempted.");
                    AppSettings::default()
                }
            };
            let mut settings = settings;
            if let Ok(resource_dir) = app.path().resource_dir() {
                for tools_dir in [resource_dir.join("resources").join("tools"), resource_dir.join("tools")] {
                    let ytdlp = tools_dir.join("yt-dlp.exe");
                    let ffmpeg = tools_dir.join("ffmpeg.exe");
                    if ytdlp.is_file() && ffmpeg.is_file() {
                        if settings.ytdlp_path.is_none() { settings.ytdlp_path = Some(ytdlp.to_string_lossy().into_owned()); }
                        if settings.ffmpeg_path.is_none() { settings.ffmpeg_path = Some(ffmpeg.to_string_lossy().into_owned()); }
                        break;
                    }
                }
            }
            database::connection::initialize(&data_dir.join("maehwa.sqlite3")).map_err(std::io::Error::other)?;
            let downloads=DownloadManager::new(settings.concurrent_downloads);
            services::downloads::restore(&downloads, &data_dir).map_err(std::io::Error::other)?;
            app.manage(AppState { data_dir, settings: Mutex::new(settings), logger: Mutex::new(logger), downloads });
            if let Some(state) = app.try_state::<AppState>() { state.log("INFO", "app", "Application started; database initialized"); }
            // On a fresh install, provision the local tools in the app data directory.
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let (should_provision, data_dir) = {
                    let state = handle.state::<AppState>();
                    (state.settings.lock().map(|s| s.ytdlp_path.is_none() && s.ffmpeg_path.is_none()).unwrap_or(false), state.data_dir.clone())
                };
                if !should_provision {
                    let state = handle.state::<AppState>();
                    if let Ok(settings) = state.settings.lock().map(|s| s.clone()) {
                        services::downloads::schedule(handle.clone(), state.downloads.clone(), state.data_dir.clone(), settings);
                    }
                    return;
                }
                let installed = tauri::async_runtime::spawn_blocking(move || services::tool_installer::install_or_update(&data_dir)).await;
                let state = handle.state::<AppState>();
                match installed {
                    Ok(Ok((ytdlp_path, ffmpeg_path))) => {
                        if let Ok(mut settings) = state.settings.lock() {
                            settings.ytdlp_path = Some(ytdlp_path);
                            settings.ffmpeg_path = Some(ffmpeg_path);
                            let temp = state.data_dir.join("settings.json.tmp");
                            let path = state.data_dir.join("settings.json");
                            if let Ok(data) = serde_json::to_vec_pretty(&*settings) { let _ = fs::write(&temp, data).and_then(|_| fs::rename(&temp, &path)); }
                        }
                        state.log("INFO", "tool", "First-run local tools installation completed");
                    }
                    Ok(Err(error)) => state.log("WARN", "tool", &format!("First-run local tools installation failed: {error}")),
                    Err(error) => state.log("WARN", "tool", &format!("First-run local tools installation task failed: {error}")),
                }
                if let Ok(settings) = state.settings.lock().map(|s| s.clone()) {
                    services::downloads::schedule(handle.clone(), state.downloads.clone(), state.data_dir.clone(), settings);
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::system::get_system_info,
            commands::system::get_app_version,
            commands::system::get_open_source_notices,
            commands::system::get_license_text,
            commands::tools::check_ytdlp,
            commands::tools::check_ffmpeg,
            commands::tools::check_ffprobe,
            commands::settings::check_network,
            commands::downloads::clear_download_history,
            commands::tools::install_or_update_tools,
            commands::settings::get_app_settings,
            commands::settings::save_app_settings,
            commands::logs::write_log,
            commands::youtube::youtube_search,
            commands::youtube::youtube_get_video,
            commands::youtube::youtube_get_by_url,
            commands::youtube::get_search_history,
            commands::youtube::delete_search_history,
            commands::youtube::clear_search_history,
            commands::downloads::add_download,
            commands::downloads::get_download_queue,
            commands::downloads::cancel_download,
            commands::downloads::remove_download,
            commands::downloads::retry_download,
            commands::downloads::move_download,
            commands::downloads::get_download_history,
            commands::downloads::query_download_history,
            commands::downloads::delete_download_history,
            commands::downloads::open_download_path
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| { if matches!(event,tauri::RunEvent::Exit){if let Some(state)=app.try_state::<AppState>(){services::downloads::shutdown(&state.downloads,&state.data_dir);state.log("INFO","app","Application exit; active downloads cancelled");}} });
}
