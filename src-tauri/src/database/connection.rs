use rusqlite::{Connection, params};
use std::path::Path;
pub fn initialize(path: &Path) -> Result<(), String> { let conn = Connection::open(path).map_err(|e| e.to_string())?; conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON; CREATE TABLE IF NOT EXISTS download_history (id INTEGER PRIMARY KEY AUTOINCREMENT, title TEXT NOT NULL, source_url TEXT NOT NULL, output_path TEXT, thumbnail_path TEXT, format TEXT, resolution TEXT, file_size INTEGER, status TEXT NOT NULL, created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP, completed_at TEXT, video_id TEXT, media_type TEXT, error_message TEXT, task_id TEXT); CREATE TABLE IF NOT EXISTS app_logs (id INTEGER PRIMARY KEY AUTOINCREMENT, level TEXT NOT NULL, category TEXT NOT NULL, message TEXT NOT NULL, created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP); CREATE TABLE IF NOT EXISTS search_history (id INTEGER PRIMARY KEY AUTOINCREMENT, query TEXT NOT NULL UNIQUE, searched_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP);").map_err(|e| e.to_string())?; for (name,kind) in [("video_id","TEXT"),("media_type","TEXT"),("error_message","TEXT"),("task_id","TEXT")] { let exists:bool={let mut s=conn.prepare("SELECT 1 FROM pragma_table_info('download_history') WHERE name=?1").map_err(|e|e.to_string())?;s.exists(params![name]).map_err(|e|e.to_string())?};if !exists{conn.execute(&format!("ALTER TABLE download_history ADD COLUMN {name} {kind}"),[]).map_err(|e|e.to_string())?;} } conn.execute_batch("CREATE UNIQUE INDEX IF NOT EXISTS idx_download_history_task_id ON download_history(task_id);").map_err(|e|e.to_string())?; super::queue::initialize(path)?; Ok(()) }
pub fn insert_log(path: &Path, level: &str, category: &str, message: &str) -> Result<(), String> { let conn = Connection::open(path).map_err(|e| e.to_string())?; conn.execute("INSERT INTO app_logs(level,category,message) VALUES (?1,?2,?3)", params![level, category, message]).map_err(|e| e.to_string())?; Ok(()) }
pub fn save_search(path: &Path, query: &str) -> Result<(), String> { let conn=Connection::open(path).map_err(|e|e.to_string())?; conn.execute("INSERT INTO search_history(query,searched_at) VALUES (?1,CURRENT_TIMESTAMP) ON CONFLICT(query) DO UPDATE SET searched_at=CURRENT_TIMESTAMP",params![query]).map_err(|e|e.to_string())?; Ok(()) }
pub fn list_searches(path: &Path) -> Result<Vec<(i64,String,String)>,String> { let conn=Connection::open(path).map_err(|e|e.to_string())?; let mut stmt=conn.prepare("SELECT id,query,searched_at FROM search_history ORDER BY searched_at DESC,id DESC LIMIT 30").map_err(|e|e.to_string())?; let rows=stmt.query_map([],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).map_err(|e|e.to_string())?; rows.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string()) }
pub fn delete_search(path: &Path,id:i64)->Result<(),String>{let conn=Connection::open(path).map_err(|e|e.to_string())?;conn.execute("DELETE FROM search_history WHERE id=?1",params![id]).map_err(|e|e.to_string())?;Ok(())}
pub fn clear_searches(path:&Path)->Result<(),String>{let conn=Connection::open(path).map_err(|e|e.to_string())?;conn.execute("DELETE FROM search_history",[]).map_err(|e|e.to_string())?;Ok(())}
pub fn insert_download(path:&Path,task_id:&str,title:&str,url:&str,video_id:&str,output_path:Option<&str>,media_type:&str,format:&str,resolution:&str,file_size:Option<u64>,status:&str,error:Option<&str>)->Result<(),String>{let conn=Connection::open(path).map_err(|e|e.to_string())?;conn.execute("INSERT INTO download_history(task_id,title,source_url,video_id,output_path,format,resolution,file_size,status,completed_at,media_type,error_message) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,CASE WHEN ?9 IN ('completed','failed','cancelled') THEN CURRENT_TIMESTAMP ELSE NULL END,?10,?11) ON CONFLICT(task_id) DO UPDATE SET title=excluded.title,source_url=excluded.source_url,video_id=excluded.video_id,output_path=excluded.output_path,format=excluded.format,resolution=excluded.resolution,file_size=excluded.file_size,status=excluded.status,completed_at=CASE WHEN excluded.status IN ('completed','failed','cancelled') THEN CURRENT_TIMESTAMP ELSE NULL END,media_type=excluded.media_type,error_message=excluded.error_message",params![task_id,title,url,video_id,output_path,format,resolution,file_size.map(|x|x as i64),status,media_type,error]).map_err(|e|e.to_string())?;Ok(())}
pub fn update_download_status(path:&Path,task_id:&str,status:&str,error:Option<&str>)->Result<(),String>{
    let conn=Connection::open(path).map_err(|e|e.to_string())?;
    let changed=conn.execute("UPDATE download_history SET status=?2,error_message=?3,completed_at=CASE WHEN ?2 IN ('completed','failed','cancelled') THEN CURRENT_TIMESTAMP ELSE NULL END WHERE task_id=?1",params![task_id,status,error]).map_err(|e|e.to_string())?;
    if changed != 1 { return Err("다운로드 기록을 찾을 수 없습니다.".into()); }
    Ok(())
}
#[derive(serde::Serialize)] #[serde(rename_all="camelCase")] pub struct DownloadHistoryRow{pub id:i64,pub title:String,pub source_url:String,pub video_id:Option<String>,pub output_path:Option<String>,pub media_type:Option<String>,pub format:Option<String>,pub resolution:Option<String>,pub file_size:Option<i64>,pub status:String,pub created_at:String,pub error_message:Option<String>}

#[derive(serde::Serialize)]
#[serde(rename_all="camelCase")]
pub struct HistoryPage { pub rows: Vec<DownloadHistoryRow>, pub total: i64 }

pub fn query_downloads(path: &Path, search: &str, status: &str, sort: &str, offset: u32) -> Result<HistoryPage, String> {
    let order = match sort {
        "oldest" => "created_at ASC,id ASC",
        "title" => "title COLLATE NOCASE ASC,id DESC",
        "size" => "file_size DESC,id DESC",
        _ => "created_at DESC,id DESC",
    };
    let status = match status { "completed" | "failed" | "cancelled" => status, _ => "all" };
    let conn = Connection::open(path).map_err(|e| e.to_string())?;
    let filter = "WHERE (?1='all' OR status=?1) AND (?2='' OR instr(lower(title),lower(?2))>0 OR instr(lower(COALESCE(video_id,'')),lower(?2))>0)";
    let total = conn.query_row(&format!("SELECT count(*) FROM download_history {filter}"),
        params![status, search], |r| r.get(0)).map_err(|e| e.to_string())?;
    let mut stmt = conn.prepare(&format!("SELECT id,title,source_url,video_id,output_path,media_type,format,resolution,file_size,status,COALESCE(completed_at,created_at),error_message FROM download_history {filter} ORDER BY {order} LIMIT 50 OFFSET ?3")).map_err(|e| e.to_string())?;
    let rows = stmt.query_map(params![status, search, offset], |r| Ok(DownloadHistoryRow {
        id:r.get(0)?,title:r.get(1)?,source_url:r.get(2)?,video_id:r.get(3)?,output_path:r.get(4)?,
        media_type:r.get(5)?,format:r.get(6)?,resolution:r.get(7)?,file_size:r.get(8)?,
        status:r.get(9)?,created_at:r.get(10)?,error_message:r.get(11)?,
    })).map_err(|e| e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e| e.to_string())?;
    Ok(HistoryPage { rows, total })
}

pub fn delete_download_record(path: &Path, id: i64) -> Result<Option<String>, String> {
    let mut conn = Connection::open(path).map_err(|e| e.to_string())?;
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let (status, task_id): (String, Option<String>) = tx.query_row(
        "SELECT status,task_id FROM download_history WHERE id=?1", [id],
        |r| Ok((r.get(0)?, r.get(1)?))).map_err(|_| "기록을 찾을 수 없습니다.".to_string())?;
    if !matches!(status.as_str(), "completed" | "failed" | "cancelled") {
        return Err("실행 중이거나 대기 중인 기록은 삭제할 수 없습니다.".into());
    }
    tx.execute("DELETE FROM download_history WHERE id=?1", [id]).map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(task_id)
}

pub fn completed_paths(path: &Path) -> Result<Vec<String>, String> {
    let conn = Connection::open(path).map_err(|e| e.to_string())?;
    let mut stmt = conn.prepare("SELECT output_path FROM download_history WHERE status='completed' AND output_path IS NOT NULL").map_err(|e| e.to_string())?;
    stmt.query_map([], |r| r.get(0)).map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}
pub fn list_downloads(path:&Path)->Result<Vec<DownloadHistoryRow>,String>{let conn=Connection::open(path).map_err(|e|e.to_string())?;let mut q=conn.prepare("SELECT id,title,source_url,video_id,output_path,media_type,format,resolution,file_size,status,COALESCE(completed_at,created_at),error_message FROM download_history ORDER BY id DESC LIMIT 500").map_err(|e|e.to_string())?;let rows=q.query_map([],|r|Ok(DownloadHistoryRow{id:r.get(0)?,title:r.get(1)?,source_url:r.get(2)?,video_id:r.get(3)?,output_path:r.get(4)?,media_type:r.get(5)?,format:r.get(6)?,resolution:r.get(7)?,file_size:r.get(8)?,status:r.get(9)?,created_at:r.get(10)?,error_message:r.get(11)?})).map_err(|e|e.to_string())?;rows.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn history_search_sort_and_delete_preserve_active_records() {
        let dir = std::env::temp_dir().join(format!("maehwa-history-ui-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let db = dir.join("history.sqlite3");
        initialize(&db).unwrap();
        for (id,title,status,size) in [("a","매화 음악","completed",20),("b","다른 영상","failed",10),("c","대기 영상","queued",0)] {
            insert_download(&db,id,title,"https://youtu.be/abcdefghijk","abcdefghijk",None,"video","mp4","720",Some(size),status,None).unwrap();
        }
        let page = query_downloads(&db,"매화","all","size",0).unwrap();
        assert_eq!(page.total,1);
        assert_eq!(page.rows[0].title,"매화 음악");
        let all = query_downloads(&db,"","all","size",0).unwrap();
        assert_eq!(all.rows[0].title,"매화 음악");
        let queued = all.rows.iter().find(|r| r.status == "queued").unwrap().id;
        assert!(delete_download_record(&db,queued).is_err());
        assert_eq!(delete_download_record(&db,page.rows[0].id).unwrap().as_deref(),Some("a"));
        assert_eq!(query_downloads(&db,"","all","newest",0).unwrap().total,2);
        assert_eq!(clear_download_records(&db).unwrap(),1);
        let remaining=query_downloads(&db,"","all","newest",0).unwrap();
        assert_eq!(remaining.total,1); assert_eq!(remaining.rows[0].status,"queued");
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn creates_schema_and_persists_logs() {
        let path = std::env::temp_dir().join(format!("maehwa-db-test-{}.sqlite3", std::process::id()));
        let _ = std::fs::remove_file(&path);
        initialize(&path).expect("initialize database");
        insert_log(&path, "INFO", "test", "database ready").expect("insert log");
        let conn = Connection::open(&path).expect("open database");
        let count: i64 = conn.query_row("SELECT COUNT(*) FROM app_logs", [], |row| row.get(0)).expect("count logs");
        assert_eq!(count, 1);
        let history_exists: i64 = conn.query_row("SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='download_history'", [], |row| row.get(0)).expect("check history table");
        assert_eq!(history_exists, 1);
        drop(conn);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn search_history_can_be_added_listed_and_removed() {
        let path = std::env::temp_dir().join(format!("maehwa-search-test-{}.sqlite3", std::process::id()));
        let _ = std::fs::remove_file(&path);
        initialize(&path).expect("initialize database");
        save_search(&path, "매화 음악").expect("save query");
        save_search(&path, "매화 음악").expect("upsert query");
        let rows = list_searches(&path).expect("list history");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].1, "매화 음악");
        delete_search(&path, rows[0].0).expect("delete query");
        assert!(list_searches(&path).expect("list after delete").is_empty());
        drop(rows);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn migrates_existing_phase_three_download_history() {
        let path = std::env::temp_dir().join(format!("maehwa-legacy-db-test-{}.sqlite3", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let conn = Connection::open(&path).expect("create legacy database");
        conn.execute_batch("CREATE TABLE download_history(id INTEGER PRIMARY KEY AUTOINCREMENT,title TEXT NOT NULL,source_url TEXT NOT NULL,output_path TEXT,thumbnail_path TEXT,format TEXT,resolution TEXT,file_size INTEGER,status TEXT NOT NULL,created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,completed_at TEXT);").expect("create legacy history table");
        drop(conn);
        initialize(&path).expect("migrate database");
        let conn = Connection::open(&path).expect("open migrated database");
        let has_task_id: i64 = conn.query_row("SELECT COUNT(*) FROM pragma_table_info('download_history') WHERE name='task_id'", [], |row| row.get(0)).expect("check migration");
        assert_eq!(has_task_id, 1);
        drop(conn);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn download_results_are_persisted_and_updated_by_task_id() {
        let path = std::env::temp_dir().join(format!("maehwa-download-history-test-{}.sqlite3", std::process::id()));
        let _ = std::fs::remove_file(&path);
        initialize(&path).expect("initialize database");
        insert_download(&path,"task-1","Sample title","https://youtu.be/abcdefghijk","abcdefghijk",Some("C:/Downloads/sample.mp4"),"video","mp4","720",Some(1234),"completed",None).expect("insert completion");
        insert_download(&path,"task-1","Sample title","https://youtu.be/abcdefghijk","abcdefghijk",Some("C:/Downloads/sample.mp4"),"video","mp4","720",Some(1234),"completed",None).expect("upsert completion");
        let rows=list_downloads(&path).expect("read downloads");
        assert_eq!(rows.len(),1);
        assert_eq!(rows[0].video_id.as_deref(),Some("abcdefghijk"));
        assert_eq!(rows[0].file_size,Some(1234));
        drop(rows);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn download_history_tracks_queue_start_and_terminal_time() {
        let path = std::env::temp_dir().join(format!("maehwa-download-state-test-{}.sqlite3", std::process::id()));
        let _ = std::fs::remove_file(&path);
        initialize(&path).expect("initialize database");
        insert_download(&path,"task-2","Queued title","https://youtu.be/abcdefghijk","abcdefghijk",Some("C:/Downloads"),"video","mp4","720",None,"queued",None).expect("insert queued job");
        let conn=Connection::open(&path).expect("open database");
        let (started,completed):(String,Option<String>)=conn.query_row("SELECT created_at,completed_at FROM download_history WHERE task_id='task-2'",[],|row|Ok((row.get(0)?,row.get(1)?))).expect("read initial timestamps");
        assert!(!started.is_empty());
        assert!(completed.is_none());
        update_download_status(&path,"task-2","downloading",None).expect("mark active");
        update_download_status(&path,"task-2","completed",None).expect("mark completed");
        let completed:Option<String>=conn.query_row("SELECT completed_at FROM download_history WHERE task_id='task-2'",[],|row|row.get(0)).expect("read completion timestamp");
        assert!(completed.is_some());
        drop(conn);
        let _ = std::fs::remove_file(path);
    }
}

pub fn clear_download_records(path: &Path) -> Result<usize, String> {
    let conn = Connection::open(path).map_err(|e| e.to_string())?;
    conn.execute("DELETE FROM download_history WHERE status IN ('completed','failed','cancelled')", [])
        .map_err(|e| e.to_string())
}