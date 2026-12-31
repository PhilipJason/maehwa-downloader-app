use serde::Serialize;
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolStatus { pub name: String, pub installed: bool, pub executable_path: Option<String>, pub version: Option<String>, pub status: String, pub error: Option<String> }
