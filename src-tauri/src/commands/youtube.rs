use serde::Serialize;
use tauri::State;
use crate::{AppState,database::connection,services::youtube::{self,Video}};
#[derive(Serialize)] #[serde(rename_all="camelCase")] pub struct SearchRecord {id:i64,query:String,searched_at:String}
#[tauri::command] pub async fn youtube_search(query:String,order:String,state:State<'_,AppState>)->Result<Vec<Video>,String>{let proxy=state.settings.lock().map_err(|_|"설정 잠금 오류")?.proxy().map(str::to_owned);let videos=youtube::search(&query,&order,20,proxy.as_deref()).await?;connection::save_search(&state.data_dir.join("maehwa.sqlite3"),query.trim()).map_err(|_|"검색어 기록을 저장하지 못했습니다.".to_string())?;state.log("INFO","youtube","YouTube search completed");Ok(videos)}
#[tauri::command] pub async fn youtube_get_video(video_id:String,state:State<'_,AppState>)->Result<Video,String>{let proxy=state.settings.lock().map_err(|_|"설정 잠금 오류")?.proxy().map(str::to_owned);youtube::video(&video_id,proxy.as_deref()).await}
#[tauri::command] pub async fn youtube_get_by_url(url:String,state:State<'_,AppState>)->Result<Video,String>{let id=youtube::extract_video_id(&url)?;let proxy=state.settings.lock().map_err(|_|"설정 잠금 오류")?.proxy().map(str::to_owned);youtube::video(&id,proxy.as_deref()).await}
#[tauri::command] pub fn get_search_history(state:State<'_,AppState>)->Result<Vec<SearchRecord>,String>{connection::list_searches(&state.data_dir.join("maehwa.sqlite3")).map(|rows|rows.into_iter().map(|(id,query,searched_at)|SearchRecord{id,query,searched_at}).collect())}
#[tauri::command] pub fn delete_search_history(id:i64,state:State<'_,AppState>)->Result<(),String>{if id<=0{return Err("검색 기록 ID가 올바르지 않습니다.".into())}connection::delete_search(&state.data_dir.join("maehwa.sqlite3"),id)}
#[tauri::command] pub fn clear_search_history(state:State<'_,AppState>)->Result<(),String>{connection::clear_searches(&state.data_dir.join("maehwa.sqlite3"))}
