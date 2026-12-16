<div align="center">

<img src="assets/icon.png" alt="TG Downloader Icon" width="112" height="112" />

# TG Downloader

**Offline Telegram Public Channel Downloader & Archive Manager for Android**  
Built 100% in **Rust (Edition 2024)** & **Dioxus 0.7**

[![Build & Release Android APK](https://github.com/iNickFery/TG-Downloader/actions/workflows/android-release.yml/badge.svg)](https://github.com/iNickFery/TG-Downloader/actions/workflows/android-release.yml)
[![GitHub Release](https://img.shields.io/github/v/release/iNickFery/TG-Downloader?color=2aabee&label=Latest%20APK)](https://github.com/iNickFery/TG-Downloader/releases/latest)
![Platform](https://img.shields.io/badge/Platform-Android-3ddc84?logo=android&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-2024%20%7C%201.100%2B-orange?logo=rust)

[Download Latest APK](https://github.com/iNickFery/TG-Downloader/releases/latest) • [Features](#features) • [APK Variants](#installation) • [راهنمای فارسی](#persian-guide)

</div>

---

## Overview

**TG Downloader** lets you download, read, search, and manage public Telegram channels completely offline on Android—without needing a Telegram account or external Python runtime.

It uses pure Rust (`reqwest` + `rustls` + `tokio` + `scraper`) with built-in Google Translate edge routing (`www.google.com` + `t-me.translate.goog`) and fallback edge IPs, alongside Direct mode and custom HTTP/SOCKS5 proxy support.

---

## Features

- **Resilient Channel Fetching**
  - Supports `@username`, plain `username`, or `https://t.me/s/...` links
  - Google Translate proxy routing with automatic fallback edge IPs
  - Direct `t.me` mode and custom `http://` / `socks5://` proxy support
  - Retry with exponential backoff on transient errors & relaxed TLS fallback option
- **Multi-Page History & Incremental Sync**
  - Fetch `1` to `100` pages backwards via `?before=` pagination
  - Merge newly fetched posts into existing archives (`posts.json` atomic saves) without re-downloading cached media
- **Offline Reader (Dark Mode & Vazirmatn)**
  - Telegram-inspired **Dark Mode** (`color-scheme: dark`) with **Vazirmatn** variable font embedded offline inside the APK
  - Automatic `unicode-bidi: plaintext` text direction with manual `Auto / RTL / LTR` toggle
  - Real-time offline search, media type filters (`All`, `Images`, `Videos`, `Audio`, `Text Only`), and chronological sorting
  - Multi-image post grids + full-screen **Lightbox** with next/previous navigation
  - Offline **Video & Voice playback** via an embedded loopback HTTP server (`127.0.0.1`) supporting `HTTP 206` byte-range seeking
- **Full Content & Storage Control**
  - Per-channel disk breakdown (`Images`, `Videos`, `Audio`, `Orphan files`, `posts.json`)
  - Delete individual posts (with automatic orphan media cleanup) or individual media files
  - Selective cleanup: purge **videos only**, **audio only**, or **all media (keep text)**
  - Keep only the latest `20` / `50` posts, clean orphan `.tmp`/unreferenced files, or delete entire archives—all protected by confirmation dialogs

---

## Installation

Download the signed APK matching your device from **[GitHub Releases](https://github.com/iNickFery/TG-Downloader/releases/latest)**:

| File | Architecture | Best For |
| :--- | :--- | :--- |
| `tg-downloader-arm64-v8a.apk` | 64-bit ARM (`arm64-v8a`) | Physical modern Android phones (recommended, smallest size) |
| `tg-downloader-x86_64.apk` | 64-bit x86 (`x86_64`) | Android Studio emulators & x86_64 tablets |
| `tg-downloader-universal-64bit.apk` | Dual 64-bit (`arm64-v8a` + `x86_64`) | Works on both ARM64 phones and x86_64 devices |

> **Note:** Dioxus 0.7 (`manganis`) requires 64-bit Android targets (`arm64-v8a` / `x86_64`).

---

## Project Architecture

```text
├── .github/workflows/
│   └── android-release.yml   # Automated Ubuntu 26.04 CI: builds & signs all 3 APKs → Releases
├── assets/
│   └── icon.png              # Launcher & app icon
├── build.rs                  # Embeds Vazirmatn.woff2 offline as base64 @font-face
├── Cargo.toml                # Rust 2024 edition dependencies (Dioxus 0.7, Reqwest, Tokio, Scraper)
├── Dioxus.toml               # App metadata ("TG Downloader", bundle ID, icon)
└── src/
    ├── main.rs               # Dioxus mobile UI (Download, Reader, Archives, Manage, Modals)
    ├── styles.rs             # Dark/Light theme tokens, RTL/LTR rules, responsive mobile CSS
    ├── downloader.rs         # Async channel scraper, pagination, retries & parallel media fetcher
    ├── storage.rs            # Android sandbox storage, stats inspection & granular cleanup APIs
    ├── media_server.rs       # Localhost HTTP server with byte-range support for video/audio
    └── models.rs             # Archive, post, media, filter & configuration structs
```

---

## Automated CI/CD & Release Signing

Every push to `main` (or `v*` tag) runs [.github/workflows/android-release.yml](.github/workflows/android-release.yml) on **`ubuntu-26.04`**:
1. Installs Rust Android targets (`aarch64-linux-android`, `armv7-linux-androideabi`), Java 17, Android SDK/NDK, and `dioxus-cli`.
2. Downloads **Vazirmatn** (`v33.003`) into `assets/Vazirmatn.woff2` for offline embedding via `build.rs`.
3. Builds **`arm64-v8a`**, **`x86_64`**, and **`universal-64bit`** APKs, patches `AndroidManifest.xml` (`INTERNET`, `usesCleartextTraffic`, app label, icon), zipaligns, signs, and publishes all 3 APKs to **GitHub Releases**.

To sign releases with your own keystore, add these repository secrets in GitHub **Settings → Secrets and variables → Actions**:
- `ANDROID_KEYSTORE_BASE64`
- `ANDROID_KEYSTORE_PASSWORD`
- `ANDROID_KEY_ALIAS`
- `ANDROID_KEY_PASSWORD`

*(If omitted, CI automatically signs with a temporary keystore so the APKs remain directly installable.)*

---

<a id="persian-guide"></a>
<div dir="rtl">

## <img src="https://upload.wikimedia.org/wikipedia/commons/f/fd/State_flag_of_Iran_%281964%E2%80%931980%29.svg" alt="Iran" width="26" /> راهنمای فارسی

**TG Downloader** یک اپلیکیشن تمام‌Rust اندروید (ساخته‌شده با **Rust Edition 2024** و **Dioxus 0.7**) برای دانلود، مطالعه، جستجو و مدیریت آفلاین کانال‌های عمومی تلگرام است.

### امکانات کلیدی
- **دریافت بدون نیاز به اکانت تلگرام:** اتصال از طریق پروکسی ترجمه‌ی گوگل (همراه با آی‌پی‌های جایگزین خودکار)، حالت مستقیم (`Direct`) یا پروکسی دلخواه (`HTTP` / `SOCKS5`).
- **آرشیو چندصفحه‌ای و سینک افزایشی:** دریافت تا ۱۰۰ صفحه رو به عقب و ترکیب هوشمند پست‌های جدید بدون دانلود مجدد فایل‌های تکراری.
- **دارک‌مود و فونت وزیرمتن آفلاین:** رابط گرافیکی تمام‌تیره با فونت **Vazirmatn** که به صورت آفلاین داخل APK تعبیه شده و پشتیبانی کامل از راست‌به‌چپ (`Auto / RTL / LTR`).
- **پخش آفلاین ویدئو و ویس:** سرور محلی داخلی برای پخش روان ویدئو و صوت به صورت آفلاین (گزینه‌ی دانلود ویدئو و ویس در تب دانلود قابل فعال‌سازی است).
- **کنترل کامل حافظه و پاک‌سازی:** نمایش تفکیک حجم (عکس، ویدئو، صوت، فایل‌های یتیم)، حذف تکی پست یا فایل، حذف فقط ویدئوها/صداها با حفظ متن، نگه‌داشتن ۲۰ یا ۵۰ پست آخر و پاک‌سازی فایل‌های اضافی.

### نصب
از بخش **[Releases](https://github.com/iNickFery/TG-Downloader/releases/latest)** متناسب با دستگاه خود یکی از فایل‌ها را دانلود و نصب کنید:
- **`tg-downloader-arm64-v8a.apk`** (پیشنهادی برای اکثر گوشی‌های اندرویدی جدید ۶۴ بیتی)
- **`tg-downloader-x86_64.apk`** (برای شبیه‌سازها و تبلت‌های x86_64)
- **`tg-downloader-universal-64bit.apk`** (نسخه‌ی جامع ۶۴ بیتی سازگار با هر دو)

</div>
