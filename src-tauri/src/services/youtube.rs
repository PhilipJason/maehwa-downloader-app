use serde::{Deserialize, Serialize};
use url::Url;

const API_ROOT: &str = "https://www.googleapis.com/youtube/v3";
// Set MAEHWA_YOUTUBE_API_KEY for the build to embed a replaceable key in the Rust binary.
// The runtime environment override is useful for local development. Never log this value.
fn api_key() -> Result<String, String> {
    std::env::var("MAEHWA_YOUTUBE_API_KEY").ok().filter(|v| !v.trim().is_empty())
        .or_else(|| option_env!("MAEHWA_YOUTUBE_API_KEY").map(str::to_owned).filter(|v| !v.trim().is_empty()))
        .ok_or_else(|| "YouTube API 키가 설정되지 않았습니다. MAEHWA_YOUTUBE_API_KEY를 설정한 뒤 앱을 다시 실행하세요.".into())
}

#[derive(Debug, Serialize, Clone)] #[serde(rename_all="camelCase")]
pub struct Video { pub id:String, pub title:String, pub channel_title:String, pub published_at:String, pub description:String, pub thumbnail_url:Option<String>, pub duration:String, pub view_count:u64 }
#[derive(Debug, Deserialize)] struct SearchResponse { items:Vec<SearchItem> }
#[derive(Debug, Deserialize)] struct SearchItem { id:SearchId }
#[derive(Debug, Deserialize)] struct SearchId { #[serde(rename="videoId")] video_id:Option<String> }
#[derive(Debug, Deserialize)] struct VideoResponse { items:Vec<VideoItem> }
#[derive(Debug, Deserialize)] struct VideoItem { id:String, snippet:Snippet, #[serde(default)] content_details:ContentDetails, #[serde(default)] statistics:Statistics }
#[derive(Debug, Deserialize)] struct Snippet { title:String, description:String, #[serde(rename="channelTitle")] channel_title:String, #[serde(rename="publishedAt")] published_at:String, thumbnails:Thumbnails }
#[derive(Debug, Deserialize, Default)] struct ContentDetails { duration:Option<String> }
#[derive(Debug, Deserialize, Default)] struct Statistics { #[serde(rename="viewCount")] view_count:Option<String> }
#[derive(Debug, Deserialize, Default)] struct Thumbnails { high:Option<Thumbnail>, medium:Option<Thumbnail>, default:Option<Thumbnail> }
#[derive(Debug, Deserialize)] struct Thumbnail { url:String }
#[derive(Debug, Deserialize)] struct ApiErrorResponse { error:Option<ApiError> }
#[derive(Debug, Deserialize)] struct ApiError { errors:Option<Vec<ApiReason>> }
#[derive(Debug, Deserialize)] struct ApiReason { reason:Option<String> }

fn client(proxy: Option<&str>) -> Result<reqwest::Client,String> { crate::commands::settings::http_client(proxy, 12) }
async fn response_error(response:reqwest::Response)->String {
    let status=response.status(); let body=response.text().await.unwrap_or_default(); let parsed=serde_json::from_str::<ApiErrorResponse>(&body).ok().and_then(|v|v.error);
    let reasons=parsed.as_ref().and_then(|e|e.errors.as_ref()).map(|v|v.iter().filter_map(|x|x.reason.as_deref()).collect::<Vec<_>>()).unwrap_or_default();
    if reasons.iter().any(|r|matches!(*r,"quotaExceeded"|"dailyLimitExceeded"|"rateLimitExceeded")) { return "YouTube API 할당량을 초과했습니다. 잠시 후 또는 할당량 갱신 후 다시 시도하세요.".into(); }
    if status.as_u16()==403 { return "YouTube API 요청이 거부되었습니다. API 키와 YouTube Data API v3 활성화 여부를 확인하세요.".into(); }
    if status.as_u16()==400 { return "YouTube API 요청 형식이 올바르지 않습니다.".into(); }
    if status.as_u16()==404 { return "요청한 동영상을 찾을 수 없거나 공개되지 않았습니다.".into(); }
    format!("YouTube API 요청이 실패했습니다 (HTTP {}).",status.as_u16())
}
fn to_video(item:VideoItem)->Video { let thumbnail=item.snippet.thumbnails.high.or(item.snippet.thumbnails.medium).or(item.snippet.thumbnails.default).map(|t|t.url); Video{id:item.id,title:item.snippet.title,channel_title:item.snippet.channel_title,published_at:item.snippet.published_at,description:item.snippet.description,thumbnail_url:thumbnail,duration:item.content_details.duration.unwrap_or_default(),view_count:item.statistics.view_count.and_then(|s|s.parse().ok()).unwrap_or(0)} }

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SearchFilters {
    pub duration: Option<String>,
    pub captions: Option<bool>,
    pub published_after: Option<String>,
    pub limit: Option<u8>,
}

#[cfg(test)]
pub async fn search(query:&str,order:&str,max_results:u8,proxy:Option<&str>)->Result<Vec<Video>,String> {
    search_with_filters(query, order, max_results, proxy, &SearchFilters::default()).await
}

pub async fn search_with_filters(query:&str,order:&str,max_results:u8,proxy:Option<&str>,filters:&SearchFilters)->Result<Vec<Video>,String> {
    let query=query.trim(); if query.is_empty() || query.chars().count()>200 { return Err("검색어는 1~200자여야 합니다.".into()); }
    if !["relevance","viewCount","date"].contains(&order) { return Err("지원하지 않는 정렬 기준입니다.".into()); }
    let key=api_key()?; let http=client(proxy)?;
    let mut params = vec![
        ("part", "snippet".to_owned()), ("type", "video".to_owned()),
        ("q", query.to_owned()), ("order", order.to_owned()),
        ("maxResults", max_results.clamp(1,25).to_string()), ("key", key.clone()),
    ];
    if let Some(duration) = filters.duration.as_deref() {
        if !["short", "medium", "long"].contains(&duration) { return Err("지원하지 않는 영상 길이 필터입니다.".into()); }
        params.push(("videoDuration", duration.to_owned()));
    }
    if filters.captions == Some(true) { params.push(("videoCaption", "closedCaption".into())); }
    if let Some(date) = filters.published_after.as_deref() {
        if date.len() != 24 || !date.ends_with('Z') || !date.bytes().all(|c| c.is_ascii_digit() || b"-:T.Z".contains(&c)) {
            return Err("업로드 날짜 필터 형식이 올바르지 않습니다.".into());
        }
        params.push(("publishedAfter", date.to_owned()));
    }
    let response=http.get(format!("{API_ROOT}/search")).query(&params).send().await.map_err(|_|"YouTube에 연결할 수 없습니다. 네트워크 연결을 확인하세요.".to_string())?;
    if !response.status().is_success(){return Err(response_error(response).await)}
    let search:SearchResponse=response.json().await.map_err(|_|"YouTube 검색 응답을 해석하지 못했습니다.".to_string())?;
    let ids=search.items.into_iter().filter_map(|item|item.id.video_id).collect::<Vec<_>>(); if ids.is_empty(){return Ok(vec![])}
    let response=http.get(format!("{API_ROOT}/videos")).query(&[("part","snippet,contentDetails,statistics"),("id",&ids.join(",")),("key",&key)]).send().await.map_err(|_|"동영상 상세 정보에 연결할 수 없습니다.".to_string())?;
    if !response.status().is_success(){return Err(response_error(response).await)}
    let details:VideoResponse=response.json().await.map_err(|_|"YouTube 동영상 응답을 해석하지 못했습니다.".to_string())?;
    Ok(details.items.into_iter().map(to_video).collect())
}
pub async fn video(id:&str,proxy:Option<&str>)->Result<Video,String>{
    if id.len()!=11 || !id.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'_'||b==b'-'){return Err("YouTube 동영상 ID 형식이 올바르지 않습니다.".into())}
    let key=api_key()?;let http=client(proxy)?;let response=http.get(format!("{API_ROOT}/videos")).query(&[("part","snippet,contentDetails,statistics"),("id",id),("key",&key)]).send().await.map_err(|_|"YouTube에 연결할 수 없습니다. 네트워크 연결을 확인하세요.".to_string())?;
    if !response.status().is_success(){return Err(response_error(response).await)}let details:VideoResponse=response.json().await.map_err(|_|"YouTube 응답을 해석하지 못했습니다.".to_string())?;details.items.into_iter().next().map(to_video).ok_or_else(||"해당 동영상을 찾을 수 없거나 공개되지 않았습니다.".into())
}
pub fn extract_video_id(raw:&str)->Result<String,String>{
    let url=Url::parse(raw.trim()).map_err(|_|"올바른 YouTube 동영상 URL을 입력하세요.".to_string())?;
    if !matches!(url.scheme(), "http" | "https") || !url.username().is_empty() || url.password().is_some() || url.port().is_some() {
        return Err("HTTP 또는 HTTPS YouTube 동영상 URL을 입력하세요.".into());
    }
    let host=url.host_str().unwrap_or("").to_ascii_lowercase();
    let id=if host=="youtu.be"{url.path_segments().and_then(|mut s|s.next()).unwrap_or("").to_string()}
        else if matches!(host.as_str(), "youtube.com" | "www.youtube.com" | "m.youtube.com" | "music.youtube.com") {
            let parts: Vec<_> = url.path().split('/').collect();
            if url.path()=="/watch" {url.query_pairs().find(|(k,_)|k=="v").map(|(_,v)|v.into_owned()).unwrap_or_default()}
            else if parts.len() >= 3 && matches!(parts[1], "shorts" | "embed" | "live") {parts[2].to_string()}
            else {String::new()}
        } else {return Err("YouTube 동영상 URL만 지원합니다 (youtube.com 또는 youtu.be).".into())};
    if id.len()==11&&id.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'_'||b==b'-'){Ok(id)}else{Err("URL에서 동영상 ID를 찾을 수 없습니다. 동영상 링크를 확인하세요.".into())}
}

#[cfg(test)] mod tests { use super::*; #[test] fn extracts_supported_video_urls_and_rejects_other_hosts(){assert_eq!(extract_video_id("https://www.youtube.com/watch?v=abcdefghijk").unwrap(),"abcdefghijk");assert_eq!(extract_video_id("https://youtu.be/abcdefghijk?t=4").unwrap(),"abcdefghijk");assert_eq!(extract_video_id("https://www.youtube.com/shorts/abcdefghijk").unwrap(),"abcdefghijk");assert!(extract_video_id("https://example.com/watch?v=abcdefghijk").is_err());}
#[tokio::test] #[ignore="live YouTube API request; uses quota"] async fn live_search_and_video_metadata_smoke_test(){let results=search("ambient music","relevance",2,None).await.expect("YouTube search and metadata request");assert!(!results.is_empty(),"expected YouTube search results");let url=format!("https://youtu.be/{}",results[0].id);let id=extract_video_id(&url).expect("parse YouTube URL");let detail=video(&id,None).await.expect("YouTube URL video metadata");assert!(!detail.title.is_empty());println!("YouTube API smoke test succeeded ({} result(s), URL metadata present).",results.len());} }
