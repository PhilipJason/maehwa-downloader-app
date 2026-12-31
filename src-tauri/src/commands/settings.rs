use serde::Serialize;
use tauri::{AppHandle, State};
use crate::{AppState, models::app_settings::AppSettings};
#[tauri::command] pub fn get_app_settings(state: State<'_, AppState>) -> Result<AppSettings, String> {
    state.settings.lock().map(|s| s.clone()).map_err(|_| "설정 잠금 오류".into())
}
#[tauri::command] pub fn save_app_settings(app: AppHandle, settings: AppSettings, state: State<'_, AppState>) -> Result<(), String> {
    settings.validate()?;
    let mut current = state.settings.lock().map_err(|_| "설정 잠금 오류")?;
    settings.save(&state.data_dir)?;
    state.downloads.set_limit(settings.concurrent_downloads);
    *current = settings.clone();
    drop(current);
    crate::services::downloads::schedule(app, state.downloads.clone(), state.data_dir.clone(), settings);
    state.log("INFO", "settings", "Settings saved");
    Ok(())
}
#[derive(Serialize)] #[serde(rename_all="camelCase")]
pub struct NetworkStatus { pub connected: bool, pub elapsed_ms: u128, pub message: String }
pub fn http_client(proxy: Option<&str>, timeout: u64) -> Result<reqwest::Client, String> {
    let mut builder = reqwest::Client::builder().timeout(std::time::Duration::from_secs(timeout));
    if let Some(proxy) = proxy {
        builder = builder.proxy(reqwest::Proxy::all(proxy).map_err(|_| "프록시 설정이 올바르지 않습니다.")?);
    } else { builder = builder.no_proxy(); }
    builder.build().map_err(|_| "네트워크 연결을 준비하지 못했습니다.".into())
}
#[tauri::command] pub async fn check_network(state: State<'_, AppState>) -> Result<NetworkStatus, String> {
    let settings = state.settings.lock().map_err(|_| "설정 잠금 오류")?.clone();
    let client = http_client(settings.proxy(), 10)?;
    let start = std::time::Instant::now();
    let result = client.head("https://www.youtube.com").send().await;
    let (connected, message) = match result {
        Ok(response) if response.status().is_success() || response.status().is_redirection() => (true, "YouTube 연결이 정상입니다.".into()),
        Ok(response) => (false, format!("YouTube 연결 응답 오류 (HTTP {}).", response.status().as_u16())),
        Err(_) => (false, "연결할 수 없습니다. 인터넷 및 프록시 설정을 확인하세요.".into()),
    };
    Ok(NetworkStatus { connected, elapsed_ms: start.elapsed().as_millis(), message })
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    #[tokio::test]
    async fn configured_proxy_is_used_for_http_requests() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream.set_read_timeout(Some(std::time::Duration::from_secs(5))).unwrap();
            let mut bytes = [0; 1024];
            let count = stream.read(&mut bytes).unwrap();
            assert!(String::from_utf8_lossy(&bytes[..count]).contains("http://example.invalid/"));
            stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nOK").unwrap();
        });
        let client = http_client(Some(&format!("http://{address}")), 5).unwrap();
        let response = client.get("http://example.invalid/").send().await.unwrap();
        assert_eq!(response.text().await.unwrap(), "OK");
        server.join().unwrap();
    }
}