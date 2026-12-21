use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrowserProfileRecord {
    pub id: String,
    pub name: String,
    pub storage_rel_path: String,
    pub is_external_cdp: bool,
    pub cdp_endpoint: Option<String>,
    pub allowed_domains: Vec<String>,
    pub denied_domains: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateBrowserProfileInput {
    pub name: String,
    pub is_external_cdp: bool,
    pub cdp_endpoint: Option<String>,
    pub allowed_domains: Vec<String>,
    pub denied_domains: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrowserTabRecord {
    pub id: String,
    pub profile_id: String,
    pub title: String,
    pub url: String,
    pub is_active: bool,
    pub sort_order: i64,
    pub last_screenshot_path: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrowserBookmarkRecord {
    pub id: String,
    pub profile_id: String,
    pub folder: String,
    pub title: String,
    pub url: String,
    pub favicon_url: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrowserHistoryRecord {
    pub id: String,
    pub profile_id: String,
    pub url: String,
    pub title: String,
    pub visited_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrowserDownloadRecord {
    pub id: String,
    pub profile_id: String,
    pub url: String,
    pub storage_rel_path: Option<String>,
    pub filename: String,
    pub mime_type: Option<String>,
    pub size_bytes: i64,
    pub status: String,
    pub error_message: Option<String>,
    pub started_at: String,
    pub ended_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractedLink {
    pub text: String,
    pub href: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractedFormField {
    pub name: String,
    pub input_type: String,
    pub placeholder: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractedPageData {
    pub url: String,
    pub status_code: u16,
    pub title: String,
    pub text_excerpt: String,
    /// Untrusted-framed text safe to pass to LLM prompts.
    pub framed_text: String,
    pub links: Vec<ExtractedLink>,
    pub form_fields: Vec<ExtractedFormField>,
    pub fetched_at: String,
}
