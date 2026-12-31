use std::path::Path;
use rusqlite::{params, Connection};
use crate::models::download::DownloadRequest;

pub fn initialize(path: &Path) -> Result<(), String> {
    let conn = Connection::open(path).map_err(|e| e.to_string())?;
    for (name, kind) in [("request_json", "TEXT"), ("queue_order", "INTEGER")] {
        let exists: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info('download_history') WHERE name=?1)",
            [name], |r| r.get(0)).map_err(|e| e.to_string())?;
        if !exists {
            conn.execute(&format!("ALTER TABLE download_history ADD COLUMN {name} {kind}"), [])
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

pub fn save_request(path: &Path, id: &str, request: &DownloadRequest) -> Result<(), String> {
    let json = serde_json::to_string(request).map_err(|e| e.to_string())?;
    let conn = Connection::open(path).map_err(|e| e.to_string())?;
    let count = conn.execute(
        "UPDATE download_history SET request_json=?2, queue_order=COALESCE(queue_order,id) WHERE task_id=?1",
        params![id, json]).map_err(|e| e.to_string())?;
    if count != 1 { return Err("대기열 요청을 저장하지 못했습니다.".into()); }
    Ok(())
}

pub fn save_order(path: &Path, ids: &[String]) -> Result<(), String> {
    let mut conn = Connection::open(path).map_err(|e| e.to_string())?;
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    for (index, id) in ids.iter().enumerate() {
        tx.execute("UPDATE download_history SET queue_order=?2 WHERE task_id=?1",
            params![id, index as i64]).map_err(|e| e.to_string())?;
    }
    tx.commit().map_err(|e| e.to_string())
}

pub struct SavedTask {
    pub id: String,
    pub title: String,
    pub request: DownloadRequest,
}

// Work interrupted by an exit is queued again. Legacy rows without a request
// cannot be reconstructed safely and are retained as failed history.
pub fn recover(path: &Path) -> Result<Vec<SavedTask>, String> {
    let mut conn = Connection::open(path).map_err(|e| e.to_string())?;
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let rows = {
        let mut stmt = tx.prepare("SELECT task_id,title,request_json FROM download_history
            WHERE status IN ('queued','preparing','downloading') ORDER BY COALESCE(queue_order,id),id")
            .map_err(|e| e.to_string())?;
        stmt.query_map([], |r| Ok((r.get::<_, Option<String>>(0)?, r.get::<_, String>(1)?,
            r.get::<_, Option<String>>(2)?))).map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?
    };
    let mut recovered = Vec::new();
    for (id, title, json) in rows {
        let request = json.and_then(|s| serde_json::from_str::<DownloadRequest>(&s).ok());
        if let (Some(id), Some(request)) = (id.as_deref(), request) {
            recovered.push(SavedTask { id: id.into(), title, request });
            tx.execute("UPDATE download_history SET status='queued',error_message=NULL,completed_at=NULL WHERE task_id=?1",
                [id]).map_err(|e| e.to_string())?;
        } else {
            tx.execute("UPDATE download_history SET status='failed',error_message='이전 대기열의 요청 정보를 복구할 수 없습니다.',completed_at=CURRENT_TIMESTAMP
                WHERE id IN (SELECT id FROM download_history WHERE task_id IS ?1 AND status IN ('queued','preparing','downloading'))",
                [id]).map_err(|e| e.to_string())?;
        }
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(recovered)
}
