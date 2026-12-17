mod downloader;
mod media_server;
mod models;
mod storage;
mod styles;
mod updater;

use std::path::{Path, PathBuf};

use dioxus::prelude::*;

use crate::downloader::download_channel;
use crate::media_server::{MediaServerInfo, start_media_server};
use crate::models::{
    ArchiveSortOrder, ArchiveSummary, ChannelArchive, ChannelStorageDetail, DownloadConfig,
    MediaKind, ReaderMediaFilter, TextDirection,
};
use crate::storage::{
    app_workspace_bytes, app_workspace_root, archives_root, clean_all_orphans,
    clean_orphan_files, delete_all_archives, delete_archive, delete_media_file,
    delete_single_post, format_bytes, format_unix_utc, inspect_channel_storage, list_archives,
    load_archive, purge_channel_media, trim_channel_posts, wipe_app_workspace,
};
use crate::styles::build_app_css;
use crate::updater::{
    APP_VERSION, ReleaseInfo, check_for_update, cleanup_stale_apks, download_apk_update,
    preferred_arch_label, trigger_apk_install,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum ActiveTab {
    Download,
    Reader,
    Archives,
    Manage,
    Settings,
}

#[derive(Clone, PartialEq)]
enum ConfirmAction {
    DeletePost {
        channel: String,
        post_id: i64,
    },
    DeleteFile {
        channel: String,
        filename: String,
        bytes: u64,
    },
    PurgeMedia {
        channel: String,
        kind: Option<MediaKind>,
    },
    TrimPosts {
        channel: String,
        keep: usize,
    },
    DeleteChannel {
        channel: String,
        bytes: u64,
    },
    DeleteAllArchives {
        count: usize,
        bytes: u64,
    },
    WipeAppWorkspace {
        bytes: u64,
    },
}

impl ConfirmAction {
    fn title(&self) -> &'static str {
        match self {
            Self::DeletePost { .. } => "حذف پیام",
            Self::DeleteFile { .. } => "حذف فایل رسانه",
            Self::PurgeMedia { kind: Some(MediaKind::Video), .. } => "حذف ویدئوهای کانال",
            Self::PurgeMedia { kind: Some(MediaKind::Audio), .. } => "حذف فایل‌های صوتی کانال",
            Self::PurgeMedia { kind: Some(MediaKind::Image), .. } => "حذف تصاویر کانال",
            Self::PurgeMedia { kind: None, .. } => "حذف کل رسانه‌های کانال",
            Self::TrimPosts { .. } => "نگه‌داری پیام‌های اخیر",
            Self::DeleteChannel { .. } => "حذف آرشیو کانال",
            Self::DeleteAllArchives { .. } => "حذف همه آرشیوها",
            Self::WipeAppWorkspace { .. } => "پاک‌سازی کامل پوشه برنامه",
        }
    }

    fn description(&self) -> String {
        match self {
            Self::DeletePost { channel, post_id } => format!(
                "پیام #{post_id} از کانال @{channel} و فایل‌های اختصاصی آن از حافظه حذف می‌شود"
            ),
            Self::DeleteFile { filename, bytes, .. } => format!(
                "فایل {filename} به حجم {} حذف می‌شود و متن پیام‌ها باقی می‌ماند",
                format_bytes(*bytes)
            ),
            Self::PurgeMedia { channel, kind: Some(k) } => format!(
                "تمامی فایل‌های {} کانال @{channel} حذف می‌شود و متن پیام‌ها حفظ خواهد شد",
                k.label_fa()
            ),
            Self::PurgeMedia { channel, kind: None } => format!(
                "تمامی تصاویر، ویدئوها و فایل‌های صوتی کانال @{channel} حذف می‌شود و فقط متن پیام‌ها می‌ماند"
            ),
            Self::TrimPosts { channel, keep } => format!(
                "فقط {keep} پیام آخر کانال @{channel} حفظ می‌شود و پیام‌های قدیمی‌تر همراه با فایل‌هایشان حذف می‌شوند"
            ),
            Self::DeleteChannel { channel, bytes } => format!(
                "آرشیو کانال @{channel} و تمام فایل‌های ذخیره شده ({}) حذف می‌شود",
                format_bytes(*bytes)
            ),
            Self::DeleteAllArchives { count, bytes } => format!(
                "تمامی {count} کانال ذخیره شده با حجم {} حذف می‌شود و قابل بازگشت نیست",
                format_bytes(*bytes)
            ),
            Self::WipeAppWorkspace { bytes } => format!(
                "پوشه TGDownloader به حجم {} شامل تمام آرشیوها و فایل‌های آپدیت پاک می‌شود و با دانلود بعدی دوباره ساخته خواهد شد",
                format_bytes(*bytes)
            ),
        }
    }
}

fn channel_monogram(title: &str, channel: &str) -> String {
    let source = if !title.trim().is_empty() {
        title.trim()
    } else {
        channel.trim()
    };
    source
        .chars()
        .filter(|c| c.is_alphanumeric())
        .take(2)
        .collect::<String>()
        .to_uppercase()
}

fn split_datetime_parts(dt: &str) -> (&str, &str) {
    if dt.len() >= 16 {
        (&dt[..10], &dt[11..16])
    } else if dt.len() >= 10 {
        (&dt[..10], "")
    } else {
        ("", dt)
    }
}

fn open_archive_in_reader(
    arch: ChannelArchive,
    mut search_query: Signal<String>,
    mut media_filter: Signal<ReaderMediaFilter>,
    mut show_chat_search: Signal<bool>,
    mut highlighted_post_id: Signal<Option<i64>>,
    mut current_archive: Signal<Option<ChannelArchive>>,
    mut active_tab: Signal<ActiveTab>,
) {
    search_query.set(String::new());
    media_filter.set(ReaderMediaFilter::All);
    show_chat_search.set(false);
    highlighted_post_id.set(None);
    current_archive.set(Some(arch));
    active_tab.set(ActiveTab::Reader);
}

fn open_channel_manager(
    root: &Path,
    channel: &str,
    mut manage_detail: Signal<Option<ChannelStorageDetail>>,
    mut manage_filter: Signal<Option<MediaKind>>,
    mut manage_orphans_only: Signal<bool>,
    mut active_tab: Signal<ActiveTab>,
) {
    if let Ok(detail) = inspect_channel_storage(root, channel) {
        manage_detail.set(Some(detail));
        manage_filter.set(None);
        manage_orphans_only.set(false);
        active_tab.set(ActiveTab::Manage);
    }
}

#[component]
fn SwitchRow(
    title: &'static str,
    desc: &'static str,
    checked: bool,
    on_toggle: EventHandler<()>,
) -> Element {
    rsx! {
        div {
            class: "list-row list-row-clickable",
            role: "switch",
            "aria-checked": if checked { "true" } else { "false" },
            onclick: move |_| on_toggle.call(()),
            div { class: "switch-info",
                span { class: "switch-title", "{title}" }
                span { class: "switch-desc", "{desc}" }
            }
            div { class: if checked { "switch-track on" } else { "switch-track" },
                div { class: "switch-thumb" }
            }
        }
    }
}

#[component]
fn ChannelAvatar(
    title: String,
    channel: String,
    avatar_file: Option<String>,
    srv_opt: Option<MediaServerInfo>,
    large: bool,
) -> Element {
    let img_src = match (avatar_file, srv_opt) {
        (Some(fname), Some(srv)) => Some(format!(
            "http://127.0.0.1:{}/{}/{}/{fname}",
            srv.port, srv.token, channel
        )),
        _ => None,
    };
    let cls = if large { "avatar-circle lg" } else { "avatar-circle" };
    let mono = channel_monogram(&title, &channel);
    let fallback = if mono.is_empty() { "TG".to_string() } else { mono };

    rsx! {
        div { class: "{cls}",
            if let Some(src) = img_src {
                img { class: "avatar-img", src: "{src}", alt: "{title}" }
            } else {
                span { bdi { dir: "ltr", "{fallback}" } }
            }
        }
    }
}

fn main() {
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    let root_dir = use_signal(archives_root);
    let mut media_srv = use_signal(|| None::<MediaServerInfo>);

    let mut active_tab = use_signal(|| ActiveTab::Download);
    let mut show_drawer = use_signal(|| false);
    let mut dark_mode = use_signal(|| true);
    let mut text_dir = use_signal(|| TextDirection::Auto);
    let mut chat_newest_bottom = use_signal(|| true);

    let mut config = use_signal(DownloadConfig::default);
    let mut is_loading = use_signal(|| false);
    let mut status_msg = use_signal(String::new);
    let mut error_msg = use_signal(String::new);

    let mut current_archive = use_signal(|| None::<ChannelArchive>);
    let mut show_channel_info = use_signal(|| false);
    let mut show_chat_search = use_signal(|| false);
    let mut search_query = use_signal(String::new);
    let mut media_filter = use_signal(|| ReaderMediaFilter::All);
    let mut highlighted_post_id = use_signal(|| None::<i64>);
    let mut lightbox_state = use_signal(|| None::<(Vec<String>, usize)>);

    let mut archive_sort = use_signal(|| ArchiveSortOrder::Newest);
    let mut archive_search = use_signal(String::new);
    let mut saved_archives = use_signal(|| list_archives(&archives_root(), ArchiveSortOrder::Newest));

    let mut manage_detail = use_signal(|| None::<ChannelStorageDetail>);
    let mut manage_filter = use_signal(|| None::<MediaKind>);
    let mut manage_orphans_only = use_signal(|| false);

    let mut confirm_action = use_signal(|| None::<ConfirmAction>);
    let mut feedback_msg = use_signal(String::new);

    let mut update_available = use_signal(|| None::<ReleaseInfo>);
    let mut update_banner_dismissed = use_signal(|| false);
    let mut show_update_modal = use_signal(|| false);
    let mut is_checking_update = use_signal(|| false);
    let mut update_downloading = use_signal(|| false);
    let mut update_progress = use_signal(|| (0u64, 0u64));
    let mut downloaded_apk_path = use_signal(|| None::<PathBuf>);
    let mut update_error = use_signal(String::new);
    let mut workspace_bytes = use_signal(app_workspace_bytes);

    use_hook(move || {
        let root = root_dir();
        cleanup_stale_apks();
        workspace_bytes.set(app_workspace_bytes());
        spawn(async move {
            media_srv.set(start_media_server(root));
        });
        spawn(async move {
            if let Ok(Some(rel)) = check_for_update(true, "", false).await {
                update_available.set(Some(rel));
            }
        });
    });

    let manual_check_update = move |_| {
        show_drawer.set(false);
        if is_checking_update() {
            return;
        }
        if update_available().is_some() {
            show_update_modal.set(true);
            return;
        }
        let cfg = config();
        is_checking_update.set(true);
        update_error.set(String::new());
        spawn(async move {
            match check_for_update(cfg.use_doh, &cfg.proxy, cfg.insecure).await {
                Ok(Some(rel)) => {
                    update_available.set(Some(rel));
                    update_banner_dismissed.set(false);
                    show_update_modal.set(true);
                }
                Ok(None) => {
                    feedback_msg.set(format!("برنامه در آخرین نسخه ({APP_VERSION}) قرار دارد"));
                }
                Err(e) => {
                    error_msg.set(e);
                }
            }
            is_checking_update.set(false);
        });
    };

    let start_update_download = move |_| {
        if update_downloading() {
            return;
        }
        let Some(rel) = update_available() else {
            return;
        };
        let cfg = config();
        update_downloading.set(true);
        update_error.set(String::new());
        update_progress.set((0, rel.size_bytes));
        spawn(async move {
            let res = download_apk_update(
                &rel,
                cfg.use_doh,
                &cfg.proxy,
                cfg.insecure,
                |dl, tot| {
                    update_progress.set((dl, tot));
                },
            )
            .await;

            update_downloading.set(false);
            workspace_bytes.set(app_workspace_bytes());
            match res {
                Ok(apk_path) => {
                    downloaded_apk_path.set(Some(apk_path.clone()));
                    match trigger_apk_install(&apk_path) {
                        Ok(msg) => feedback_msg.set(msg),
                        Err(err_msg) => update_error.set(err_msg),
                    }
                }
                Err(e) => update_error.set(e),
            }
        });
    };

    let start_download = move |_| {
        if is_loading() {
            return;
        }
        let cfg = config();
        let root = root_dir();
        is_loading.set(true);
        error_msg.set(String::new());
        feedback_msg.set(String::new());
        status_msg.set("در حال برقراری ارتباط و دریافت اطلاعات".to_string());

        spawn(async move {
            let res = download_channel(&cfg, &root, |msg| {
                status_msg.set(msg);
            })
            .await;

            is_loading.set(false);
            workspace_bytes.set(app_workspace_bytes());
            match res {
                Ok(arch) => {
                    saved_archives.set(list_archives(&root, archive_sort()));
                    open_archive_in_reader(
                        arch,
                        search_query,
                        media_filter,
                        show_chat_search,
                        highlighted_post_id,
                        current_archive,
                        active_tab,
                    );
                }
                Err(err) => {
                    error_msg.set(err);
                }
            }
        });
    };

    let execute_confirmed_action = move |_| {
        let Some(action) = confirm_action() else {
            return;
        };
        confirm_action.set(None);
        let root = root_dir();

        match action {
            ConfirmAction::DeletePost { channel, post_id } => {
                match delete_single_post(&root, &channel, post_id, true) {
                    Ok((updated, freed)) => {
                        feedback_msg.set(format!(
                            "پیام #{post_id} حذف و {} آزاد شد",
                            format_bytes(freed)
                        ));
                        current_archive.set(Some(updated));
                        saved_archives.set(list_archives(&root, archive_sort()));
                    }
                    Err(e) => error_msg.set(e),
                }
            }
            ConfirmAction::DeleteFile { channel, filename, .. } => {
                match delete_media_file(&root, &channel, &filename) {
                    Ok((updated, freed)) => {
                        feedback_msg.set(format!(
                            "فایل {filename} حذف و {} آزاد شد",
                            format_bytes(freed)
                        ));
                        if current_archive()
                            .as_ref()
                            .is_some_and(|a| a.channel == channel)
                        {
                            current_archive.set(Some(updated));
                        }
                        saved_archives.set(list_archives(&root, archive_sort()));
                        open_channel_manager(
                            &root,
                            &channel,
                            manage_detail,
                            manage_filter,
                            manage_orphans_only,
                            active_tab,
                        );
                    }
                    Err(e) => error_msg.set(e),
                }
            }
            ConfirmAction::PurgeMedia { channel, kind } => {
                match purge_channel_media(&root, &channel, kind) {
                    Ok((updated, count, freed)) => {
                        feedback_msg.set(format!(
                            "{count} فایل حذف و {} آزاد شد",
                            format_bytes(freed)
                        ));
                        if current_archive()
                            .as_ref()
                            .is_some_and(|a| a.channel == channel)
                        {
                            current_archive.set(Some(updated));
                        }
                        saved_archives.set(list_archives(&root, archive_sort()));
                        open_channel_manager(
                            &root,
                            &channel,
                            manage_detail,
                            manage_filter,
                            manage_orphans_only,
                            active_tab,
                        );
                    }
                    Err(e) => error_msg.set(e),
                }
            }
            ConfirmAction::TrimPosts { channel, keep } => {
                match trim_channel_posts(&root, &channel, keep) {
                    Ok((updated, removed, freed)) => {
                        feedback_msg.set(format!(
                            "{removed} پیام قدیمی حذف و {} آزاد شد",
                            format_bytes(freed)
                        ));
                        if current_archive()
                            .as_ref()
                            .is_some_and(|a| a.channel == channel)
                        {
                            current_archive.set(Some(updated));
                        }
                        saved_archives.set(list_archives(&root, archive_sort()));
                        open_channel_manager(
                            &root,
                            &channel,
                            manage_detail,
                            manage_filter,
                            manage_orphans_only,
                            active_tab,
                        );
                    }
                    Err(e) => error_msg.set(e),
                }
            }
            ConfirmAction::DeleteChannel { channel, .. } => match delete_archive(&root, &channel) {
                Ok(()) => {
                    feedback_msg.set(format!("آرشیو @{channel} حذف شد"));
                    if current_archive()
                        .as_ref()
                        .is_some_and(|a| a.channel == channel)
                    {
                        current_archive.set(None);
                    }
                    if manage_detail()
                        .as_ref()
                        .is_some_and(|d| d.summary.channel == channel)
                    {
                        manage_detail.set(None);
                        active_tab.set(ActiveTab::Archives);
                    }
                    show_channel_info.set(false);
                    saved_archives.set(list_archives(&root, archive_sort()));
                }
                Err(e) => error_msg.set(e),
            },
            ConfirmAction::DeleteAllArchives { .. } => match delete_all_archives(&root) {
                Ok(n) => {
                    feedback_msg.set(format!("{n} کانال از حافظه حذف شد"));
                    current_archive.set(None);
                    manage_detail.set(None);
                    show_channel_info.set(false);
                    saved_archives.set(Vec::new());
                    active_tab.set(ActiveTab::Archives);
                }
                Err(e) => error_msg.set(e),
            },
            ConfirmAction::WipeAppWorkspace { .. } => match wipe_app_workspace() {
                Ok(freed) => {
                    feedback_msg.set(format!(
                        "پوشه داده‌های برنامه پاک شد ({})",
                        format_bytes(freed)
                    ));
                    current_archive.set(None);
                    manage_detail.set(None);
                    show_channel_info.set(false);
                    saved_archives.set(Vec::new());
                    downloaded_apk_path.set(None);
                    workspace_bytes.set(0);
                    if matches!(active_tab(), ActiveTab::Manage | ActiveTab::Reader) {
                        active_tab.set(ActiveTab::Archives);
                    }
                }
                Err(e) => error_msg.set(e),
            },
        }
        workspace_bytes.set(app_workspace_bytes());
    };

    let app_css = build_app_css(dark_mode());
    let archives_list: Vec<ArchiveSummary> = saved_archives();
    let archives_count = archives_list.len();
    let total_disk_bytes: u64 = archives_list.iter().map(|a| a.total_bytes).sum();
    let total_orphan_bytes: u64 = archives_list.iter().map(|a| a.orphan_bytes).sum();
    let total_posts_all: usize = archives_list.iter().map(|a| a.post_count).sum();
    let in_channel_chat = active_tab() == ActiveTab::Reader && current_archive().is_some();
    let shell_cls = if in_channel_chat { "app-shell chat-mode" } else { "app-shell" };

    rsx! {
        style { "{app_css}" }

        div { class: "{shell_cls}", lang: "fa", dir: "rtl",
            // Minimal, uncluttered Top Header
            header { class: "topbar",
                if in_channel_chat {
                    if let Some(arch) = current_archive() {
                        div { class: "chat-header-start",
                            button {
                                class: "chrome-icon-btn",
                                title: "بازگشت",
                                onclick: move |_| {
                                    saved_archives.set(list_archives(&root_dir(), archive_sort()));
                                    active_tab.set(ActiveTab::Archives);
                                },
                                span { class: "icon-rtl-flip",
                                    svg {
                                        width: "20",
                                        height: "20",
                                        view_box: "0 0 24 24",
                                        fill: "none",
                                        stroke: "currentColor",
                                        stroke_width: "1.7",
                                        stroke_linecap: "round",
                                        stroke_linejoin: "round",
                                        polyline { points: "15 18 9 12 15 6" }
                                    }
                                }
                            }
                            button {
                                class: "channel-identity-btn",
                                onclick: move |_| show_channel_info.set(true),
                                ChannelAvatar {
                                    title: arch.title.clone(),
                                    channel: arch.channel.clone(),
                                    avatar_file: arch.avatar_file.clone(),
                                    srv_opt: media_srv(),
                                    large: false,
                                }
                                div { class: "chat-header-meta",
                                    span { class: "chat-header-title",
                                        bdi { "{arch.title}" }
                                    }
                                    span { class: "chat-header-sub tabular",
                                        if !arch.subscribers.is_empty() {
                                            "{arch.subscribers} عضو"
                                        } else {
                                            "{arch.post_count} پیام"
                                        }
                                    }
                                }
                            }
                        }
                        div { class: "topbar-left-actions",
                            button {
                                class: "chrome-icon-btn",
                                title: "بروزرسانی پیام‌های جدید",
                                onclick: move |_| {
                                    config.write().channel_input = arch.channel.clone();
                                    config.write().sync_existing = true;
                                    active_tab.set(ActiveTab::Download);
                                },
                                svg {
                                    width: "18",
                                    height: "18",
                                    view_box: "0 0 24 24",
                                    fill: "none",
                                    stroke: "currentColor",
                                    stroke_width: "1.6",
                                    stroke_linecap: "round",
                                    stroke_linejoin: "round",
                                    path { d: "M21 12a9 9 0 1 1-2.64-6.36" }
                                    polyline { points: "21 3 21 9 15 9" }
                                }
                            }
                            button {
                                class: "chrome-icon-btn",
                                title: "جستجو در چت",
                                onclick: move |_| show_chat_search.set(!show_chat_search()),
                                svg {
                                    width: "18",
                                    height: "18",
                                    view_box: "0 0 24 24",
                                    fill: "none",
                                    stroke: "currentColor",
                                    stroke_width: "1.5",
                                    stroke_linecap: "round",
                                    stroke_linejoin: "round",
                                    circle { cx: "11", cy: "11", r: "8" }
                                    path { d: "m21 21-4.3-4.3" }
                                }
                            }
                            button {
                                class: "chrome-icon-btn",
                                title: "منو",
                                onclick: move |_| {
                                    workspace_bytes.set(app_workspace_bytes());
                                    show_drawer.set(true);
                                },
                                if update_available().is_some() {
                                    span { class: "notif-dot" }
                                }
                                svg {
                                    width: "20",
                                    height: "20",
                                    view_box: "0 0 24 24",
                                    fill: "none",
                                    stroke: "currentColor",
                                    stroke_width: "1.6",
                                    stroke_linecap: "round",
                                    line { x1: "4", y1: "6", x2: "20", y2: "6" }
                                    line { x1: "4", y1: "12", x2: "20", y2: "12" }
                                    line { x1: "4", y1: "18", x2: "20", y2: "18" }
                                }
                            }
                        }
                    }
                } else {
                    // Main screens: ONLY TG Downloader + Left Hamburger Menu
                    span { class: "topbar-title", bdi { dir: "ltr", "TG Downloader" } }
                    div { class: "topbar-left-actions",
                        button {
                            class: "chrome-icon-btn",
                            title: "منو",
                            onclick: move |_| {
                                workspace_bytes.set(app_workspace_bytes());
                                show_drawer.set(true);
                            },
                            if update_available().is_some() {
                                span { class: "notif-dot" }
                            }
                            svg {
                                width: "20",
                                height: "20",
                                view_box: "0 0 24 24",
                                fill: "none",
                                stroke: "currentColor",
                                stroke_width: "1.6",
                                stroke_linecap: "round",
                                line { x1: "4", y1: "6", x2: "20", y2: "6" }
                                line { x1: "4", y1: "12", x2: "20", y2: "12" }
                                line { x1: "4", y1: "18", x2: "20", y2: "18" }
                            }
                        }
                    }
                }
            }

            main { class: if in_channel_chat { "content chat-content" } else { "content" },
                if !in_channel_chat {
                    if let Some(rel) = update_available() {
                        if !update_banner_dismissed() {
                            div { class: "notice notice-accent",
                                div { class: "notice-body",
                                    span { class: "switch-title",
                                        "نسخه جدید "
                                        bdi { dir: "ltr", "{rel.version}" }
                                        " منتشر شد"
                                    }
                                    if rel.size_bytes > 0 {
                                        span { class: "meta-muted tabular",
                                            bdi { dir: "ltr", "{format_bytes(rel.size_bytes)}" }
                                        }
                                    }
                                }
                                div { class: "actions-row",
                                    button {
                                        class: "btn-primary btn-primary-compact",
                                        onclick: move |_| show_update_modal.set(true),
                                        "آپدیت"
                                    }
                                    button {
                                        class: "btn-ghost",
                                        onclick: move |_| update_banner_dismissed.set(true),
                                        "بستن"
                                    }
                                }
                            }
                        }
                    }
                }

                if !feedback_msg().is_empty() {
                    div { class: "notice notice-ok",
                        span { "{feedback_msg}" }
                        button {
                            class: "btn-ghost",
                            onclick: move |_| feedback_msg.set(String::new()),
                            "بستن"
                        }
                    }
                }

                if !error_msg().is_empty() {
                    div { class: "notice notice-err",
                        span { "{error_msg}" }
                        button {
                            class: "btn-ghost",
                            onclick: move |_| error_msg.set(String::new()),
                            "بستن"
                        }
                    }
                }

                {
                    let tab_key = match active_tab() {
                        ActiveTab::Download => "tab-download",
                        ActiveTab::Reader => "tab-reader",
                        ActiveTab::Archives => "tab-archives",
                        ActiveTab::Manage => "tab-manage",
                        ActiveTab::Settings => "tab-settings",
                    };
                    rsx! {
                        div { key: "{tab_key}", class: "tab-view",
                if active_tab() == ActiveTab::Download {
                    div { class: "card",
                        div { class: "section-head",
                            span { class: "section-title", "دریافت کانال جدید" }
                            if !archives_list.is_empty() {
                                span { class: "meta-muted tabular", "{archives_list.len()} آرشیو" }
                            }
                        }

                        div { class: "field-group",
                            label { class: "field-label", "نشانی یا نام کاربری کانال" }
                            input {
                                class: "input input-ltr",
                                placeholder: "t.me/channel  یا  @channel",
                                value: "{config().channel_input}",
                                oninput: move |ev| config.write().channel_input = ev.value(),
                            }
                        }

                        div { class: "field-group",
                            label { class: "field-label", "تعداد صفحات برای دریافت" }
                            div { class: "pages-stack",
                                div { class: "pages-segments",
                                    for preset in [1usize, 3, 5, 10] {
                                        button {
                                            key: "{preset}",
                                            class: if config().pages == preset { "segment-btn active" } else { "segment-btn" },
                                            onclick: move |_| config.write().pages = preset,
                                            "{preset} صفحه"
                                        }
                                    }
                                }
                                div { class: "pages-custom-row",
                                    span { class: "meta-muted", "تعداد دلخواه (۱ تا ۱۰۰)" }
                                    div { class: "stepper",
                                        button {
                                            class: "stepper-btn",
                                            r#type: "button",
                                            onclick: move |_| {
                                                let cur = config().pages;
                                                config.write().pages = cur.saturating_sub(1).max(1);
                                            },
                                            "−"
                                        }
                                        input {
                                            class: "input-num input-ltr",
                                            r#type: "number",
                                            min: "1",
                                            max: "100",
                                            value: "{config().pages}",
                                            oninput: move |ev| {
                                                if let Ok(v) = ev.value().parse::<usize>() {
                                                    config.write().pages = v.clamp(1, 100);
                                                }
                                            },
                                        }
                                        button {
                                            class: "stepper-btn",
                                            r#type: "button",
                                            onclick: move |_| {
                                                let cur = config().pages;
                                                config.write().pages = (cur + 1).min(100);
                                            },
                                            "+"
                                        }
                                    }
                                }
                            }
                        }

                        div { class: "list-group",
                            SwitchRow {
                                title: "دریافت ویدئو و پیام صوتی",
                                desc: "تصاویر همیشه ذخیره می‌شوند",
                                checked: config().include_media,
                                on_toggle: move |_| {
                                    let curr = config().include_media;
                                    config.write().include_media = !curr;
                                },
                            }
                            SwitchRow {
                                title: "همگام‌سازی افزایشی",
                                desc: "فقط پیام‌های تازه به آرشیو اضافه شوند",
                                checked: config().sync_existing,
                                on_toggle: move |_| {
                                    let curr = config().sync_existing;
                                    config.write().sync_existing = !curr;
                                },
                            }
                        }

                        button {
                            class: "btn-primary",
                            disabled: is_loading(),
                            onclick: start_download,
                            if is_loading() {
                                span { class: "spinner" }
                                span { "در حال دریافت" }
                            } else {
                                span { "دریافت کانال" }
                            }
                        }

                        if !status_msg().is_empty() {
                            div { class: "notice notice-accent",
                                span { "{status_msg}" }
                            }
                        }

                        button {
                            class: "btn-ghost",
                            style: "align-self: center;",
                            onclick: move |_| {
                                workspace_bytes.set(app_workspace_bytes());
                                active_tab.set(ActiveTab::Settings);
                            },
                            "تنظیمات شبکه، DoH، پروکسی و حافظه"
                        }
                    }

                    if !archives_list.is_empty() {
                        div { class: "field-group",
                            div { class: "section-head",
                                span { class: "field-label", "کانال‌های اخیر" }
                                span { class: "meta-muted tabular", "{archives_list.len()} کانال" }
                            }
                            div { class: "list-group",
                                for arch in archives_list.iter().take(6) {
                                    {
                                        let ch = arch.channel.clone();
                                        let title = arch.title.clone();
                                        let posts = arch.post_count;
                                        let bytes = arch.total_bytes;
                                        rsx! {
                                            button {
                                                key: "{ch}",
                                                class: "list-row list-row-clickable",
                                                onclick: move |_| {
                                                    let root = root_dir();
                                                    if let Ok(loaded) = load_archive(&root, &ch) {
                                                        open_archive_in_reader(
                                                            loaded,
                                                            search_query,
                                                            media_filter,
                                                            show_chat_search,
                                                            highlighted_post_id,
                                                            current_archive,
                                                            active_tab,
                                                        );
                                                    }
                                                },
                                                div { class: "row-main",
                                                    ChannelAvatar {
                                                        title: title.clone(),
                                                        channel: arch.channel.clone(),
                                                        avatar_file: arch.avatar_file.clone(),
                                                        srv_opt: media_srv(),
                                                        large: false,
                                                    }
                                                    div { class: "switch-info",
                                                        span { class: "switch-title", bdi { "{title}" } }
                                                        span { class: "switch-desc tabular",
                                                            bdi { dir: "ltr", "@{arch.channel}" }
                                                            " — {posts} پیام"
                                                        }
                                                    }
                                                }
                                                div { class: "actions-row",
                                                    span { class: "meta-muted tabular", bdi { dir: "ltr", "{format_bytes(bytes)}" } }
                                                    span { class: "row-icon icon-rtl-flip",
                                                        svg {
                                                            width: "16",
                                                            height: "16",
                                                            view_box: "0 0 24 24",
                                                            fill: "none",
                                                            stroke: "currentColor",
                                                            stroke_width: "1.5",
                                                            stroke_linecap: "round",
                                                            stroke_linejoin: "round",
                                                            polyline { points: "9 18 15 12 9 6" }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                } else if active_tab() == ActiveTab::Reader {
                    if let Some(arch) = current_archive() {
                        {
                            let q = search_query().trim().to_lowercase();
                            let mf = media_filter();
                            let srv_opt = media_srv();
                            let dir_attr = text_dir().css_dir();

                            let mut filtered: Vec<_> = arch
                                .posts
                                .iter()
                                .filter(|p| {
                                    let matches_text = q.is_empty()
                                        || p.text.to_lowercase().contains(&q)
                                        || p.author.to_lowercase().contains(&q);
                                    if !matches_text {
                                        return false;
                                    }
                                    match mf {
                                        ReaderMediaFilter::All => true,
                                        ReaderMediaFilter::Images => p.media.iter().any(|m| {
                                            m.kind == MediaKind::Image && m.local_file.is_some()
                                        }),
                                        ReaderMediaFilter::Videos => p.media.iter().any(|m| {
                                            m.kind == MediaKind::Video && m.local_file.is_some()
                                        }),
                                        ReaderMediaFilter::Audio => p.media.iter().any(|m| {
                                            m.kind == MediaKind::Audio && m.local_file.is_some()
                                        }),
                                        ReaderMediaFilter::TextOnly => p
                                            .media
                                            .iter()
                                            .all(|m| m.local_file.is_none()),
                                    }
                                })
                                .cloned()
                                .collect();

                            // Authentic Telegram chat order: oldest at top -> latest at bottom
                            if !chat_newest_bottom() {
                                filtered.reverse();
                            }

                            let mut last_date = String::new();

                            rsx! {
                                if show_chat_search() {
                                    div { class: "chat-search-bar",
                                        input {
                                            class: "input",
                                            r#type: "search",
                                            placeholder: "جستجو در پیام‌های کانال",
                                            value: "{search_query}",
                                            oninput: move |ev| search_query.set(ev.value()),
                                        }
                                        div { class: "segment-group",
                                            for f in [
                                                ReaderMediaFilter::All,
                                                ReaderMediaFilter::Images,
                                                ReaderMediaFilter::Videos,
                                                ReaderMediaFilter::Audio,
                                                ReaderMediaFilter::TextOnly,
                                            ] {
                                                button {
                                                    class: if mf == f { "segment-btn active" } else { "segment-btn" },
                                                    onclick: move |_| media_filter.set(f),
                                                    "{f.label()}"
                                                }
                                            }
                                        }
                                    }
                                }

                                if filtered.is_empty() {
                                    div { class: "card",
                                        span { class: "meta-muted", "پیامی مطابق جستجو یا فیلتر پیدا نشد" }
                                    }
                                } else {
                                    div { class: "chat-feed",
                                        for post in filtered {
                                            {
                                                let (day_str, time_str) = split_datetime_parts(&post.datetime);
                                                let show_date_badge = !day_str.is_empty() && day_str != last_date;
                                                if show_date_badge {
                                                    last_date = day_str.to_string();
                                                }

                                                let post_images: Vec<String> = match srv_opt.as_ref() {
                                                    Some(srv) => post
                                                        .media
                                                        .iter()
                                                        .filter(|m| m.kind == MediaKind::Image)
                                                        .filter_map(|m| {
                                                            m.local_file.as_ref().and_then(|f| {
                                                                if arch.avatar_file.as_deref() == Some(f.as_str()) {
                                                                    None
                                                                } else {
                                                                    Some(format!("http://127.0.0.1:{}/{}/{}/{f}", srv.port, srv.token, arch.channel))
                                                                }
                                                            })
                                                        })
                                                        .collect(),
                                                    None => Vec::new(),
                                                };
                                                let has_videos = srv_opt.is_some()
                                                    && post.media.iter().any(|m| m.kind == MediaKind::Video && m.local_file.is_some());
                                                let has_top_media = !post_images.is_empty() || has_videos;
                                                let has_reply = !post.reply_preview.is_empty() || !post.reply_author.is_empty() || post.reply_to_id.is_some();
                                                let has_head = !post.forwarded_from.is_empty() || has_reply;
                                                let img_grid_class = if post_images.len() <= 1 { "media-grid single" } else { "media-grid" };
                                                let ch_name = arch.channel.clone();
                                                let pid = post.id;
                                                let is_hl = highlighted_post_id() == Some(pid);
                                                let bubble_cls = if is_hl { "msg-bubble msg-highlight" } else { "msg-bubble" };
                                                let body_cls = if has_top_media { "tg-bubble-body flush-top" } else { "tg-bubble-body" };
                                                let reply_target = post.reply_to_id;
                                                let post_id_set: bool = reply_target
                                                    .is_some_and(|rid| arch.posts.iter().any(|cand| cand.id == rid));
                                                let show_author_sig = !post.author.is_empty()
                                                    && post.author.trim() != arch.title.trim()
                                                    && !arch.title.contains(post.author.trim());

                                                rsx! {
                                                    div {
                                                        key: "{post.id}",
                                                        style: "display: flex; flex-direction: column; gap: 8px; width: 100%;",
                                                        if show_date_badge {
                                                            div { class: "date-divider",
                                                                bdi { dir: "ltr", "{day_str}" }
                                                            }
                                                        }
                                                        div {
                                                            id: "post-{post.id}",
                                                            class: "tg-msg-row",
                                                        div { class: "{bubble_cls}",
                                                            if has_head {
                                                                div { class: "tg-bubble-head",
                                                                    if !post.forwarded_from.is_empty() {
                                                                        div { class: "fwd-line",
                                                                            "فوروارد از "
                                                                            bdi { "{post.forwarded_from}" }
                                                                        }
                                                                    }
                                                                    if has_reply {
                                                                        button {
                                                                            class: "reply-rail-btn",
                                                                            onclick: move |_| {
                                                                                if let Some(tid) = reply_target {
                                                                                    if post_id_set {
                                                                                        search_query.set(String::new());
                                                                                        media_filter.set(ReaderMediaFilter::All);
                                                                                        highlighted_post_id.set(Some(tid));
                                                                                        spawn(async move {
                                                                                            let js = format!(
                                                                                                "const el = document.getElementById('post-{tid}'); if (el) el.scrollIntoView({{ behavior: 'smooth', block: 'center' }});"
                                                                                            );
                                                                                            let _ = document::eval(&js).await;
                                                                                        });
                                                                                    } else {
                                                                                        feedback_msg.set(format!(
                                                                                            "پیام #{tid} در صفحات دانلودشده فعلی موجود نیست"
                                                                                        ));
                                                                                    }
                                                                                }
                                                                            },
                                                                            span { class: "reply-author",
                                                                                if !post.reply_author.is_empty() {
                                                                                    bdi { "{post.reply_author}" }
                                                                                } else if let Some(tid) = reply_target {
                                                                                    bdi { dir: "ltr", "پاسخ به #{tid}" }
                                                                                } else {
                                                                                    "پاسخ"
                                                                                }
                                                                            }
                                                                            if !post.reply_preview.is_empty() {
                                                                                span { class: "reply-text", dir: "{dir_attr}", "{post.reply_preview}" }
                                                                            }
                                                                        }
                                                                    }
                                                                }
                                                            }

                                                            if !post_images.is_empty() {
                                                                div { class: "{img_grid_class}",
                                                                    for (idx, uri) in post_images.iter().enumerate() {
                                                                        img {
                                                                            key: "{idx}",
                                                                            class: "post-img",
                                                                            src: "{uri}",
                                                                            onclick: {
                                                                                let all_imgs = post_images.clone();
                                                                                move |_| lightbox_state.set(Some((all_imgs.clone(), idx)))
                                                                            }
                                                                        }
                                                                    }
                                                                }
                                                            }

                                                            for m in post.media.iter() {
                                                                if m.kind == MediaKind::Video
                                                                    && let Some(ref fname) = m.local_file
                                                                    && let Some(ref srv) = srv_opt
                                                                {
                                                                    video {
                                                                        class: "post-video",
                                                                        controls: true,
                                                                        preload: "metadata",
                                                                        src: "http://127.0.0.1:{srv.port}/{srv.token}/{arch.channel}/{fname}"
                                                                    }
                                                                }
                                                            }

                                                            div { class: "{body_cls}",
                                                                for m in post.media.iter() {
                                                                    if m.kind == MediaKind::Audio
                                                                        && let Some(ref fname) = m.local_file
                                                                        && let Some(ref srv) = srv_opt
                                                                    {
                                                                        audio {
                                                                            class: "post-audio",
                                                                            controls: true,
                                                                            preload: "metadata",
                                                                            src: "http://127.0.0.1:{srv.port}/{srv.token}/{arch.channel}/{fname}"
                                                                        }
                                                                    }
                                                                }

                                                                if !post.html_text.is_empty() {
                                                                    div {
                                                                        class: "post-body",
                                                                        dir: "{dir_attr}",
                                                                        dangerous_inner_html: "{post.html_text}"
                                                                    }
                                                                }

                                                                div { class: "tg-meta",
                                                                    button {
                                                                        class: "mini-link danger",
                                                                        title: "حذف پیام",
                                                                        onclick: move |_| {
                                                                            confirm_action.set(Some(ConfirmAction::DeletePost {
                                                                                channel: ch_name.clone(),
                                                                                post_id: pid,
                                                                            }));
                                                                        },
                                                                        svg {
                                                                            width: "13",
                                                                            height: "13",
                                                                            view_box: "0 0 24 24",
                                                                            fill: "none",
                                                                            stroke: "currentColor",
                                                                            stroke_width: "1.6",
                                                                            stroke_linecap: "round",
                                                                            stroke_linejoin: "round",
                                                                            polyline { points: "3 6 5 6 21 6" }
                                                                            path { d: "M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6" }
                                                                            path { d: "M10 11v6" }
                                                                            path { d: "M14 11v6" }
                                                                        }
                                                                    }
                                                                    div { class: "tg-meta-stamp",
                                                                        if !post.views.is_empty() {
                                                                            span { class: "tg-views",
                                                                                svg {
                                                                                    width: "13",
                                                                                    height: "13",
                                                                                    view_box: "0 0 24 24",
                                                                                    fill: "none",
                                                                                    stroke: "currentColor",
                                                                                    stroke_width: "1.7",
                                                                                    stroke_linecap: "round",
                                                                                    stroke_linejoin: "round",
                                                                                    path { d: "M2 12s3.5-6 10-6 10 6 10 6-3.5 6-10 6-10-6-10-6Z" }
                                                                                    circle { cx: "12", cy: "12", r: "2.5" }
                                                                                }
                                                                                bdi { dir: "ltr", "{post.views}" }
                                                                            }
                                                                        }
                                                                        if show_author_sig {
                                                                            span { bdi { "{post.author}" } }
                                                                        }
                                                                        if !time_str.is_empty() {
                                                                            span { bdi { dir: "ltr", "{time_str}" } }
                                                                        }
                                                                    }
                                                                }
                                                            }
                                                        }

                                                        if post.url.starts_with("https://t.me/") || post.url.starts_with("https://telegram.me/") {
                                                            a {
                                                                class: "tg-side-btn",
                                                                href: "{post.url}",
                                                                target: "_blank",
                                                                rel: "noopener noreferrer",
                                                                title: "مشاهده در تلگرام",
                                                                svg {
                                                                    width: "14",
                                                                    height: "14",
                                                                    view_box: "0 0 24 24",
                                                                    fill: "none",
                                                                    stroke: "currentColor",
                                                                    stroke_width: "1.8",
                                                                    stroke_linecap: "round",
                                                                    stroke_linejoin: "round",
                                                                    polyline { points: "15 14 20 9 15 4" }
                                                                    path { d: "M4 20v-7a4 4 0 0 1 4-4h12" }
                                                                }
                                                            }
                                                        }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }

                                    // Anchor at bottom so Telegram chat opens at latest post automatically
                                    {
                                        let no_search = q.is_empty();
                                        rsx! {
                                            div {
                                                id: "chat-bottom-anchor",
                                                style: "height: 1px;",
                                                onmounted: move |_| {
                                                    if chat_newest_bottom() && no_search && highlighted_post_id().is_none() {
                                                        spawn(async move {
                                                            let _ = document::eval("const el = document.getElementById('chat-bottom-anchor'); if (el) el.scrollIntoView({ behavior: 'auto' });").await;
                                                        });
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }

                                // Floating Scroll-to-Bottom Button
                                button {
                                    class: "fab-scroll-bottom",
                                    title: "رفتن به آخرین پیام",
                                    onclick: move |_| {
                                        spawn(async move {
                                            let _ = document::eval("const el = document.getElementById('chat-bottom-anchor'); if (el) el.scrollIntoView({ behavior: 'smooth' });").await;
                                        });
                                    },
                                    svg {
                                        width: "18",
                                        height: "18",
                                        view_box: "0 0 24 24",
                                        fill: "none",
                                        stroke: "currentColor",
                                        stroke_width: "1.8",
                                        stroke_linecap: "round",
                                        stroke_linejoin: "round",
                                        polyline { points: "6 9 12 15 18 9" }
                                    }
                                }
                            }
                        }
                    } else {
                        div { class: "card",
                            span { class: "section-title", "کانالی انتخاب نشده است" }
                            span { class: "meta-muted", "از بخش دریافت یا آرشیوها یک کانال را باز کنید" }
                        }
                    }
                } else if active_tab() == ActiveTab::Archives {
                    div { class: "card",
                        div { class: "section-head",
                            span { class: "section-title", "حافظه و آرشیوها" }
                            span { class: "meta-muted tabular", bdi { dir: "ltr", "{format_bytes(total_disk_bytes)}" } }
                        }

                        div { class: "stat-strip",
                            div { class: "stat-cell",
                                span { class: "stat-val", bdi { dir: "ltr", "{format_bytes(total_disk_bytes)}" } }
                                span { class: "stat-lbl", "فضای کل" }
                            }
                            div { class: "stat-cell",
                                span { class: "stat-val", "{archives_list.len()}" }
                                span { class: "stat-lbl", "کانال" }
                            }
                            div { class: "stat-cell",
                                span { class: "stat-val", "{total_posts_all}" }
                                span { class: "stat-lbl", "پیام" }
                            }
                        }

                        if !archives_list.is_empty() {
                            input {
                                class: "input",
                                r#type: "search",
                                placeholder: "فیلتر کانال",
                                value: "{archive_search}",
                                oninput: move |ev| archive_search.set(ev.value()),
                            }

                            div { class: "actions-row", style: "justify-content: space-between;",
                                div { class: "segment-group",
                                    for s in [
                                        ArchiveSortOrder::Newest,
                                        ArchiveSortOrder::Largest,
                                        ArchiveSortOrder::MostPosts,
                                    ] {
                                        button {
                                            class: if archive_sort() == s { "segment-btn active" } else { "segment-btn" },
                                            onclick: move |_| {
                                                archive_sort.set(s);
                                                saved_archives.set(list_archives(&root_dir(), s));
                                            },
                                            "{s.label()}"
                                        }
                                    }
                                }
                                div { class: "actions-row",
                                    if total_orphan_bytes > 0 {
                                        button {
                                            class: "btn",
                                            onclick: move |_| {
                                                let root = root_dir();
                                                if let Ok((c, b)) = clean_all_orphans(&root) {
                                                    feedback_msg.set(format!(
                                                        "{c} فایل بلااستفاده حذف و {} آزاد شد",
                                                        format_bytes(b)
                                                    ));
                                                    saved_archives.set(list_archives(&root, archive_sort()));
                                                    workspace_bytes.set(app_workspace_bytes());
                                                }
                                            },
                                            "پاک‌سازی ({format_bytes(total_orphan_bytes)})"
                                        }
                                    }
                                    button {
                                        class: "btn btn-danger",
                                        onclick: move |_| {
                                            confirm_action.set(Some(ConfirmAction::DeleteAllArchives {
                                                count: archives_count,
                                                bytes: total_disk_bytes,
                                            }));
                                        },
                                        "حذف همه"
                                    }
                                }
                            }
                        }
                    }

                    if archives_list.is_empty() {
                        div { class: "card",
                            span { class: "meta-muted", "هنوز هیچ کانالی ذخیره نشده است" }
                        }
                    } else {
                        {
                            let aq = archive_search().trim().to_lowercase();
                            let visible_archives: Vec<_> = archives_list
                                .iter()
                                .filter(|a| {
                                    aq.is_empty()
                                        || a.channel.to_lowercase().contains(&aq)
                                        || a.title.to_lowercase().contains(&aq)
                                })
                                .cloned()
                                .collect();

                            rsx! {
                                for item in visible_archives {
                                    {
                                        let ch_open = item.channel.clone();
                                        let ch_manage = item.channel.clone();
                                        let ch_sync = item.channel.clone();
                                        let ch_del = item.channel.clone();
                                        let ch_bytes = item.total_bytes;
                                        let updated_str = format_unix_utc(item.exported_at_unix);

                                        rsx! {
                                            div { key: "{item.channel}", class: "card",
                                                div { class: "section-head",
                                                    div { class: "row-main",
                                                        ChannelAvatar {
                                                            title: item.title.clone(),
                                                            channel: item.channel.clone(),
                                                            avatar_file: item.avatar_file.clone(),
                                                            srv_opt: media_srv(),
                                                            large: false,
                                                        }
                                                        div {
                                                            div { class: "section-title", bdi { "{item.title}" } }
                                                            div { class: "meta-muted", bdi { dir: "ltr", "@{item.channel}" } }
                                                        }
                                                    }
                                                    span { class: "meta-secondary tabular", bdi { dir: "ltr", "{format_bytes(item.total_bytes)}" } }
                                                }

                                                div { class: "actions-row meta-muted tabular", style: "gap: 12px;",
                                                    span { "{item.post_count} پیام" }
                                                    if item.image_count > 0 {
                                                        span { "{item.image_count} عکس ({format_bytes(item.image_bytes)})" }
                                                    }
                                                    if item.video_count > 0 {
                                                        span { "{item.video_count} ویدئو ({format_bytes(item.video_bytes)})" }
                                                    }
                                                    if item.audio_count > 0 {
                                                        span { "{item.audio_count} صوت ({format_bytes(item.audio_bytes)})" }
                                                    }
                                                    if item.orphan_count > 0 {
                                                        span { style: "color: var(--negative);", "{item.orphan_count} اضافی" }
                                                    }
                                                }

                                                div { class: "meta-muted tabular",
                                                    "آخرین دریافت: "
                                                    bdi { dir: "ltr", "{updated_str}" }
                                                }

                                                div { class: "actions-row",
                                                    button {
                                                        class: "btn btn-accent-outline",
                                                        onclick: move |_| {
                                                            let root = root_dir();
                                                            if let Ok(arch) = load_archive(&root, &ch_open) {
                                                                open_archive_in_reader(
                                                                    arch,
                                                                    search_query,
                                                                    media_filter,
                                                                    show_chat_search,
                                                                    highlighted_post_id,
                                                                    current_archive,
                                                                    active_tab,
                                                                );
                                                            }
                                                        },
                                                        "باز کردن چت"
                                                    }
                                                    button {
                                                        class: "btn",
                                                        onclick: move |_| {
                                                            let root = root_dir();
                                                            open_channel_manager(
                                                                &root,
                                                                &ch_manage,
                                                                manage_detail,
                                                                manage_filter,
                                                                manage_orphans_only,
                                                                active_tab,
                                                            );
                                                        },
                                                        "مدیریت"
                                                    }
                                                    button {
                                                        class: "btn",
                                                        onclick: move |_| {
                                                            config.write().channel_input = ch_sync.clone();
                                                            config.write().sync_existing = true;
                                                            active_tab.set(ActiveTab::Download);
                                                        },
                                                        "بروزرسانی"
                                                    }
                                                    button {
                                                        class: "btn btn-danger",
                                                        onclick: move |_| {
                                                            confirm_action.set(Some(ConfirmAction::DeleteChannel {
                                                                channel: ch_del.clone(),
                                                                bytes: ch_bytes,
                                                            }));
                                                        },
                                                        "حذف"
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                } else if active_tab() == ActiveTab::Settings {
                    // Dedicated Settings Screen
                    div { class: "card",
                        span { class: "section-title", "ظاهر و خوانش" }
                        div { class: "list-group",
                            SwitchRow {
                                title: "حالت تیره",
                                desc: "پوسته گرافیت مناسب مطالعه در شب",
                                checked: dark_mode(),
                                on_toggle: move |_| dark_mode.set(!dark_mode()),
                            }
                            SwitchRow {
                                title: "ترتیب چت تلگرامی (آخرین پیام پایین)",
                                desc: "نمایش پیام‌ها از قدیم به جدید با اسکرول به بالا",
                                checked: chat_newest_bottom(),
                                on_toggle: move |_| chat_newest_bottom.set(!chat_newest_bottom()),
                            }
                        }
                        div { class: "field-group",
                            span { class: "field-label", "جهت پیش‌فرض متن پیام‌ها" }
                            div { class: "segment-group",
                                for td in [TextDirection::Auto, TextDirection::Rtl, TextDirection::Ltr] {
                                    button {
                                        class: if text_dir() == td { "segment-btn active" } else { "segment-btn" },
                                        onclick: move |_| text_dir.set(td),
                                        "{td.label()}"
                                    }
                                }
                            }
                        }
                    }

                    div { class: "card",
                        span { class: "section-title", "تنظیمات دانلود" }
                        div { class: "field-group",
                            span { class: "field-label", "سقف حجم هر ویدئو یا فایل صوتی" }
                            div { class: "segment-group",
                                for mb in [10u64, 25, 50, 100] {
                                    button {
                                        key: "{mb}",
                                        class: if config().max_media_mb == mb { "segment-btn active" } else { "segment-btn" },
                                        onclick: move |_| config.write().max_media_mb = mb,
                                        bdi { dir: "ltr", "{mb} MB" }
                                    }
                                }
                            }
                        }
                        div { class: "list-group",
                            SwitchRow {
                                title: "دریافت ویدئو و صوت",
                                desc: "ذخیره فایل‌های سنگین علاوه بر تصاویر",
                                checked: config().include_media,
                                on_toggle: move |_| {
                                    let curr = config().include_media;
                                    config.write().include_media = !curr;
                                },
                            }
                            SwitchRow {
                                title: "همگام‌سازی افزایشی",
                                desc: "نادیده گرفتن پیام‌ها و فایل‌های قبلی",
                                checked: config().sync_existing,
                                on_toggle: move |_| {
                                    let curr = config().sync_existing;
                                    config.write().sync_existing = !curr;
                                },
                            }
                        }
                    }

                    div { class: "card",
                        span { class: "section-title", "شبکه و ضد فیلترینگ" }
                        div { class: "field-group",
                            label { class: "field-label", "آی‌پی لبه گوگل" }
                            input {
                                class: "input input-ltr",
                                value: "{config().google_ip}",
                                oninput: move |ev| config.write().google_ip = ev.value(),
                            }
                        }
                        div { class: "field-group",
                            label { class: "field-label", "پراکسی سفارشی" }
                            input {
                                class: "input input-ltr",
                                placeholder: "socks5://127.0.0.1:1080",
                                value: "{config().proxy}",
                                oninput: move |ev| config.write().proxy = ev.value(),
                            }
                        }
                        div { class: "list-group",
                            SwitchRow {
                                title: "اتصال مستقیم به تلگرام",
                                desc: "مناسب زمان استفاده از VPN یا دسترسی آزاد",
                                checked: config().direct,
                                on_toggle: move |_| {
                                    let curr = config().direct;
                                    config.write().direct = !curr;
                                },
                            }
                            SwitchRow {
                                title: "کشف آی‌پی با DNS-over-HTTPS",
                                desc: "عبور از مسمومیت DNS با ۶ سرور رمزنگاری‌شده",
                                checked: config().use_doh,
                                on_toggle: move |_| {
                                    let curr = config().use_doh;
                                    config.write().use_doh = !curr;
                                },
                            }
                            SwitchRow {
                                title: "چرخش خودکار آی‌پی و مسیر",
                                desc: "تعویض سوکت و مسیر هنگام خطا یا فیلترینگ",
                                checked: config().auto_rotate_ip,
                                on_toggle: move |_| {
                                    let curr = config().auto_rotate_ip;
                                    config.write().auto_rotate_ip = !curr;
                                },
                            }
                            SwitchRow {
                                title: "کنترل نرخ و رفتار مرورگر",
                                desc: "تاخیر هوشمند و HTTP/2 برای کاهش خطای ۴۲۹",
                                checked: config().stealth_pacing,
                                on_toggle: move |_| {
                                    let curr = config().stealth_pacing;
                                    config.write().stealth_pacing = !curr;
                                },
                            }
                            SwitchRow {
                                title: "تایید گواهی SSL آسان‌گیرانه",
                                desc: "فقط در صورت بروز خطای گواهی در شبکه محدود",
                                checked: config().insecure,
                                on_toggle: move |_| {
                                    let curr = config().insecure;
                                    config.write().insecure = !curr;
                                },
                            }
                        }
                    }

                    {
                        let ws_path = app_workspace_root().to_string_lossy().into_owned();
                        let ws_bytes = workspace_bytes();
                        let ws_exists = ws_bytes > 0 || app_workspace_root().exists();
                        rsx! {
                            div { class: "card",
                                div { class: "section-head",
                                    span { class: "section-title", "پوشه یکپارچه داده‌های اپ" }
                                    span { class: "meta-muted tabular",
                                        if ws_exists {
                                            bdi { dir: "ltr", "{format_bytes(ws_bytes)}" }
                                        } else {
                                            "پاک شده"
                                        }
                                    }
                                }
                                div { class: "mono meta-muted", style: "word-break: break-all;",
                                    bdi { dir: "ltr", "{ws_path}" }
                                }
                                span { class: "meta-muted",
                                    "کل آرشیوها و فایل‌های آپدیت در همین یک پوشه نگه داشته می‌شوند و پس از پاک کردن، هنگام دانلود بعدی خودکار ساخته می‌شود"
                                }
                                button {
                                    class: "btn btn-danger",
                                    disabled: !ws_exists || is_loading(),
                                    onclick: move |_| {
                                        let cur = app_workspace_bytes();
                                        confirm_action.set(Some(ConfirmAction::WipeAppWorkspace { bytes: cur }));
                                    },
                                    "پاک‌سازی کامل پوشه برنامه"
                                }
                            }
                        }
                    }

                    div { class: "card",
                        div { class: "section-head",
                            span { class: "section-title", "بروزرسانی و اطلاعات نسخه" }
                            span { class: "meta-muted tabular",
                                bdi { dir: "ltr", "{APP_VERSION} ({preferred_arch_label()})" }
                            }
                        }
                        button {
                            class: "btn",
                            disabled: is_checking_update(),
                            onclick: manual_check_update,
                            if is_checking_update() {
                                span { class: "spinner" }
                                span { "در حال بررسی" }
                            } else if update_available().is_some() {
                                span { "مشاهده نسخه جدید آماده" }
                            } else {
                                span { "بررسی بروزرسانی جدید" }
                            }
                        }
                    }
                } else {
                    // ActiveTab::Manage
                    if let Some(detail) = manage_detail() {
                        {
                            let sum = detail.summary.clone();
                            let ch = sum.channel.clone();
                            let total_f = sum.total_bytes.max(1) as f64;
                            let pct_img = (sum.image_bytes as f64 / total_f) * 100.0;
                            let pct_vid = (sum.video_bytes as f64 / total_f) * 100.0;
                            let pct_aud = (sum.audio_bytes as f64 / total_f) * 100.0;
                            let pct_orp = (sum.orphan_bytes as f64 / total_f) * 100.0;

                            let mf = manage_filter();
                            let only_orp = manage_orphans_only();
                            let manage_srv_opt = media_srv();
                            let filtered_files: Vec<_> = detail
                                .files
                                .iter()
                                .filter(|f| {
                                    if only_orp && !f.is_orphan {
                                        return false;
                                    }
                                    match mf {
                                        Some(k) => f.kind == Some(k),
                                        None => true,
                                    }
                                })
                                .cloned()
                                .collect();

                            let ch_open = ch.clone();
                            let ch_vid = ch.clone();
                            let ch_aud = ch.clone();
                            let ch_all_m = ch.clone();
                            let ch_orp = ch.clone();
                            let ch_t20 = ch.clone();
                            let ch_t50 = ch.clone();
                            let ch_del = ch.clone();

                            rsx! {
                                div { class: "card",
                                    div { class: "section-head",
                                        div {
                                            div { class: "section-title",
                                                "مدیریت "
                                                bdi { dir: "ltr", "@{sum.channel}" }
                                            }
                                            if !sum.title.is_empty() {
                                                div { class: "meta-muted", bdi { "{sum.title}" } }
                                            }
                                        }
                                        div { class: "actions-row",
                                            button {
                                                class: "btn",
                                                onclick: move |_| active_tab.set(ActiveTab::Archives),
                                                "بازگشت"
                                            }
                                            button {
                                                class: "btn btn-accent-outline",
                                                onclick: move |_| {
                                                    let root = root_dir();
                                                    if let Ok(arch) = load_archive(&root, &ch_open) {
                                                        open_archive_in_reader(
                                                            arch,
                                                            search_query,
                                                            media_filter,
                                                            show_chat_search,
                                                            highlighted_post_id,
                                                            current_archive,
                                                            active_tab,
                                                        );
                                                    }
                                                },
                                                "چت کانال"
                                            }
                                        }
                                    }

                                    div { class: "ledger-track",
                                        div { class: "seg-img", style: "width: {pct_img:.1}%;" }
                                        div { class: "seg-vid", style: "width: {pct_vid:.1}%;" }
                                        div { class: "seg-aud", style: "width: {pct_aud:.1}%;" }
                                        div { class: "seg-orp", style: "width: {pct_orp:.1}%;" }
                                    }

                                    div { class: "stat-strip",
                                        div { class: "stat-cell",
                                            span { class: "stat-val", bdi { dir: "ltr", "{format_bytes(sum.total_bytes)}" } }
                                            span { class: "stat-lbl", "حجم کل" }
                                        }
                                        div { class: "stat-cell",
                                            span { class: "stat-val", "{sum.post_count}" }
                                            span { class: "stat-lbl", "پیام" }
                                        }
                                        div { class: "stat-cell",
                                            span { class: "stat-val", "{detail.files.len()}" }
                                            span { class: "stat-lbl", "فایل" }
                                        }
                                    }

                                    div { class: "field-group",
                                        span { class: "field-label", "پاک‌سازی فضا" }
                                        div { class: "actions-row",
                                            if sum.video_count > 0 {
                                                button {
                                                    class: "btn",
                                                    onclick: move |_| {
                                                        confirm_action.set(Some(ConfirmAction::PurgeMedia {
                                                            channel: ch_vid.clone(),
                                                            kind: Some(MediaKind::Video),
                                                        }));
                                                    },
                                                    "حذف ویدئوها ({format_bytes(sum.video_bytes)})"
                                                }
                                            }
                                            if sum.audio_count > 0 {
                                                button {
                                                    class: "btn",
                                                    onclick: move |_| {
                                                        confirm_action.set(Some(ConfirmAction::PurgeMedia {
                                                            channel: ch_aud.clone(),
                                                            kind: Some(MediaKind::Audio),
                                                        }));
                                                    },
                                                    "حذف صداها ({format_bytes(sum.audio_bytes)})"
                                                }
                                            }
                                            if sum.image_count + sum.video_count + sum.audio_count > 0 {
                                                button {
                                                    class: "btn btn-danger",
                                                    onclick: move |_| {
                                                        confirm_action.set(Some(ConfirmAction::PurgeMedia {
                                                            channel: ch_all_m.clone(),
                                                            kind: None,
                                                        }));
                                                    },
                                                    "حذف همه رسانه‌ها"
                                                }
                                            }
                                            if sum.orphan_count > 0 {
                                                button {
                                                    class: "btn",
                                                    onclick: move |_| {
                                                        let root = root_dir();
                                                        if let Ok((c, b)) = clean_orphan_files(&root, &ch_orp) {
                                                            feedback_msg.set(format!(
                                                                "{c} فایل اضافی پاک و {} آزاد شد",
                                                                format_bytes(b)
                                                            ));
                                                            saved_archives.set(list_archives(&root, archive_sort()));
                                                            workspace_bytes.set(app_workspace_bytes());
                                                            open_channel_manager(
                                                                &root,
                                                                &ch_orp,
                                                                manage_detail,
                                                                manage_filter,
                                                                manage_orphans_only,
                                                                active_tab,
                                                            );
                                                        }
                                                    },
                                                    "حذف فایل‌های اضافی ({format_bytes(sum.orphan_bytes)})"
                                                }
                                            }
                                            if sum.post_count > 50 {
                                                button {
                                                    class: "btn",
                                                    onclick: move |_| {
                                                        confirm_action.set(Some(ConfirmAction::TrimPosts {
                                                            channel: ch_t50.clone(),
                                                            keep: 50,
                                                        }));
                                                    },
                                                    "حفظ ۵۰ پیام آخر"
                                                }
                                            }
                                            if sum.post_count > 20 {
                                                button {
                                                    class: "btn",
                                                    onclick: move |_| {
                                                        confirm_action.set(Some(ConfirmAction::TrimPosts {
                                                            channel: ch_t20.clone(),
                                                            keep: 20,
                                                        }));
                                                    },
                                                    "حفظ ۲۰ پیام آخر"
                                                }
                                            }
                                            button {
                                                class: "btn btn-danger",
                                                onclick: move |_| {
                                                    confirm_action.set(Some(ConfirmAction::DeleteChannel {
                                                        channel: ch_del.clone(),
                                                        bytes: sum.total_bytes,
                                                    }));
                                                },
                                                "حذف کانال"
                                            }
                                        }
                                    }
                                }

                                div { class: "card",
                                    div { class: "section-head",
                                        span { class: "section-title", "فایل‌های ذخیره‌شده" }
                                        span { class: "meta-muted tabular", "{filtered_files.len()} مورد" }
                                    }
                                    div { class: "segment-group",
                                        button {
                                            class: if mf.is_none() && !only_orp { "segment-btn active" } else { "segment-btn" },
                                            onclick: move |_| {
                                                manage_filter.set(None);
                                                manage_orphans_only.set(false);
                                            },
                                            "همه"
                                        }
                                        button {
                                            class: if mf == Some(MediaKind::Image) { "segment-btn active" } else { "segment-btn" },
                                            onclick: move |_| {
                                                manage_filter.set(Some(MediaKind::Image));
                                                manage_orphans_only.set(false);
                                            },
                                            "عکس"
                                        }
                                        button {
                                            class: if mf == Some(MediaKind::Video) { "segment-btn active" } else { "segment-btn" },
                                            onclick: move |_| {
                                                manage_filter.set(Some(MediaKind::Video));
                                                manage_orphans_only.set(false);
                                            },
                                            "ویدئو"
                                        }
                                        button {
                                            class: if mf == Some(MediaKind::Audio) { "segment-btn active" } else { "segment-btn" },
                                            onclick: move |_| {
                                                manage_filter.set(Some(MediaKind::Audio));
                                                manage_orphans_only.set(false);
                                            },
                                            "صوت"
                                        }
                                        if sum.orphan_count > 0 {
                                            button {
                                                class: if only_orp { "segment-btn active" } else { "segment-btn" },
                                                onclick: move |_| {
                                                    manage_filter.set(None);
                                                    manage_orphans_only.set(true);
                                                },
                                                "اضافی"
                                            }
                                        }
                                    }

                                    if filtered_files.is_empty() {
                                        span { class: "meta-muted", "فایلی در این دسته وجود ندارد" }
                                    } else {
                                        div { class: "list-group",
                                            for f in filtered_files {
                                                {
                                                    let fname_del = f.filename.clone();
                                                    let ch_fdel = ch.clone();
                                                    let fbytes = f.bytes;
                                                    let thumb_uri = if f.kind == Some(MediaKind::Image) {
                                                        manage_srv_opt.as_ref().map(|srv| {
                                                            format!("http://127.0.0.1:{}/{}/{ch}/{}", srv.port, srv.token, f.filename)
                                                        })
                                                    } else {
                                                        None
                                                    };
                                                    let kind_lbl = f.kind.map(|k| k.label_fa()).unwrap_or("فایل");
                                                    let posts_lbl = if f.is_orphan {
                                                        "بدون پیام مرتبط".to_string()
                                                    } else {
                                                        let ids: Vec<String> = f.linked_post_ids.iter().map(|id| format!("#{id}")).collect();
                                                        format!("پیام {}", ids.join("، "))
                                                    };

                                                    rsx! {
                                                        div { key: "{f.filename}", class: "list-row",
                                                            div { class: "row-main",
                                                                if let Some(uri) = thumb_uri {
                                                                    img {
                                                                        class: "file-thumb",
                                                                        src: "{uri}",
                                                                        onclick: {
                                                                            let single = vec![uri.clone()];
                                                                            move |_| lightbox_state.set(Some((single.clone(), 0)))
                                                                        }
                                                                    }
                                                                }
                                                                div { class: "switch-info",
                                                                    span { class: "mono switch-title", style: "overflow: hidden; text-overflow: ellipsis;",
                                                                        bdi { dir: "ltr", "{f.filename}" }
                                                                    }
                                                                    span { class: "meta-muted tabular", "{kind_lbl} — {format_bytes(fbytes)} — {posts_lbl}" }
                                                                }
                                                            }
                                                            button {
                                                                class: "btn btn-danger",
                                                                style: "flex-shrink: 0;",
                                                                onclick: move |_| {
                                                                    confirm_action.set(Some(ConfirmAction::DeleteFile {
                                                                        channel: ch_fdel.clone(),
                                                                        filename: fname_del.clone(),
                                                                        bytes: fbytes,
                                                                    }));
                                                                },
                                                                "حذف"
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    } else {
                        div { class: "card",
                            span { class: "meta-muted", "کانالی برای مدیریت انتخاب نشده است" }
                            button {
                                class: "btn",
                                onclick: move |_| active_tab.set(ActiveTab::Archives),
                                "بازگشت به آرشیو"
                            }
                        }
                    }
                }
                        }
                    }
                }
            }
        }

        // Bottom Tab Navigation (hidden inside active Channel Chat where Telegram bottom bar lives)
        if !in_channel_chat {
            nav { class: "bottom-nav", dir: "rtl",
                div { class: "bottom-nav-inner",
                    button {
                        class: if active_tab() == ActiveTab::Download { "nav-item active" } else { "nav-item" },
                        onclick: move |_| active_tab.set(ActiveTab::Download),
                        svg {
                            width: "18",
                            height: "18",
                            view_box: "0 0 24 24",
                            fill: "none",
                            stroke: "currentColor",
                            stroke_width: "1.5",
                            stroke_linecap: "round",
                            stroke_linejoin: "round",
                            path { d: "M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" }
                            polyline { points: "7 10 12 15 17 10" }
                            line { x1: "12", y1: "15", x2: "12", y2: "3" }
                        }
                        span { "دریافت" }
                    }
                    button {
                        class: if matches!(active_tab(), ActiveTab::Archives | ActiveTab::Manage) { "nav-item active" } else { "nav-item" },
                        onclick: move |_| {
                            saved_archives.set(list_archives(&root_dir(), archive_sort()));
                            active_tab.set(ActiveTab::Archives);
                        },
                        svg {
                            width: "18",
                            height: "18",
                            view_box: "0 0 24 24",
                            fill: "none",
                            stroke: "currentColor",
                            stroke_width: "1.5",
                            stroke_linecap: "round",
                            stroke_linejoin: "round",
                            path { d: "M2 3h6a4 4 0 0 1 4 4v14a3 3 0 0 0-3-3H2z" }
                            path { d: "M22 3h-6a4 4 0 0 0-4 4v14a3 3 0 0 1 3-3h7z" }
                        }
                        span { "آرشیو ({archives_count})" }
                    }
                    button {
                        class: if active_tab() == ActiveTab::Settings { "nav-item active" } else { "nav-item" },
                        onclick: move |_| {
                            workspace_bytes.set(app_workspace_bytes());
                            active_tab.set(ActiveTab::Settings);
                        },
                        svg {
                            width: "18",
                            height: "18",
                            view_box: "0 0 24 24",
                            fill: "none",
                            stroke: "currentColor",
                            stroke_width: "1.5",
                            stroke_linecap: "round",
                            stroke_linejoin: "round",
                            path { d: "M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z" }
                            circle { cx: "12", cy: "12", r: "3" }
                        }
                        span { "تنظیمات" }
                    }
                }
            }
        }

        // Left Slide-Out Hamburger Drawer
        if show_drawer() {
            div {
                class: "drawer-backdrop",
                dir: "rtl",
                onclick: move |_| show_drawer.set(false),
                div {
                    class: "drawer-panel",
                    onclick: move |ev| ev.stop_propagation(),
                    div { class: "drawer-header",
                        div {
                            div { class: "section-title", bdi { dir: "ltr", "TG Downloader" } }
                            div { class: "meta-muted tabular",
                                bdi { dir: "ltr", "{APP_VERSION} · {preferred_arch_label()}" }
                            }
                        }
                        button {
                            class: "chrome-icon-btn",
                            title: "تغییر پوسته",
                            onclick: move |_| dark_mode.set(!dark_mode()),
                            if dark_mode() {
                                svg {
                                    width: "18",
                                    height: "18",
                                    view_box: "0 0 24 24",
                                    fill: "none",
                                    stroke: "currentColor",
                                    stroke_width: "1.5",
                                    stroke_linecap: "round",
                                    stroke_linejoin: "round",
                                    circle { cx: "12", cy: "12", r: "4" }
                                    path { d: "M12 2v2" }
                                    path { d: "M12 20v2" }
                                    path { d: "m4.93 4.93 1.41 1.41" }
                                    path { d: "m17.66 17.66 1.41 1.41" }
                                    path { d: "M2 12h2" }
                                    path { d: "M20 12h2" }
                                }
                            } else {
                                svg {
                                    width: "18",
                                    height: "18",
                                    view_box: "0 0 24 24",
                                    fill: "none",
                                    stroke: "currentColor",
                                    stroke_width: "1.5",
                                    stroke_linecap: "round",
                                    stroke_linejoin: "round",
                                    path { d: "M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z" }
                                }
                            }
                        }
                    }

                    div { class: "drawer-nav",
                        button {
                            class: if active_tab() == ActiveTab::Download { "drawer-item active" } else { "drawer-item" },
                            onclick: move |_| {
                                active_tab.set(ActiveTab::Download);
                                show_drawer.set(false);
                            },
                            span { "دریافت کانال جدید" }
                            svg {
                                width: "18",
                                height: "18",
                                view_box: "0 0 24 24",
                                fill: "none",
                                stroke: "currentColor",
                                stroke_width: "1.5",
                                stroke_linecap: "round",
                                stroke_linejoin: "round",
                                path { d: "M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" }
                                polyline { points: "7 10 12 15 17 10" }
                                line { x1: "12", y1: "15", x2: "12", y2: "3" }
                            }
                        }

                        if let Some(ref cur_arch) = current_archive() {
                            button {
                                class: if active_tab() == ActiveTab::Reader { "drawer-item active" } else { "drawer-item" },
                                onclick: move |_| {
                                    active_tab.set(ActiveTab::Reader);
                                    show_drawer.set(false);
                                },
                                span { bdi { "{cur_arch.title}" } }
                                svg {
                                    width: "18",
                                    height: "18",
                                    view_box: "0 0 24 24",
                                    fill: "none",
                                    stroke: "currentColor",
                                    stroke_width: "1.5",
                                    stroke_linecap: "round",
                                    stroke_linejoin: "round",
                                    path { d: "M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z" }
                                }
                            }
                        }

                        button {
                            class: if matches!(active_tab(), ActiveTab::Archives | ActiveTab::Manage) { "drawer-item active" } else { "drawer-item" },
                            onclick: move |_| {
                                saved_archives.set(list_archives(&root_dir(), archive_sort()));
                                active_tab.set(ActiveTab::Archives);
                                show_drawer.set(false);
                            },
                            span { "آرشیوها ({archives_count})" }
                            svg {
                                width: "18",
                                height: "18",
                                view_box: "0 0 24 24",
                                fill: "none",
                                stroke: "currentColor",
                                stroke_width: "1.5",
                                stroke_linecap: "round",
                                stroke_linejoin: "round",
                                path { d: "M2 3h6a4 4 0 0 1 4 4v14a3 3 0 0 0-3-3H2z" }
                                path { d: "M22 3h-6a4 4 0 0 0-4 4v14a3 3 0 0 1 3-3h7z" }
                            }
                        }

                        button {
                            class: if active_tab() == ActiveTab::Settings { "drawer-item active" } else { "drawer-item" },
                            onclick: move |_| {
                                workspace_bytes.set(app_workspace_bytes());
                                active_tab.set(ActiveTab::Settings);
                                show_drawer.set(false);
                            },
                            span { "تنظیمات" }
                            svg {
                                width: "18",
                                height: "18",
                                view_box: "0 0 24 24",
                                fill: "none",
                                stroke: "currentColor",
                                stroke_width: "1.5",
                                stroke_linecap: "round",
                                stroke_linejoin: "round",
                                circle { cx: "12", cy: "12", r: "3" }
                                path { d: "M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 0 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 0 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 0 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 0 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z" }
                            }
                        }

                        button {
                            class: "drawer-item",
                            disabled: is_checking_update(),
                            onclick: manual_check_update,
                            span {
                                if let Some(rel) = update_available() {
                                    "آپدیت جدید ({rel.version})"
                                } else if is_checking_update() {
                                    "در حال بررسی آپدیت"
                                } else {
                                    "بررسی بروزرسانی"
                                }
                            }
                            svg {
                                width: "18",
                                height: "18",
                                view_box: "0 0 24 24",
                                fill: "none",
                                stroke: "currentColor",
                                stroke_width: "1.5",
                                stroke_linecap: "round",
                                stroke_linejoin: "round",
                                polyline { points: "23 4 23 10 17 10" }
                                polyline { points: "1 20 1 14 7 14" }
                                path { d: "M3.51 9a9 9 0 0 1 14.85-3.36L23 10M1 14l4.64 4.36A9 9 0 0 0 20.49 15" }
                            }
                        }
                    }

                    div { class: "drawer-footer",
                        span { class: "meta-muted tabular",
                            "حجم کل پوشه اپ: "
                            bdi { dir: "ltr", "{format_bytes(workspace_bytes())}" }
                        }
                    }
                }
            }
        }

        // Telegram Channel Info & Bio Modal
        if show_channel_info() {
            if let Some(arch) = current_archive() {
                {
                    let ch_mng = arch.channel.clone();
                    let ch_upd = arch.channel.clone();
                    rsx! {
                        div {
                            class: "modal-backdrop",
                            dir: "rtl",
                            onclick: move |_| show_channel_info.set(false),
                            div {
                                class: "modal-card",
                                onclick: move |ev| ev.stop_propagation(),
                                div { class: "section-head",
                                    div { class: "row-main",
                                        ChannelAvatar {
                                            title: arch.title.clone(),
                                            channel: arch.channel.clone(),
                                            avatar_file: arch.avatar_file.clone(),
                                            srv_opt: media_srv(),
                                            large: true,
                                        }
                                        div { class: "switch-info",
                                            span { class: "section-title", bdi { "{arch.title}" } }
                                            span { class: "meta-muted", bdi { dir: "ltr", "@{arch.channel}" } }
                                            if !arch.subscribers.is_empty() {
                                                span { class: "meta-muted tabular", "{arch.subscribers} عضو" }
                                            }
                                        }
                                    }
                                    button {
                                        class: "btn-ghost",
                                        onclick: move |_| show_channel_info.set(false),
                                        "بستن"
                                    }
                                }

                                if !arch.description.is_empty() {
                                    div { class: "field-group",
                                        span { class: "field-label", "توضیحات و بیو" }
                                        div { class: "changelog-box", dir: "{text_dir().css_dir()}",
                                            "{arch.description}"
                                        }
                                    }
                                }

                                div { class: "list-group",
                                    div { class: "list-row",
                                        span { class: "meta-muted", "تعداد پیام‌های ذخیره‌شده" }
                                        span { class: "tabular", "{arch.post_count}" }
                                    }
                                    div { class: "list-row",
                                        span { class: "meta-muted", "آخرین بروزرسانی" }
                                        span { class: "tabular", bdi { dir: "ltr", "{format_unix_utc(arch.exported_at_unix)}" } }
                                    }
                                }

                                div { class: "actions-row",
                                    button {
                                        class: "btn btn-accent-outline",
                                        onclick: move |_| {
                                            show_channel_info.set(false);
                                            config.write().channel_input = ch_upd.clone();
                                            config.write().sync_existing = true;
                                            active_tab.set(ActiveTab::Download);
                                        },
                                        "دریافت پیام‌های جدید"
                                    }
                                    button {
                                        class: "btn",
                                        onclick: move |_| {
                                            show_channel_info.set(false);
                                            let root = root_dir();
                                            open_channel_manager(
                                                &root,
                                                &ch_mng,
                                                manage_detail,
                                                manage_filter,
                                                manage_orphans_only,
                                                active_tab,
                                            );
                                        },
                                        "مدیریت حافظه"
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // In-App Update Modal
        if show_update_modal() {
            if let Some(rel) = update_available() {
                {
                    let (dl_bytes, tot_bytes) = update_progress();
                    let pct: u64 = if tot_bytes > 0 {
                        ((dl_bytes.saturating_mul(100)) / tot_bytes).min(100)
                    } else {
                        0
                    };
                    let apk_ready = downloaded_apk_path();
                    rsx! {
                        div {
                            class: "modal-backdrop",
                            dir: "rtl",
                            onclick: move |_| {
                                if !update_downloading() {
                                    show_update_modal.set(false);
                                }
                            },
                            div {
                                class: "modal-card",
                                onclick: move |ev| ev.stop_propagation(),
                                div { class: "section-head",
                                    span { class: "section-title", "نسخه جدید برنامه" }
                                    span { class: "meta-muted tabular",
                                        bdi { dir: "ltr", "{APP_VERSION} → {rel.version}" }
                                    }
                                }
                                div { class: "actions-row meta-muted tabular", style: "gap: 12px;",
                                    span { bdi { dir: "ltr", "{preferred_arch_label()}" } }
                                    if rel.size_bytes > 0 {
                                        span { bdi { dir: "ltr", "{format_bytes(rel.size_bytes)}" } }
                                    }
                                    if !rel.published_at.is_empty() {
                                        span { bdi { dir: "ltr", "{rel.published_at}" } }
                                    }
                                }
                                div { class: "changelog-box", dir: "auto",
                                    if rel.notes.is_empty() {
                                        "نسخه جدید با بهبودهای هسته، امنیت و پایداری آماده نصب است"
                                    } else {
                                        "{rel.notes}"
                                    }
                                }

                                if !update_error().is_empty() {
                                    div { class: "notice notice-err",
                                        span { "{update_error}" }
                                    }
                                }

                                if update_downloading() {
                                    div { class: "field-group",
                                        div { class: "section-head",
                                            span { class: "meta-secondary", "در حال دریافت و تایید فایل" }
                                            span { class: "meta-muted tabular", "{pct}%" }
                                        }
                                        div { class: "progress-track",
                                            div { class: "progress-fill", style: "width: {pct}%;" }
                                        }
                                        span { class: "meta-muted tabular",
                                            bdi { dir: "ltr", "{format_bytes(dl_bytes)} / {format_bytes(tot_bytes)}" }
                                        }
                                    }
                                }

                                div { class: "actions-row", style: "justify-content: flex-end;",
                                    if !update_downloading() {
                                        button {
                                            class: "btn-ghost",
                                            onclick: move |_| show_update_modal.set(false),
                                            "بستن"
                                        }
                                    }
                                    a {
                                        class: "btn",
                                        href: "{rel.html_url}",
                                        target: "_blank",
                                        rel: "noopener noreferrer",
                                        "گیت‌هاب"
                                    }
                                    if let Some(apk_p) = apk_ready {
                                        button {
                                            class: "btn-primary btn-primary-compact",
                                            onclick: move |_| {
                                                update_error.set(String::new());
                                                match trigger_apk_install(&apk_p) {
                                                    Ok(msg) => feedback_msg.set(msg),
                                                    Err(err_msg) => update_error.set(err_msg),
                                                }
                                            },
                                            "نصب نسخه جدید"
                                        }
                                    } else {
                                        button {
                                            class: "btn-primary btn-primary-compact",
                                            disabled: update_downloading(),
                                            onclick: start_update_download,
                                            if update_downloading() {
                                                span { class: "spinner" }
                                                span { class: "tabular", "{pct}%" }
                                            } else {
                                                span { "دانلود و نصب" }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // Confirmation Modal for Deletions
        if let Some(action) = confirm_action() {
            div {
                class: "modal-backdrop",
                dir: "rtl",
                onclick: move |_| confirm_action.set(None),
                div {
                    class: "modal-card",
                    onclick: move |ev| ev.stop_propagation(),
                    div { class: "section-title", "{action.title()}" }
                    div { class: "meta-secondary", "{action.description()}" }
                    div { class: "actions-row", style: "justify-content: flex-end;",
                        button {
                            class: "btn",
                            onclick: move |_| confirm_action.set(None),
                            "انصراف"
                        }
                        button {
                            class: "btn btn-danger",
                            onclick: execute_confirmed_action,
                            "تایید و حذف"
                        }
                    }
                }
            }
        }

        // Multi-Image Lightbox Modal
        if let Some((imgs, idx)) = lightbox_state() {
            if let Some(src) = imgs.get(idx) {
                div {
                    class: "lightbox",
                    dir: "rtl",
                    onclick: move |_| lightbox_state.set(None),
                    img {
                        src: "{src}",
                        onclick: move |ev| ev.stop_propagation(),
                    }
                    div {
                        class: "lightbox-bar",
                        onclick: move |ev| ev.stop_propagation(),
                        if imgs.len() > 1 {
                            button {
                                class: "btn",
                                onclick: {
                                    let list = imgs.clone();
                                    move |_| {
                                        let next_i = if idx == 0 { list.len() - 1 } else { idx - 1 };
                                        lightbox_state.set(Some((list.clone(), next_i)));
                                    }
                                },
                                "قبلی"
                            }
                            span { class: "tabular", "{idx + 1} / {imgs.len()}" }
                            button {
                                class: "btn",
                                onclick: {
                                    let list = imgs.clone();
                                    move |_| {
                                        let next_i = (idx + 1) % list.len();
                                        lightbox_state.set(Some((list.clone(), next_i)));
                                    }
                                },
                                "بعدی"
                            }
                        }
                        button {
                            class: "btn",
                            onclick: move |_| lightbox_state.set(None),
                            "بستن"
                        }
                    }
                }
            }
        }
    }
}
