use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use crate::services::process::ProcessTree;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all="camelCase")]
pub struct DownloadRequest { pub url:String, pub media_type:String, pub format:String, pub resolution:String, pub audio_quality:String, pub output_dir:Option<String>, pub file_name:Option<String>, #[serde(default)] pub filename_mode:Option<String> }
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all="camelCase")]
pub struct DownloadSnapshot { pub id:String, pub title:String, pub url:String, pub video_id:String, pub media_type:String, pub format:String, pub resolution:String, pub status:String, pub progress:f64, pub speed:Option<String>, pub eta:Option<String>, pub downloaded_bytes:u64, pub total_bytes:Option<u64>, pub output_path:Option<String>, pub error:Option<String> }
pub struct DownloadTask { pub snapshot:DownloadSnapshot, pub request:DownloadRequest, pub process:Option<Arc<Mutex<ProcessTree>>>, pub cancelled:bool }
#[derive(Clone)]
pub struct DownloadManager { pub tasks:Arc<Mutex<Vec<Arc<Mutex<DownloadTask>>>>>, max_concurrent:Arc<std::sync::atomic::AtomicUsize>, pub shutting_down:Arc<std::sync::atomic::AtomicBool> }
impl Default for DownloadManager { fn default()->Self{Self::new(2)} }
impl DownloadManager { pub fn new(limit:u8)->Self{Self{tasks:Arc::new(Mutex::new(Vec::new())),max_concurrent:Arc::new(std::sync::atomic::AtomicUsize::new(usize::from(limit.clamp(1,8)))),shutting_down:Arc::new(std::sync::atomic::AtomicBool::new(false))}} pub fn set_limit(&self,limit:u8){self.max_concurrent.store(usize::from(limit.clamp(1,8)),std::sync::atomic::Ordering::Relaxed)} pub fn limit(&self)->usize{self.max_concurrent.load(std::sync::atomic::Ordering::Relaxed).clamp(1,8)} }
impl DownloadTask { pub fn snapshot(&self)->DownloadSnapshot{self.snapshot.clone()} }
