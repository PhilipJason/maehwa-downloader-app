use tauri::State;
use crate::AppState;
#[tauri::command] pub fn write_log(level: String, category: String, message: String, state: State<'_, AppState>) -> Result<(), String> { if level.len() > 16 || category.len() > 64 || message.len() > 2000 { return Err("로그 필드가 허용 길이를 초과했습니다.".into()); } state.log(&level, &category, &message); Ok(()) }
