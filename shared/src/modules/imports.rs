use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ImportMode {
    /// Existing dates or months are errors.
    #[default]
    Insert,
    /// Existing dates or months are overwritten.
    Replace,
}

impl ImportMode {
    pub fn as_str(self) -> &'static str {
        match self {
            ImportMode::Insert => "insert",
            ImportMode::Replace => "replace",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "insert" => Some(Self::Insert),
            "replace" => Some(Self::Replace),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PreviewStatus {
    New,
    Replace,
    Error,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PreviewRow {
    pub line: u64,
    pub key: String,
    pub status: PreviewStatus,
    pub message: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImportPreview {
    pub file_error: Option<String>,
    pub total_rows: u32,
    pub new_rows: u32,
    pub replace_rows: u32,
    pub error_rows: u32,
    pub rows: Vec<PreviewRow>,
    pub can_commit: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImportResult {
    pub inserted: u32,
    pub replaced: u32,
}
