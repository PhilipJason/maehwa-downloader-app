use std::{fs::OpenOptions, io::Write, path::Path, time::{SystemTime, UNIX_EPOCH}};
use crate::database::connection;

pub fn sanitize(message: &str) -> String {
    let lower = message.to_ascii_lowercase();
    if ["http:", "https:", "authorization", "bearer ", "cookie", "token", "password",
        "secret", "api_key", "api key", "apikey", "AIza"].iter()
        .any(|marker| lower.contains(&marker.to_ascii_lowercase())) {
        return "[민감 정보가 포함될 수 있는 로그 생략]".into();
    }
    message.replace(['\r', '\n'], " ").chars().take(2000).collect()
}

pub fn write(data_dir: &Path, level: &str, category: &str, message: &str) {
    let level = sanitize(level);
    let category = sanitize(category);
    let message = sanitize(message);
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(data_dir.join("app.log")) {
        let _ = writeln!(file, "{now} [{level}] [{category}] {message}");
    }
    let _ = connection::insert_log(&data_dir.join("maehwa.sqlite3"), &level, &category, &message);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn removes_credentials_and_urls() {
        assert!(!sanitize("request https://example.com/?key=secret").contains("example.com"));
        assert!(!sanitize("Authorization: Bearer abc").contains("abc"));
        assert_eq!(sanitize("Download completed\n"), "Download completed ");
    }
}
