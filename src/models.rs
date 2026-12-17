use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DownloadConfig {
    pub channel_input: String,
    pub pages: usize,
    pub google_ip: String,
    pub direct: bool,
    pub proxy: String,
    pub include_media: bool,
    pub max_media_mb: u64,
    pub max_parallel: usize,
    pub insecure: bool,
    pub sync_existing: bool,
    #[serde(default = "default_true")]
    pub use_doh: bool,
    #[serde(default = "default_true")]
    pub auto_rotate_ip: bool,
    #[serde(default = "default_true")]
    pub stealth_pacing: bool,
}

fn default_true() -> bool {
    true
}

impl Default for DownloadConfig {
    fn default() -> Self {
        Self {
            channel_input: String::new(),
            pages: 1,
            google_ip: "216.239.38.120".to_string(),
            direct: false,
            proxy: String::new(),
            include_media: false,
            max_media_mb: 25,
            max_parallel: 4,
            insecure: false,
            sync_existing: true,
            use_doh: true,
            auto_rotate_ip: true,
            stealth_pacing: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MediaItem {
    pub kind: MediaKind,
    pub original_url: String,
    pub local_file: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum MediaKind {
    Image,
    Video,
    Audio,
}

impl MediaKind {
    pub fn label_fa(self) -> &'static str {
        match self {
            Self::Image => "تصویر",
            Self::Video => "ویدئو",
            Self::Audio => "صوت",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PostItem {
    pub id: i64,
    pub post: String,
    pub url: String,
    pub datetime: String,
    pub author: String,
    #[serde(default)]
    pub forwarded_from: String,
    #[serde(default)]
    pub reply_to_id: Option<i64>,
    #[serde(default)]
    pub reply_author: String,
    #[serde(default)]
    pub reply_preview: String,
    pub views: String,
    pub text: String,
    pub html_text: String,
    pub media: Vec<MediaItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ChannelArchive {
    pub channel: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub subscribers: String,
    #[serde(default)]
    pub avatar_file: Option<String>,
    pub exported_at_unix: u64,
    pub post_count: usize,
    pub posts: Vec<PostItem>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArchiveSummary {
    pub channel: String,
    pub title: String,
    pub avatar_file: Option<String>,
    pub post_count: usize,
    pub exported_at_unix: u64,
    pub total_bytes: u64,
    pub image_count: usize,
    pub image_bytes: u64,
    pub video_count: usize,
    pub video_bytes: u64,
    pub audio_count: usize,
    pub audio_bytes: u64,
    pub orphan_count: usize,
    pub orphan_bytes: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StoredMediaFile {
    pub filename: String,
    pub kind: Option<MediaKind>,
    pub bytes: u64,
    pub is_orphan: bool,
    pub linked_post_ids: Vec<i64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelStorageDetail {
    pub summary: ArchiveSummary,
    pub json_bytes: u64,
    pub files: Vec<StoredMediaFile>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextDirection {
    Auto,
    Rtl,
    Ltr,
}

impl TextDirection {
    pub fn next(self) -> Self {
        match self {
            Self::Auto => Self::Rtl,
            Self::Rtl => Self::Ltr,
            Self::Ltr => Self::Auto,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "جهت: خودکار",
            Self::Rtl => "جهت: راست‌به‌چپ",
            Self::Ltr => "جهت: چپ‌به‌راست",
        }
    }

    pub fn css_dir(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Rtl => "rtl",
            Self::Ltr => "ltr",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReaderMediaFilter {
    All,
    Images,
    Videos,
    Audio,
    TextOnly,
}

impl ReaderMediaFilter {
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "همه",
            Self::Images => "عکس‌دار",
            Self::Videos => "ویدئودار",
            Self::Audio => "صوت‌دار",
            Self::TextOnly => "فقط متن",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveSortOrder {
    Newest,
    Largest,
    MostPosts,
}

impl ArchiveSortOrder {
    pub fn label(self) -> &'static str {
        match self {
            Self::Newest => "جدیدترین",
            Self::Largest => "پرحجم‌ترین",
            Self::MostPosts => "بیشترین پست",
        }
    }
}
