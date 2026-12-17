use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::models::{
    ArchiveSortOrder, ArchiveSummary, ChannelArchive, ChannelStorageDetail, MediaKind,
    StoredMediaFile,
};

fn is_safe_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.starts_with('.')
        && !name.contains("..")
        && !name.contains('/')
        && !name.contains('\\')
        && !name.contains('\0')
        && !name.chars().any(|c| c.is_control())
}

pub(crate) fn harden_dir_perms(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700));
    }
    #[cfg(not(unix))]
    let _ = path;
}

pub(crate) fn harden_file_perms(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    }
    #[cfg(not(unix))]
    let _ = path;
}

pub fn ensure_nomedia_marker(root: &Path) {
    let _ = std::fs::create_dir_all(root);
    harden_dir_perms(root);
    let nomedia = root.join(".nomedia");
    if !nomedia.exists() {
        let _ = std::fs::write(&nomedia, b"");
        harden_file_perms(&nomedia);
    }
}

pub fn app_workspace_root() -> PathBuf {
    #[cfg(target_os = "android")]
    {
        if let Some(dir) = sysdirs::data_dir() {
            return dir.join("TGDownloader");
        }
        return std::env::temp_dir().join("TGDownloader");
    }

    #[cfg(not(target_os = "android"))]
    {
        if let Some(dir) = sysdirs::data_dir() {
            return dir.join("TGDownloader");
        }
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join("TGDownloader")
    }
}

pub fn archives_root() -> PathBuf {
    app_workspace_root().join("archives")
}

pub fn updates_root() -> PathBuf {
    app_workspace_root().join("updates")
}

fn dir_size_recursive(path: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(path) else {
        return 0;
    };
    let mut total = 0u64;
    for entry in entries.flatten() {
        let p = entry.path();
        if let Ok(meta) = entry.metadata() {
            if meta.is_file() {
                total = total.saturating_add(meta.len());
            } else if meta.is_dir() {
                total = total.saturating_add(dir_size_recursive(&p));
            }
        }
    }
    total
}

pub fn app_workspace_bytes() -> u64 {
    let ws = app_workspace_root();
    if ws.exists() {
        dir_size_recursive(&ws)
    } else {
        0
    }
}

pub fn wipe_app_workspace() -> Result<u64, String> {
    let ws = app_workspace_root();
    if !ws.exists() {
        return Ok(0);
    }
    let freed = dir_size_recursive(&ws);
    std::fs::remove_dir_all(&ws)
        .map_err(|e| format!("امکان پاک‌سازی پوشه داده‌های برنامه وجود ندارد: {e}"))?;
    Ok(freed)
}

pub fn channel_dir(root: &Path, channel_id: &str) -> PathBuf {
    root.join(channel_id)
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;

    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

pub fn format_unix_utc(unix_secs: u64) -> String {
    if unix_secs == 0 {
        return "—".to_string();
    }
    let days = (unix_secs / 86_400) as i64;
    let rem = unix_secs % 86_400;
    let hour = rem / 3_600;
    let minute = (rem % 3_600) / 60;

    // Howard Hinnant civil-from-days algorithm (UTC)
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };

    format!("{year:04}-{m:02}-{d:02} {hour:02}:{minute:02}")
}

pub fn load_archive(root: &Path, channel_id: &str) -> Result<ChannelArchive, String> {
    if !is_safe_name(channel_id) {
        return Err("Invalid channel name.".to_string());
    }
    let json_path = channel_dir(root, channel_id).join("posts.json");
    let raw = std::fs::read_to_string(&json_path)
        .map_err(|e| format!("Failed to read {}: {e}", json_path.display()))?;
    let mut arch: ChannelArchive =
        serde_json::from_str(&raw).map_err(|e| format!("Invalid posts.json: {e}"))?;
    if !is_safe_name(&arch.channel) {
        return Err("Corrupt channel identifier in archive.".to_string());
    }
    if let Some(ref av) = arch.avatar_file
        && (!is_safe_name(av) || av == "posts.json")
    {
        arch.avatar_file = None;
    }
    for post in &mut arch.posts {
        for m in &mut post.media {
            if let Some(ref f) = m.local_file
                && (!is_safe_name(f) || f == "posts.json")
            {
                m.local_file = None;
            }
        }
    }
    Ok(arch)
}

pub fn save_archive(root: &Path, archive: &ChannelArchive) -> Result<(), String> {
    if !is_safe_name(&archive.channel) {
        return Err("Invalid channel name.".to_string());
    }
    ensure_nomedia_marker(&app_workspace_root());
    let _ = std::fs::create_dir_all(root);
    harden_dir_perms(root);
    let dir = channel_dir(root, &archive.channel);
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("Failed to create directory {}: {e}", dir.display()))?;
    harden_dir_perms(&dir);

    let json_path = dir.join("posts.json");
    let tmp_path = dir.join("posts.json.tmp");
    let json = serde_json::to_string_pretty(archive)
        .map_err(|e| format!("Failed to serialize archive: {e}"))?;
    std::fs::write(&tmp_path, json)
        .map_err(|e| format!("Failed to write {}: {e}", tmp_path.display()))?;
    harden_file_perms(&tmp_path);
    std::fs::rename(&tmp_path, &json_path)
        .map_err(|e| format!("Failed to finalize {}: {e}", json_path.display()))?;
    harden_file_perms(&json_path);
    Ok(())
}

pub fn inspect_channel_storage(
    root: &Path,
    channel_id: &str,
) -> Result<ChannelStorageDetail, String> {
    let arch = load_archive(root, channel_id)?;
    let dir = channel_dir(root, channel_id);

    let mut ref_map: HashMap<String, (MediaKind, Vec<i64>)> = HashMap::new();
    if let Some(ref av) = arch.avatar_file {
        ref_map.insert(av.clone(), (MediaKind::Image, Vec::new()));
    }
    for post in &arch.posts {
        for m in &post.media {
            if let Some(ref fname) = m.local_file {
                let entry = ref_map
                    .entry(fname.clone())
                    .or_insert_with(|| (m.kind, Vec::new()));
                if !entry.1.contains(&post.id) {
                    entry.1.push(post.id);
                }
            }
        }
    }

    let mut total_bytes: u64 = 0;
    let mut json_bytes: u64 = 0;
    let mut image_count: usize = 0;
    let mut image_bytes: u64 = 0;
    let mut video_count: usize = 0;
    let mut video_bytes: u64 = 0;
    let mut audio_count: usize = 0;
    let mut audio_bytes: u64 = 0;
    let mut orphan_count: usize = 0;
    let mut orphan_bytes: u64 = 0;
    let mut files = Vec::new();

    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let size = path.metadata().map(|m| m.len()).unwrap_or(0);
            total_bytes += size;

            let Some(fname) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if fname == ".nomedia" || fname.ends_with(".tmp") {
                continue;
            }
            if fname == "posts.json" {
                json_bytes = size;
                continue;
            }

            if let Some((kind, linked_posts)) = ref_map.get(fname) {
                match kind {
                    MediaKind::Image => {
                        image_count += 1;
                        image_bytes += size;
                    }
                    MediaKind::Video => {
                        video_count += 1;
                        video_bytes += size;
                    }
                    MediaKind::Audio => {
                        audio_count += 1;
                        audio_bytes += size;
                    }
                }
                files.push(StoredMediaFile {
                    filename: fname.to_string(),
                    kind: Some(*kind),
                    bytes: size,
                    is_orphan: false,
                    linked_post_ids: linked_posts.clone(),
                });
            } else {
                orphan_count += 1;
                orphan_bytes += size;
                files.push(StoredMediaFile {
                    filename: fname.to_string(),
                    kind: guess_kind_from_filename(fname),
                    bytes: size,
                    is_orphan: true,
                    linked_post_ids: Vec::new(),
                });
            }
        }
    }

    files.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.filename.cmp(&b.filename)));

    let summary = ArchiveSummary {
        channel: arch.channel,
        title: arch.title,
        avatar_file: arch.avatar_file,
        post_count: arch.post_count,
        exported_at_unix: arch.exported_at_unix,
        total_bytes,
        image_count,
        image_bytes,
        video_count,
        video_bytes,
        audio_count,
        audio_bytes,
        orphan_count,
        orphan_bytes,
    };

    Ok(ChannelStorageDetail {
        summary,
        json_bytes,
        files,
    })
}

fn guess_kind_from_filename(fname: &str) -> Option<MediaKind> {
    let ext = Path::new(fname)
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())?;
    match ext.as_str() {
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "svg" => Some(MediaKind::Image),
        "mp4" | "webm" | "mov" => Some(MediaKind::Video),
        "ogg" | "mp3" | "m4a" | "wav" => Some(MediaKind::Audio),
        _ => None,
    }
}

pub fn list_archives(root: &Path, sort_by: ArchiveSortOrder) -> Vec<ArchiveSummary> {
    let mut items = Vec::new();
    let Ok(entries) = std::fs::read_dir(root) else {
        return items;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if let Ok(detail) = inspect_channel_storage(root, name) {
            items.push(detail.summary);
        }
    }

    match sort_by {
        ArchiveSortOrder::Newest => {
            items.sort_by(|a, b| b.exported_at_unix.cmp(&a.exported_at_unix));
        }
        ArchiveSortOrder::Largest => {
            items.sort_by(|a, b| b.total_bytes.cmp(&a.total_bytes));
        }
        ArchiveSortOrder::MostPosts => {
            items.sort_by(|a, b| b.post_count.cmp(&a.post_count));
        }
    }

    items
}

pub fn delete_archive(root: &Path, channel_id: &str) -> Result<(), String> {
    if !is_safe_name(channel_id) {
        return Err("Invalid channel name.".to_string());
    }
    let dir = channel_dir(root, channel_id);
    if dir.exists() {
        std::fs::remove_dir_all(&dir)
            .map_err(|e| format!("Failed to delete {}: {e}", dir.display()))?;
    }
    Ok(())
}

pub fn delete_all_archives(root: &Path) -> Result<usize, String> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Ok(0);
    };
    let mut count = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            std::fs::remove_dir_all(&path)
                .map_err(|e| format!("Failed to delete {}: {e}", path.display()))?;
            count += 1;
        }
    }
    Ok(count)
}

pub fn clean_orphan_files(root: &Path, channel_id: &str) -> Result<(usize, u64), String> {
    let arch = load_archive(root, channel_id)?;
    let dir = channel_dir(root, channel_id);

    let mut referenced = HashSet::new();
    if let Some(ref av) = arch.avatar_file {
        referenced.insert(av.clone());
    }
    for post in &arch.posts {
        for m in &post.media {
            if let Some(ref fname) = m.local_file {
                referenced.insert(fname.clone());
            }
        }
    }

    let mut deleted_count = 0;
    let mut freed_bytes = 0;

    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let Some(fname) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if fname == "posts.json" || fname == ".nomedia" || referenced.contains(fname) {
                continue;
            }
            let size = path.metadata().map(|m| m.len()).unwrap_or(0);
            if std::fs::remove_file(&path).is_ok() {
                deleted_count += 1;
                freed_bytes += size;
            }
        }
    }

    Ok((deleted_count, freed_bytes))
}

pub fn clean_all_orphans(root: &Path) -> Result<(usize, u64), String> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Ok((0, 0));
    };
    let mut total_count = 0;
    let mut total_bytes = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
            if let Ok((c, b)) = clean_orphan_files(root, name) {
                total_count += c;
                total_bytes += b;
            }
        }
    }
    Ok((total_count, total_bytes))
}

pub fn delete_media_file(
    root: &Path,
    channel_id: &str,
    filename: &str,
) -> Result<(ChannelArchive, u64), String> {
    if !is_safe_name(channel_id) || !is_safe_name(filename) || filename == "posts.json" {
        return Err("Invalid file name.".to_string());
    }

    let mut arch = load_archive(root, channel_id)?;
    let path = channel_dir(root, channel_id).join(filename);
    let freed = if path.exists() {
        let len = path.metadata().map(|m| m.len()).unwrap_or(0);
        std::fs::remove_file(&path)
            .map_err(|e| format!("Failed to delete {filename}: {e}"))?;
        len
    } else {
        0
    };

    for post in &mut arch.posts {
        for m in &mut post.media {
            if m.local_file.as_deref() == Some(filename) {
                m.local_file = None;
            }
        }
    }

    save_archive(root, &arch)?;
    Ok((arch, freed))
}

pub fn purge_channel_media(
    root: &Path,
    channel_id: &str,
    kind_filter: Option<MediaKind>,
) -> Result<(ChannelArchive, usize, u64), String> {
    let mut arch = load_archive(root, channel_id)?;
    let dir = channel_dir(root, channel_id);
    let mut to_delete = HashSet::new();

    for post in &mut arch.posts {
        for m in &mut post.media {
            let matches = match kind_filter {
                Some(k) => m.kind == k,
                None => true,
            };
            if matches {
                if let Some(fname) = m.local_file.take() {
                    to_delete.insert(fname);
                }
            }
        }
    }

    // Never delete files still referenced by another media item of a kept kind
    let mut still_used = HashSet::new();
    for post in &arch.posts {
        for m in &post.media {
            if let Some(ref fname) = m.local_file {
                still_used.insert(fname.clone());
            }
        }
    }

    let mut deleted_count = 0;
    let mut freed_bytes = 0;
    for fname in to_delete {
        if still_used.contains(&fname) || !is_safe_name(&fname) {
            continue;
        }
        let path = dir.join(&fname);
        if path.is_file() {
            let len = path.metadata().map(|m| m.len()).unwrap_or(0);
            if std::fs::remove_file(&path).is_ok() {
                deleted_count += 1;
                freed_bytes += len;
            }
        }
    }

    save_archive(root, &arch)?;
    let (orphan_c, orphan_b) = clean_orphan_files(root, channel_id).unwrap_or((0, 0));
    Ok((arch, deleted_count + orphan_c, freed_bytes + orphan_b))
}

pub fn delete_single_post(
    root: &Path,
    channel_id: &str,
    post_id: i64,
    cleanup_media: bool,
) -> Result<(ChannelArchive, u64), String> {
    let mut arch = load_archive(root, channel_id)?;
    let before_len = arch.posts.len();
    arch.posts.retain(|p| p.id != post_id);
    if arch.posts.len() == before_len {
        return Err(format!("Post #{post_id} not found."));
    }
    arch.post_count = arch.posts.len();
    save_archive(root, &arch)?;

    let freed = if cleanup_media {
        clean_orphan_files(root, channel_id)
            .map(|(_, b)| b)
            .unwrap_or(0)
    } else {
        0
    };
    Ok((arch, freed))
}

pub fn trim_channel_posts(
    root: &Path,
    channel_id: &str,
    keep_latest: usize,
) -> Result<(ChannelArchive, usize, u64), String> {
    let mut arch = load_archive(root, channel_id)?;
    arch.posts.sort_by_key(|p| p.id);

    if arch.posts.len() <= keep_latest {
        return Ok((arch, 0, 0));
    }

    let remove_count = arch.posts.len() - keep_latest;
    arch.posts.drain(0..remove_count);
    arch.post_count = arch.posts.len();
    save_archive(root, &arch)?;

    let (_, freed_bytes) = clean_orphan_files(root, channel_id).unwrap_or((0, 0));
    Ok((arch, remove_count, freed_bytes))
}
