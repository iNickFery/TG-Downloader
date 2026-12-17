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
            Self::DeletePost { .. } => "حذف پست",
            Self::DeleteFile { .. } => "حذف فایل رسانه",
            Self::PurgeMedia { kind: Some(MediaKind::Video), .. } => "حذف ویدئوهای کانال",
            Self::PurgeMedia { kind: Some(MediaKind::Audio), .. } => "حذف فایل‌های صوتی کانال",
            Self::PurgeMedia { kind: Some(MediaKind::Image), .. } => "حذف تصاویر کانال",
            Self::PurgeMedia { kind: None, .. } => "حذف کل رسانه‌های کانال",
            Self::TrimPosts { .. } => "نگه‌داری پست‌های اخیر",
            Self::DeleteChannel { .. } => "حذف آرشیو کانال",
            Self::DeleteAllArchives { .. } => "حذف همه آرشیوها",
            Self::WipeAppWorkspace { .. } => "پاک‌سازی کامل پوشه برنامه",
        }
    }

    fn description(&self) -> String {
        match self {
            Self::DeletePost { channel, post_id } => format!(
                "پست شماره {post_id} از کانال @{channel} و فایل‌های اختصاصی آن از حافظه حذف می‌شود"
            ),
            Self::DeleteFile { filename, bytes, .. } => format!(
                "فایل {filename} به حجم {} حذف می‌شود و متن پست‌ها باقی می‌ماند",
                format_bytes(*bytes)
            ),
            Self::PurgeMedia { channel, kind: Some(k) } => format!(
                "تمامی فایل‌های {} کانال @{channel} حذف می‌شود و متن پست‌ها حفظ خواهد شد",
                k.label_fa()
            ),
            Self::PurgeMedia { channel, kind: None } => format!(
                "تمامی تصاویر، ویدئوها و فایل‌های صوتی کانال @{channel} حذف می‌شود و فقط متن پست‌ها می‌ماند"
            ),
            Self::TrimPosts { channel, keep } => format!(
                "فقط {keep} پست آخر کانال @{channel} حفظ می‌شود و پست‌های قدیمی‌تر همراه با فایل‌هایشان حذف می‌شوند"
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

fn open_archive_in_reader(
    arch: ChannelArchive,
    mut search_query: Signal<String>,
    mut media_filter: Signal<ReaderMediaFilter>,
    mut current_archive: Signal<Option<ChannelArchive>>,
    mut active_tab: Signal<ActiveTab>,
) {
    search_query.set(String::new());
    media_filter.set(ReaderMediaFilter::All);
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

fn main() {
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    let root_dir = use_signal(archives_root);
    let mut media_srv = use_signal(|| None::<MediaServerInfo>);

    let mut active_tab = use_signal(|| ActiveTab::Download);
    let mut dark_mode = use_signal(|| true);
    let mut text_dir = use_signal(|| TextDirection::Auto);

    let mut config = use_signal(DownloadConfig::default);
    let mut show_advanced = use_signal(|| false);
    let mut is_loading = use_signal(|| false);
    let mut status_msg = use_signal(String::new);
    let mut error_msg = use_signal(String::new);

    let mut current_archive = use_signal(|| None::<ChannelArchive>);
    let mut search_query = use_signal(String::new);
    let mut media_filter = use_signal(|| ReaderMediaFilter::All);
    let mut newest_first = use_signal(|| true);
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
                            "پست #{post_id} حذف و {} آزاد شد",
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
                            "{removed} پست قدیمی حذف و {} آزاد شد",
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
                    saved_archives.set(list_archives(&root, archive_sort()));
                }
                Err(e) => error_msg.set(e),
            },
            ConfirmAction::DeleteAllArchives { .. } => match delete_all_archives(&root) {
                Ok(n) => {
                    feedback_msg.set(format!("{n} کانال از حافظه حذف شد"));
                    current_archive.set(None);
                    manage_detail.set(None);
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
                    saved_archives.set(Vec::new());
                    downloaded_apk_path.set(None);
                    workspace_bytes.set(0);
                    if active_tab() == ActiveTab::Manage {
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

    rsx! {
        style { "{app_css}" }

        div { class: "app-shell", lang: "fa", dir: "rtl",
            header { class: "topbar",
                div { class: "brand-wrap",
                    div { class: "brand-mark",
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
                    div {
                        div { class: "brand-title-row",
                            span { class: "brand-title", bdi { dir: "ltr", "TG Downloader" } }
                            span { class: "version-text", bdi { dir: "ltr", "{APP_VERSION}" } }
                        }
                        div { class: "brand-sub", "آرشیو آفلاین کانال‌های تلگرام" }
                    }
                }
                div { class: "top-actions",
                    button {
                        class: "chrome-btn",
                        disabled: is_checking_update(),
                        onclick: manual_check_update,
                        if update_available().is_some() {
                            span { class: "status-dot" }
                            span { "بروزرسانی" }
                        } else if is_checking_update() {
                            span { class: "spinner" }
                        } else {
                            span { "آپدیت" }
                        }
                    }
                    button {
                        class: "chrome-btn",
                        title: "جهت متن",
                        onclick: move |_| text_dir.set(text_dir().next()),
                        "{text_dir().label()}"
                    }
                    button {
                        class: "chrome-btn chrome-icon-btn",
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
                                path { d: "m6.34 17.66-1.41 1.41" }
                                path { d: "m19.07 4.93-1.41 1.41" }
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
            }

            main { class: "content",
                if let Some(rel) = update_available() {
                    if !update_banner_dismissed() {
                        div { class: "notice notice-accent",
                            div { class: "notice-body",
                                span { class: "switch-title",
                                    "نسخه "
                                    bdi { dir: "ltr", "{rel.version}" }
                                    " آماده دریافت است"
                                }
                                if rel.size_bytes > 0 {
                                    span { class: "meta-muted tabular",
                                        bdi { dir: "ltr", "{rel.asset_name}" }
                                        " — {format_bytes(rel.size_bytes)}"
                                    }
                                }
                            }
                            div { class: "actions-row",
                                button {
                                    class: "btn-primary btn-primary-compact",
                                    onclick: move |_| show_update_modal.set(true),
                                    "مشاهده"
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
                            div { class: "actions-row",
                                div { class: "segment-group",
                                    for preset in [1usize, 3, 5, 10] {
                                        button {
                                            key: "{preset}",
                                            class: if config().pages == preset { "segment-btn active" } else { "segment-btn" },
                                            onclick: move |_| config.write().pages = preset,
                                            "{preset} صفحه"
                                        }
                                    }
                                }
                                input {
                                    class: "input input-num input-ltr",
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
                            }
                        }

                        div { class: "list-group",
                            SwitchRow {
                                title: "دریافت ویدئو و پیام صوتی",
                                desc: "تصاویر به‌صورت پیش‌فرض دریافت می‌شوند",
                                checked: config().include_media,
                                on_toggle: move |_| {
                                    let curr = config().include_media;
                                    config.write().include_media = !curr;
                                },
                            }
                            SwitchRow {
                                title: "همگام‌سازی افزایشی",
                                desc: "پست‌های تازه را اضافه کن و فایل‌های تکراری را نگیر",
                                checked: config().sync_existing,
                                on_toggle: move |_| {
                                    let curr = config().sync_existing;
                                    config.write().sync_existing = !curr;
                                },
                            }
                        }

                        if config().include_media {
                            div { class: "field-group",
                                label { class: "field-label", "سقف حجم هر ویدئو یا صوت" }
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
                        }

                        button {
                            class: "btn",
                            style: "justify-content: space-between; width: 100%;",
                            onclick: move |_| {
                                workspace_bytes.set(app_workspace_bytes());
                                show_advanced.set(!show_advanced());
                            },
                            span { "تنظیمات شبکه، امنیت و حافظه" }
                            span { class: "meta-muted",
                                if show_advanced() { "بستن" } else { "نمایش" }
                            }
                        }

                        if show_advanced() {
                            div { class: "panel-stack",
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
                                        desc: "مناسب زمان استفاده از پراکسی یا دسترسی آزاد",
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
                                        title: "چرخش خودکار آی‌پی و مسیر جایگزین",
                                        desc: "تعویض خودکار سشن و مسیر هنگام خطا یا محدودیت",
                                        checked: config().auto_rotate_ip,
                                        on_toggle: move |_| {
                                            let curr = config().auto_rotate_ip;
                                            config.write().auto_rotate_ip = !curr;
                                        },
                                    }
                                    SwitchRow {
                                        title: "کنترل نرخ و رفتار مرورگر",
                                        desc: "تاخیر تصادفی و HTTP/2 برای کاهش خطای ۴۲۹",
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

                                {
                                    let ws_path = app_workspace_root().to_string_lossy().into_owned();
                                    let ws_bytes = workspace_bytes();
                                    let ws_exists = ws_bytes > 0 || app_workspace_root().exists();
                                    rsx! {
                                        div { class: "list-group",
                                            div { class: "list-row",
                                                div { class: "switch-info",
                                                    span { class: "switch-title", "پوشه یکپارچه داده‌ها" }
                                                    span { class: "mono meta-muted", style: "word-break: break-all;",
                                                        bdi { dir: "ltr", "{ws_path}" }
                                                    }
                                                    span { class: "switch-desc",
                                                        "پس از پاک‌سازی، در اولین دانلود بعدی دوباره ساخته می‌شود"
                                                    }
                                                }
                                                span { class: "meta-muted tabular", style: "flex-shrink: 0;",
                                                    if ws_exists { "{format_bytes(ws_bytes)}" } else { "خالی" }
                                                }
                                            }
                                            div { class: "list-row",
                                                span { class: "meta-muted", "حذف کل فایل‌های دانلودشده و آپدیت" }
                                                button {
                                                    class: "btn btn-danger",
                                                    disabled: !ws_exists || is_loading(),
                                                    onclick: move |_| {
                                                        let cur = app_workspace_bytes();
                                                        confirm_action.set(Some(ConfirmAction::WipeAppWorkspace { bytes: cur }));
                                                    },
                                                    "پاک‌سازی کامل"
                                                }
                                            }
                                        }
                                    }
                                }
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
                    }

                    if !archives_list.is_empty() {
                        div { class: "field-group",
                            div { class: "section-head",
                                span { class: "field-label", "دسترسی سریع" }
                                span { class: "meta-muted tabular", "{archives_list.len()} مورد" }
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
                                                            current_archive,
                                                            active_tab,
                                                        );
                                                    }
                                                },
                                                div { class: "switch-info",
                                                    span { class: "switch-title", bdi { dir: "ltr", "@{arch.channel}" } }
                                                    if !title.is_empty() && title != format!("@{}", arch.channel) {
                                                        span { class: "switch-desc", bdi { "{title}" } }
                                                    }
                                                }
                                                div { class: "actions-row",
                                                    span { class: "meta-muted tabular", "{posts} پست" }
                                                    span { class: "meta-muted tabular", "{format_bytes(bytes)}" }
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

                            if newest_first() {
                                filtered.reverse();
                            }

                            let filtered_count = filtered.len();
                            let ch_for_manage = arch.channel.clone();

                            rsx! {
                                div { class: "card",
                                    div { class: "section-head",
                                        div { class: "channel-masthead",
                                            div { class: "section-title",
                                                bdi { dir: "ltr", "@{arch.channel}" }
                                                if !arch.subscribers.is_empty() {
                                                    span { class: "meta-muted tabular", " — {arch.subscribers} عضو" }
                                                }
                                            }
                                            if !arch.title.is_empty() {
                                                div { class: "meta-secondary", bdi { "{arch.title}" } }
                                            }
                                        }
                                        button {
                                            class: "btn",
                                            onclick: move |_| {
                                                let root = root_dir();
                                                open_channel_manager(
                                                    &root,
                                                    &ch_for_manage,
                                                    manage_detail,
                                                    manage_filter,
                                                    manage_orphans_only,
                                                    active_tab,
                                                );
                                            },
                                            "مدیریت حافظه"
                                        }
                                    }

                                    if !arch.description.is_empty() {
                                        div { class: "meta-muted", dir: "{dir_attr}", "{arch.description}" }
                                    }

                                    input {
                                        class: "input",
                                        r#type: "search",
                                        placeholder: "جستجو",
                                        value: "{search_query}",
                                        oninput: move |ev| search_query.set(ev.value()),
                                    }

                                    div { class: "actions-row", style: "justify-content: space-between;",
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
                                        div { class: "actions-row",
                                            span { class: "meta-muted tabular", "{filtered_count} / {arch.post_count}" }
                                            button {
                                                class: "btn",
                                                onclick: move |_| newest_first.set(!newest_first()),
                                                if newest_first() { "جدیدترین" } else { "قدیمی‌ترین" }
                                            }
                                        }
                                    }
                                }

                                if filtered.is_empty() {
                                    div { class: "card",
                                        span { class: "meta-muted", "پستی با این فیلتر یافت نشد" }
                                    }
                                } else {
                                    for post in filtered {
                                        {
                                            let post_images: Vec<String> = match srv_opt.as_ref() {
                                                Some(srv) => post
                                                    .media
                                                    .iter()
                                                    .filter(|m| m.kind == MediaKind::Image)
                                                    .filter_map(|m| {
                                                        m.local_file.as_ref().map(|f| {
                                                            format!("http://127.0.0.1:{}/{}/{}/{f}", srv.port, srv.token, arch.channel)
                                                        })
                                                    })
                                                    .collect(),
                                                None => Vec::new(),
                                            };
                                            let img_grid_class = if post_images.len() <= 1 { "media-grid single" } else { "media-grid" };
                                            let ch_name = arch.channel.clone();
                                            let pid = post.id;

                                            rsx! {
                                                div { key: "{post.id}", class: "post-card",
                                                    div { class: "post-header",
                                                        span { class: "post-author",
                                                            if post.author.is_empty() {
                                                                bdi { dir: "ltr", "@{arch.channel}" }
                                                            } else {
                                                                bdi { "{post.author}" }
                                                            }
                                                        }
                                                        div { class: "post-meta",
                                                            if !post.views.is_empty() {
                                                                span { "{post.views} بازدید" }
                                                            }
                                                            span { class: "mono", bdi { dir: "ltr", "#{post.id}" } }
                                                        }
                                                    }

                                                    if !post.forwarded_from.is_empty() {
                                                        div { class: "fwd-line",
                                                            "فوروارد از "
                                                            bdi { "{post.forwarded_from}" }
                                                        }
                                                    }

                                                    if !post.reply_preview.is_empty() {
                                                        div { class: "reply-rail", dir: "{dir_attr}", "{post.reply_preview}" }
                                                    }

                                                    if !post.html_text.is_empty() {
                                                        div {
                                                            class: "post-body",
                                                            dir: "{dir_attr}",
                                                            dangerous_inner_html: "{post.html_text}"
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

                                                    for m in post.media {
                                                        if let Some(fname) = m.local_file {
                                                            if m.kind == MediaKind::Video {
                                                                if let Some(ref srv) = srv_opt {
                                                                    video {
                                                                        class: "post-video",
                                                                        controls: true,
                                                                        preload: "metadata",
                                                                        src: "http://127.0.0.1:{srv.port}/{srv.token}/{arch.channel}/{fname}"
                                                                    }
                                                                }
                                                            } else if m.kind == MediaKind::Audio {
                                                                if let Some(ref srv) = srv_opt {
                                                                    audio {
                                                                        class: "post-audio",
                                                                        controls: true,
                                                                        preload: "metadata",
                                                                        src: "http://127.0.0.1:{srv.port}/{srv.token}/{arch.channel}/{fname}"
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    }

                                                    div { class: "post-footer",
                                                        span { class: "tabular",
                                                            if post.datetime.is_empty() {
                                                                "آفلاین"
                                                            } else {
                                                                bdi { dir: "ltr", "{post.datetime}" }
                                                            }
                                                        }
                                                        div { class: "actions-row",
                                                            if post.url.starts_with("https://t.me/") || post.url.starts_with("https://telegram.me/") {
                                                                a {
                                                                    class: "btn-ghost",
                                                                    href: "{post.url}",
                                                                    target: "_blank",
                                                                    rel: "noopener noreferrer",
                                                                    "مشاهده اصل"
                                                                }
                                                            }
                                                            button {
                                                                class: "btn-ghost",
                                                                style: "color: var(--negative);",
                                                                onclick: move |_| {
                                                                    confirm_action.set(Some(ConfirmAction::DeletePost {
                                                                        channel: ch_name.clone(),
                                                                        post_id: pid,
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
                            span { class: "section-title", "کانالی انتخاب نشده است" }
                            span { class: "meta-muted", "از بخش دریافت یا آرشیو یک کانال را باز کنید" }
                        }
                    }
                } else if active_tab() == ActiveTab::Archives {
                    div { class: "card",
                        div { class: "section-head",
                            span { class: "section-title", "حافظه و آرشیوها" }
                            span { class: "meta-muted tabular", "{format_bytes(total_disk_bytes)}" }
                        }

                        div { class: "stat-strip",
                            div { class: "stat-cell",
                                span { class: "stat-val", "{format_bytes(total_disk_bytes)}" }
                                span { class: "stat-lbl", "فضای اشغال‌شده" }
                            }
                            div { class: "stat-cell",
                                span { class: "stat-val", "{archives_list.len()}" }
                                span { class: "stat-lbl", "کانال" }
                            }
                            div { class: "stat-cell",
                                span { class: "stat-val", "{total_posts_all}" }
                                span { class: "stat-lbl", "پست" }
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
                                            "پاک‌سازی اضافه‌ها ({format_bytes(total_orphan_bytes)})"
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
                                                    div {
                                                        div { class: "section-title", bdi { dir: "ltr", "@{item.channel}" } }
                                                        if !item.title.is_empty() && item.title != format!("@{}", item.channel) {
                                                            div { class: "meta-muted", bdi { "{item.title}" } }
                                                        }
                                                    }
                                                    span { class: "meta-secondary tabular", "{format_bytes(item.total_bytes)}" }
                                                }

                                                div { class: "actions-row meta-muted tabular", style: "gap: 12px;",
                                                    span { "{item.post_count} پست" }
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
                                                                    current_archive,
                                                                    active_tab,
                                                                );
                                                            }
                                                        },
                                                        "خواندن"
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
                                                            current_archive,
                                                            active_tab,
                                                        );
                                                    }
                                                },
                                                "خواندن"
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
                                            span { class: "stat-val", "{format_bytes(sum.total_bytes)}" }
                                            span { class: "stat-lbl", "دیتای متنی: {format_bytes(detail.json_bytes)}" }
                                        }
                                        div { class: "stat-cell",
                                            span { class: "stat-val", "{sum.post_count}" }
                                            span { class: "stat-lbl", "پست ({detail.files.len()} فایل)" }
                                        }
                                        div { class: "stat-cell",
                                            span { class: "stat-val", "{sum.image_count}/{sum.video_count}" }
                                            span { class: "stat-lbl", "تصویر و ویدئو" }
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
                                                    "حفظ ۵۰ پست آخر"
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
                                                    "حفظ ۲۰ پست آخر"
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
                                                        "بدون پست مرتبط".to_string()
                                                    } else {
                                                        let ids: Vec<String> = f.linked_post_ids.iter().map(|id| format!("#{id}")).collect();
                                                        format!("پست {}", ids.join("، "))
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

        // Bottom Navigation Bar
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
                    class: if active_tab() == ActiveTab::Reader { "nav-item active" } else { "nav-item" },
                    onclick: move |_| active_tab.set(ActiveTab::Reader),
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
                    span { "خواندن" }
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
                        path { d: "M20 7h-9" }
                        path { d: "M14 17H5" }
                        circle { cx: "17", cy: "17", r: "3" }
                        circle { cx: "7", cy: "7", r: "3" }
                    }
                    span { "آرشیو ({archives_count})" }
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
                                        span { "{format_bytes(rel.size_bytes)}" }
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
                                            "{format_bytes(dl_bytes)} / {format_bytes(tot_bytes)}"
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
