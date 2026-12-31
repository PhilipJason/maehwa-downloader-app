use tauri::{AppHandle,State};
use std::path::PathBuf;
use crate::{AppState,database::connection,models::download::{DownloadRequest,DownloadSnapshot},services::downloads};

#[tauri::command] pub fn add_download(app:AppHandle,mut request:DownloadRequest,state:State<'_,AppState>)->Result<DownloadSnapshot,String>{let settings=state.settings.lock().map_err(|_|"설정 잠금 오류")?.clone();if request.filename_mode.is_none(){request.filename_mode=Some(settings.filename_mode.clone());}let result=downloads::add(app,&state.downloads,state.data_dir.clone(),settings,request);if result.is_err(){state.log("ERROR","download",result.as_ref().err().map(String::as_str).unwrap_or("Download enqueue failed"));}result}
#[tauri::command] pub fn get_download_queue(state:State<'_,AppState>)->Result<Vec<DownloadSnapshot>,String>{downloads::snapshot(&state.downloads)}
#[tauri::command] pub fn cancel_download(id:String,state:State<'_,AppState>)->Result<(),String>{
    downloads::cancel(&state.downloads,&id,&state.data_dir)
}
#[tauri::command] pub fn remove_download(id:String,state:State<'_,AppState>)->Result<(),String>{downloads::remove(&state.downloads,&id,&state.data_dir)}
#[tauri::command] pub fn retry_download(app:AppHandle,id:String,state:State<'_,AppState>)->Result<(),String>{let settings=state.settings.lock().map_err(|_|"설정 잠금 오류")?.clone();downloads::retry(&state.downloads,&id,&state.data_dir)?;downloads::schedule(app,state.downloads.clone(),state.data_dir.clone(),settings);Ok(())}
#[tauri::command] pub fn move_download(id:String,direction:String,state:State<'_,AppState>)->Result<(),String>{
    downloads::move_queue(&state.downloads,&id,&direction)?;
    downloads::persist_order(&state.downloads,&state.data_dir)
}
#[tauri::command] pub fn get_download_history(state:State<'_,AppState>)->Result<Vec<connection::DownloadHistoryRow>,String>{connection::list_downloads(&state.data_dir.join("maehwa.sqlite3"))}
#[tauri::command]
pub fn query_download_history(search: String, status: String, sort: String, offset: u32, state: State<'_, AppState>) -> Result<connection::HistoryPage, String> {
    if search.chars().count() > 200 { return Err("검색어는 200자 이내로 입력하세요.".into()); }
    connection::query_downloads(&state.data_dir.join("maehwa.sqlite3"), search.trim(), &status, &sort, offset)
}
#[tauri::command]
pub fn clear_download_history(state: State<'_, AppState>) -> Result<usize, String> {
    let mut tasks = state.downloads.tasks.lock().map_err(|_| "대기열 잠금 오류")?;
    let count = connection::clear_download_records(&state.data_dir.join("maehwa.sqlite3"))?;
    tasks.retain(|task| task.lock().map(|t| !matches!(t.snapshot.status.as_str(), "completed"|"failed"|"cancelled")).unwrap_or(true));
    Ok(count)
}
#[tauri::command]
pub fn delete_download_history(id: i64, state: State<'_, AppState>) -> Result<(), String> {
    let mut tasks = state.downloads.tasks.lock().map_err(|_| "대기열 잠금 오류")?;
    let task_id = connection::delete_download_record(&state.data_dir.join("maehwa.sqlite3"), id)?;
    if let Some(id) = task_id {
        tasks.retain(|task| task.lock().map(|t| t.snapshot.id != id).unwrap_or(true));
    }
    Ok(())
}
#[cfg(windows)]
fn open_native(path: &std::path::Path) -> Result<(), String> {
    use std::{os::windows::ffi::OsStrExt, ptr};
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ShellExecuteW(hwnd: *mut std::ffi::c_void, operation: *const u16, file: *const u16,
            parameters: *const u16, directory: *const u16, show: i32) -> isize;
    }
    let operation: Vec<u16> = "open".encode_utf16().chain(Some(0)).collect();
    let file: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let result = unsafe { ShellExecuteW(ptr::null_mut(), operation.as_ptr(), file.as_ptr(),
        ptr::null(), ptr::null(), 1) };
    if result <= 32 { return Err(format!("Windows에서 경로를 열지 못했습니다 (코드 {result}).")); }
    Ok(())
}

#[cfg(not(windows))]
fn open_native(path: &std::path::Path) -> Result<(), String> {
    tauri_plugin_opener::open_path(path, None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn open_download_path(path: String, state: State<'_, AppState>) -> Result<(), String> {
    let target = PathBuf::from(&path).canonicalize().map_err(|e| format!("다운로드 경로를 찾을 수 없습니다: {e}"))?;
    let paths = connection::completed_paths(&state.data_dir.join("maehwa.sqlite3"))?;
    let allowed = paths.iter().map(String::as_str)
        .filter_map(|saved| PathBuf::from(saved).canonicalize().ok())
        .any(|saved| saved == target || saved.parent() == Some(target.as_path()));
    if !allowed { return Err("완료된 다운로드 파일 또는 해당 폴더만 열 수 있습니다.".into()); }
    open_native(std::path::Path::new(&path))
}
