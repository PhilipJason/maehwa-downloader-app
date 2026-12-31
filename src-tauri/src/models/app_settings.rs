use serde::{Deserialize, Serialize};
use std::path::Path;
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub download_path: Option<String>, pub ytdlp_path: Option<String>, pub ffmpeg_path: Option<String>,
    pub default_video_format: String, pub default_resolution: String, pub concurrent_downloads: u8,
    pub theme: String, pub notifications_enabled: bool, pub proxy_enabled: bool,
    pub proxy_url: Option<String>, pub language: String, pub startup_page: String, pub filename_mode: String,
    pub accent_color: String,
}
impl Default for AppSettings {
    fn default() -> Self { Self { download_path: None, ytdlp_path: None, ffmpeg_path: None,
        default_video_format: "mp4".into(), default_resolution: "best".into(), concurrent_downloads: 2,
        theme: "dark".into(), notifications_enabled: true, proxy_enabled: false, proxy_url: None,
        language: "ko".into(), startup_page: "dashboard".into(), filename_mode: "title_id".into(),
        accent_color: "#d5aa83".into() } }
}
impl AppSettings {
    pub fn validate(&self) -> Result<(), String> {
        if !["#d5aa83","#91b397","#83a9cf","#ad96cf","#d28fa5","#75b8aa","#e5484d","#4169e1","#8b5cf6","#ffffff"].contains(&self.accent_color.as_str()) {
            return Err("강조 색상 값이 올바르지 않습니다.".into());
        }
        if !(1..=8).contains(&self.concurrent_downloads) { return Err("동시 다운로드 개수는 1~8이어야 합니다.".into()); }
        for (value, allowed, label) in [
            (&self.theme, &["dark","light","system"][..], "테마"),
            (&self.language, &["ko","en"][..], "언어"),
            (&self.startup_page, &["dashboard","search","downloads","settings"][..], "시작 화면"),
            (&self.filename_mode, &["title_id","title","id"][..], "파일명"),
            (&self.default_video_format, &["mp4","webm"][..], "영상 형식"),
            (&self.default_resolution, &["best","2160","1440","1080","720","480"][..], "해상도"),
        ] {
            if !allowed.contains(&value.as_str()) { return Err(format!("{label} 값이 올바르지 않습니다.")); }
        }
        for path in [&self.download_path, &self.ytdlp_path, &self.ffmpeg_path].into_iter().flatten() {
            if path.trim().is_empty() || path.len() > 2048 || path.contains('\0') { return Err("파일 경로 값이 올바르지 않습니다.".into()); }
        }
        if self.proxy_enabled && self.proxy_url.is_none() { return Err("프록시 주소를 입력하세요.".into()); }
        if let Some(raw) = &self.proxy_url {
            let url = url::Url::parse(raw).map_err(|_| "프록시 주소 형식이 올바르지 않습니다.")?;
            if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() ||
                !url.username().is_empty() || url.password().is_some() || url.query().is_some() ||
                url.fragment().is_some() || url.path() != "/" {
                return Err("인증정보 없는 HTTP 또는 HTTPS 프록시 주소를 입력하세요.".into());
            }
        }
        Ok(())
    }
    pub fn proxy(&self) -> Option<&str> { if self.proxy_enabled { self.proxy_url.as_deref() } else { None } }
    pub fn load(path: &Path) -> Result<Self, String> {
        if !path.exists() { return Ok(Self::default()); }
        let raw = std::fs::read_to_string(path).map_err(|_| "설정 파일을 읽지 못했습니다.")?;
        let settings: Self = serde_json::from_str(&raw).map_err(|_| "설정 파일 형식이 손상되었습니다.")?;
        settings.validate()?;
        Ok(settings)
    }
    pub fn save(&self, dir: &Path) -> Result<(), String> {
        self.validate()?;
        let data = serde_json::to_vec_pretty(self).map_err(|_| "설정 변환 실패")?;
        let temp = dir.join("settings.json.tmp");
        std::fs::write(&temp, data).map_err(|e| format!("설정 파일 저장 실패: {e}"))?;
        std::fs::rename(&temp, dir.join("settings.json")).map_err(|e| format!("설정 파일 적용 실패: {e}"))
    }
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn legacy_and_roundtrip() {
        let old = r#"{"theme":"light","concurrentDownloads":3,"defaultVideoFormat":"mp4","defaultResolution":"720","notificationsEnabled":true,"proxyEnabled":false}"#;
        let mut settings: AppSettings = serde_json::from_str(old).unwrap();
        assert_eq!(settings.language, "ko");
        settings.language = "en".into(); settings.filename_mode = "id".into();
        settings.proxy_enabled = true; settings.proxy_url = Some("http://localhost:8080".into());
        let dir = std::env::temp_dir().join(format!("maehwa-settings-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        settings.save(&dir).unwrap();
        settings.theme = "light".into();
        settings.save(&dir).unwrap();
        let restored = AppSettings::load(&dir.join("settings.json")).unwrap();
        assert_eq!(restored.theme, "light");
        assert_eq!(restored.language, "en"); assert_eq!(restored.proxy(), Some("http://localhost:8080"));
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test] fn rejects_secrets_and_invalid_values() {
        let mut s = AppSettings::default(); s.proxy_enabled = true;
        assert!(s.validate().is_err());
        s.proxy_url = Some("http://user:secret@localhost:8080".into()); assert!(s.validate().is_err());
        s.proxy_url = Some("http://localhost:8080".into()); assert!(s.validate().is_ok());
        s.concurrent_downloads = 0; assert!(s.validate().is_err());
    }
}
