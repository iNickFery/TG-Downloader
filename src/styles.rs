const VAZIRMATN_FACE_CSS: &str = include_str!(concat!(env!("OUT_DIR"), "/vazirmatn_font_css.txt"));

pub fn build_app_css(dark_mode: bool) -> String {
    let color_scheme = if dark_mode { "dark" } else { "light" };
    let (
        bg,
        surface,
        surface_alt,
        text,
        muted,
        border,
        accent,
        accent_soft,
        danger,
        danger_soft,
        success,
        success_soft,
        warn,
        warn_soft,
        header_glass,
    ) = if dark_mode {
        (
            "#0b1016",
            "#131c26",
            "#1a2532",
            "#f3f6fa",
            "#8b9eb2",
            "#243344",
            "#4ea4f6",
            "rgba(78, 164, 246, 0.16)",
            "#ef5350",
            "rgba(239, 83, 80, 0.15)",
            "#4caf50",
            "rgba(76, 175, 80, 0.15)",
            "#ffb74d",
            "rgba(255, 183, 77, 0.16)",
            "rgba(19, 28, 38, 0.92)",
        )
    } else {
        (
            "#eef2f6",
            "#ffffff",
            "#f6f8fa",
            "#1c242b",
            "#6b7b8c",
            "#dce3ea",
            "#2481cc",
            "rgba(36, 129, 204, 0.12)",
            "#d32f2f",
            "rgba(211, 47, 47, 0.10)",
            "#2e7d32",
            "rgba(46, 125, 50, 0.10)",
            "#ed6c02",
            "rgba(237, 108, 2, 0.12)",
            "rgba(255, 255, 255, 0.90)",
        )
    };

    format!(
        r#"
        {VAZIRMATN_FACE_CSS}

        :root {{
            color-scheme: {color_scheme};
            --bg: {bg};
            --surface: {surface};
            --surface-alt: {surface_alt};
            --text: {text};
            --muted: {muted};
            --border: {border};
            --accent: {accent};
            --accent-soft: {accent_soft};
            --danger: {danger};
            --danger-soft: {danger_soft};
            --success: {success};
            --success-soft: {success_soft};
            --warn: {warn};
            --warn-soft: {warn_soft};
            --header-glass: {header_glass};
        }}

        * {{ box-sizing: border-box; }}

        html, body {{
            margin: 0;
            padding: 0;
            background: var(--bg);
            color: var(--text);
            font-family: 'Vazirmatn', Tahoma, system-ui, -apple-system, sans-serif;
            -webkit-tap-highlight-color: transparent;
            direction: rtl;
        }}

        button, input, textarea, select, .post-body {{
            font-family: 'Vazirmatn', Tahoma, system-ui, -apple-system, sans-serif;
        }}

        .app-shell {{
            min-height: 100vh;
            max-width: 760px;
            margin: 0 auto;
            display: flex;
            flex-direction: column;
            padding-bottom: 78px;
        }}

        .topbar {{
            position: sticky;
            top: 0;
            z-index: 60;
            background: var(--header-glass);
            backdrop-filter: blur(12px);
            -webkit-backdrop-filter: blur(12px);
            border-bottom: 1px solid var(--border);
            padding: 10px 14px;
            display: flex;
            align-items: center;
            justify-content: space-between;
            gap: 10px;
        }}

        .brand-wrap {{
            display: flex;
            align-items: center;
            gap: 9px;
            min-width: 0;
        }}

        .brand-logo {{
            width: 34px;
            height: 34px;
            border-radius: 10px;
            background: linear-gradient(135deg, #2aabee, #229ed9);
            color: #fff;
            display: flex;
            align-items: center;
            justify-content: center;
            flex-shrink: 0;
            box-shadow: 0 4px 12px rgba(34, 158, 217, 0.28);
        }}

        .brand-title {{
            font-weight: 800;
            font-size: 16px;
            letter-spacing: -0.2px;
        }}

        .brand-sub {{
            font-size: 11px;
            color: var(--muted);
        }}

        .top-actions {{
            display: flex;
            align-items: center;
            gap: 6px;
        }}

        .icon-btn {{
            border: 1px solid var(--border);
            background: var(--surface-alt);
            color: var(--text);
            border-radius: 10px;
            padding: 7px 10px;
            font-family: inherit;
            font-size: 12px;
            cursor: pointer;
            display: inline-flex;
            align-items: center;
            gap: 5px;
        }}

        .icon-btn:active {{ transform: scale(0.97); }}

        .content {{
            flex: 1;
            padding: 14px;
            display: flex;
            flex-direction: column;
            gap: 12px;
        }}

        .card {{
            background: var(--surface);
            border: 1px solid var(--border);
            border-radius: 16px;
            padding: 15px;
            display: flex;
            flex-direction: column;
            gap: 12px;
            box-shadow: 0 2px 10px rgba(0, 0, 0, 0.06);
        }}

        .card-header {{
            display: flex;
            align-items: center;
            justify-content: space-between;
            gap: 8px;
        }}

        .card-title {{
            font-size: 15px;
            font-weight: 700;
        }}

        .field-label {{
            font-size: 12px;
            color: var(--muted);
            margin-bottom: 6px;
            display: block;
        }}

        .input {{
            width: 100%;
            padding: 11px 13px;
            border-radius: 11px;
            border: 1px solid var(--border);
            background: var(--surface-alt);
            color: var(--text);
            font-family: inherit;
            font-size: 14px;
            outline: none;
            transition: border-color 0.15s;
        }}

        .input:focus {{ border-color: var(--accent); }}

        .input-ltr {{
            direction: ltr;
            text-align: left;
        }}

        .chips-row {{
            display: flex;
            flex-wrap: wrap;
            gap: 7px;
            align-items: center;
        }}

        .chip {{
            border: 1px solid var(--border);
            background: var(--surface-alt);
            color: var(--text);
            border-radius: 999px;
            padding: 6px 12px;
            font-family: inherit;
            font-size: 12px;
            cursor: pointer;
            display: inline-flex;
            align-items: center;
            gap: 5px;
            transition: transform 0.16s cubic-bezier(0.22, 1, 0.36, 1), background 0.18s ease, border-color 0.18s ease, color 0.18s ease;
        }}

        .chip:active {{ transform: scale(0.95); }}

        .chip.active {{
            background: var(--accent-soft);
            border-color: var(--accent);
            color: var(--accent);
            font-weight: 700;
        }}

        .switch-row {{
            display: flex;
            align-items: center;
            justify-content: space-between;
            gap: 12px;
            padding: 6px 0;
            cursor: pointer;
        }}

        .switch-info {{
            display: flex;
            flex-direction: column;
            gap: 2px;
        }}

        .switch-title {{ font-size: 13.5px; font-weight: 600; }}
        .switch-desc {{ font-size: 11.5px; color: var(--muted); }}

        .toggle-track {{
            width: 44px;
            height: 25px;
            border-radius: 999px;
            background: var(--border);
            position: relative;
            flex-shrink: 0;
            transition: background 0.18s;
        }}

        .toggle-track.on {{ background: var(--accent); }}

        .toggle-thumb {{
            width: 19px;
            height: 19px;
            border-radius: 50%;
            background: #fff;
            position: absolute;
            top: 3px;
            left: 3px;
            transition: transform 0.24s cubic-bezier(0.34, 1.56, 0.64, 1);
            box-shadow: 0 1px 4px rgba(0,0,0,0.25);
        }}

        .toggle-track.on .toggle-thumb {{
            transform: translateX(19px);
        }}

        .primary-btn {{
            width: 100%;
            padding: 13px 16px;
            border-radius: 12px;
            border: none;
            background: linear-gradient(135deg, #2aabee, #229ed9);
            color: #fff;
            font-family: inherit;
            font-size: 14.5px;
            font-weight: 700;
            cursor: pointer;
            display: inline-flex;
            align-items: center;
            justify-content: center;
            gap: 8px;
            box-shadow: 0 4px 14px rgba(34, 158, 217, 0.25);
            transition: transform 0.16s cubic-bezier(0.22, 1, 0.36, 1), box-shadow 0.2s ease, opacity 0.2s ease;
        }}

        .primary-btn:active:not(:disabled) {{
            transform: scale(0.97);
            box-shadow: 0 2px 8px rgba(34, 158, 217, 0.2);
        }}

        .primary-btn:disabled {{ opacity: 0.7; cursor: not-allowed; }}

        .btn {{
            border: 1px solid var(--border);
            background: var(--surface-alt);
            color: var(--text);
            border-radius: 10px;
            padding: 8px 12px;
            font-family: inherit;
            font-size: 12.5px;
            font-weight: 600;
            cursor: pointer;
            display: inline-flex;
            align-items: center;
            justify-content: center;
            gap: 6px;
            transition: transform 0.15s cubic-bezier(0.22, 1, 0.36, 1), background 0.18s ease, border-color 0.18s ease;
        }}

        .btn:active {{ transform: scale(0.95); }}
        }}

        .btn-accent {{
            background: var(--accent-soft);
            border-color: var(--accent);
            color: var(--accent);
        }}

        .btn-danger {{
            background: var(--danger-soft);
            border-color: rgba(239, 83, 80, 0.45);
            color: var(--danger);
        }}

        .btn-warn {{
            background: var(--warn-soft);
            border-color: rgba(255, 183, 77, 0.45);
            color: var(--warn);
        }}

        .badge {{
            background: var(--accent-soft);
            color: var(--accent);
            padding: 3px 9px;
            border-radius: 999px;
            font-size: 11.5px;
            font-weight: 700;
            white-space: nowrap;
        }}

        .badge-warn {{
            background: var(--warn-soft);
            color: var(--warn);
        }}

        .badge-danger {{
            background: var(--danger-soft);
            color: var(--danger);
        }}

        .banner {{
            padding: 11px 13px;
            border-radius: 11px;
            font-size: 13px;
            display: flex;
            align-items: center;
            justify-content: space-between;
            gap: 8px;
        }}

        .banner-info {{ background: var(--accent-soft); color: var(--accent); }}
        .banner-success {{ background: var(--success-soft); color: var(--success); }}
        .banner-error {{ background: var(--danger-soft); color: var(--danger); }}

        /* Post Cards */
        .post-card {{
            background: var(--surface);
            border: 1px solid var(--border);
            border-radius: 16px;
            padding: 14px;
            display: flex;
            flex-direction: column;
            gap: 10px;
        }}

        .post-header {{
            display: flex;
            align-items: center;
            justify-content: space-between;
            gap: 8px;
        }}

        .post-author {{
            font-size: 13.5px;
            font-weight: 700;
            color: var(--accent);
        }}

        .post-meta {{
            display: flex;
            align-items: center;
            gap: 8px;
            font-size: 11.5px;
            color: var(--muted);
        }}

        .post-body {{
            font-size: 14px;
            line-height: 1.7;
            word-break: break-word;
            unicode-bidi: plaintext;
        }}

        .post-body a {{ color: var(--accent); text-decoration: none; }}

        .fwd-tag {{
            font-size: 11.5px;
            color: var(--accent);
            font-weight: 600;
        }}

        .reply-quote {{
            background: var(--accent-soft);
            border-right: 3px solid var(--accent);
            border-radius: 8px;
            padding: 7px 10px;
            font-size: 12px;
            color: var(--muted);
            unicode-bidi: plaintext;
            overflow: hidden;
            text-overflow: ellipsis;
            display: -webkit-box;
            -webkit-line-clamp: 2;
            -webkit-box-orient: vertical;
        }}

        .media-grid {{
            display: grid;
            grid-template-columns: repeat(2, 1fr);
            gap: 6px;
        }}

        .media-grid.single {{
            grid-template-columns: 1fr;
        }}

        .post-img {{
            width: 100%;
            max-height: 380px;
            min-height: 120px;
            object-fit: cover;
            border-radius: 11px;
            cursor: pointer;
            background: var(--surface-alt);
            transition: transform 0.18s cubic-bezier(0.22, 1, 0.36, 1), opacity 0.2s ease;
        }}

        .post-img:active {{ transform: scale(0.98); }}

        .post-video, .post-audio {{
            width: 100%;
            border-radius: 11px;
        }}

        .post-actions {{
            display: flex;
            align-items: center;
            justify-content: space-between;
            gap: 8px;
            padding-top: 6px;
            border-top: 1px solid var(--border);
            font-size: 11.5px;
            color: var(--muted);
        }}

        /* Storage Manager */
        .stat-grid {{
            display: grid;
            grid-template-columns: repeat(2, 1fr);
            gap: 8px;
        }}

        .stat-tile {{
            background: var(--surface-alt);
            border: 1px solid var(--border);
            border-radius: 12px;
            padding: 10px 12px;
            display: flex;
            flex-direction: column;
            gap: 3px;
        }}

        .stat-val {{ font-size: 15px; font-weight: 800; }}
        .stat-lbl {{ font-size: 11.5px; color: var(--muted); }}

        .storage-bar {{
            height: 10px;
            width: 100%;
            border-radius: 999px;
            background: var(--surface-alt);
            overflow: hidden;
            display: flex;
            transform-origin: right center;
            animation: barGrow 0.45s cubic-bezier(0.22, 1, 0.36, 1) both;
        }}

        .storage-bar > div {{
            transition: width 0.45s cubic-bezier(0.22, 1, 0.36, 1);
        }}

        .seg-img {{ background: #2aabee; }}
        .seg-vid {{ background: #ab47bc; }}
        .seg-aud {{ background: #ffa726; }}
        .seg-orp {{ background: #ef5350; }}

        .file-row {{
            display: flex;
            align-items: center;
            justify-content: space-between;
            gap: 10px;
            padding: 9px 10px;
            border-radius: 11px;
            background: var(--surface-alt);
            border: 1px solid var(--border);
        }}

        .file-thumb {{
            width: 44px;
            height: 44px;
            border-radius: 8px;
            object-fit: cover;
            flex-shrink: 0;
            background: var(--surface);
        }}

        .file-info {{
            flex: 1;
            min-width: 0;
            display: flex;
            flex-direction: column;
            gap: 2px;
        }}

        .file-name {{
            font-size: 12px;
            font-family: monospace;
            overflow: hidden;
            text-overflow: ellipsis;
            white-space: nowrap;
            direction: ltr;
            text-align: left;
        }}

        .file-sub {{
            font-size: 11px;
            color: var(--muted);
        }}

        /* Bottom Navigation */
        .bottom-nav {{
            position: fixed;
            bottom: 0;
            left: 50%;
            transform: translateX(-50%);
            width: 100%;
            max-width: 760px;
            z-index: 65;
            background: var(--header-glass);
            backdrop-filter: blur(12px);
            -webkit-backdrop-filter: blur(12px);
            border-top: 1px solid var(--border);
            display: flex;
            padding: 6px 8px 10px;
            gap: 4px;
        }}

        .nav-item {{
            flex: 1;
            border: none;
            background: transparent;
            color: var(--muted);
            padding: 6px 4px;
            border-radius: 12px;
            font-family: inherit;
            font-size: 11.5px;
            font-weight: 600;
            display: flex;
            flex-direction: column;
            align-items: center;
            gap: 3px;
            cursor: pointer;
            transition: transform 0.16s cubic-bezier(0.22, 1, 0.36, 1), background 0.2s ease, color 0.2s ease;
        }}

        .nav-item:active {{ transform: scale(0.92); }}

        .nav-item.active {{
            color: var(--accent);
            background: var(--accent-soft);
        }}

        .nav-item.active svg {{
            animation: navPop 0.28s cubic-bezier(0.34, 1.56, 0.64, 1);
        }}

        /* Modals & Lightbox */
        .modal-backdrop {{
            position: fixed;
            inset: 0;
            z-index: 990;
            background: rgba(0, 0, 0, 0.72);
            backdrop-filter: blur(4px);
            -webkit-backdrop-filter: blur(4px);
            display: flex;
            align-items: center;
            justify-content: center;
            padding: 18px;
            animation: backdropFade 0.18s ease-out both;
        }}

        .modal-card {{
            width: 100%;
            max-width: 390px;
            background: var(--surface);
            border: 1px solid var(--border);
            border-radius: 18px;
            padding: 18px;
            display: flex;
            flex-direction: column;
            gap: 12px;
            box-shadow: 0 18px 50px rgba(0, 0, 0, 0.45);
            animation: modalPop 0.22s cubic-bezier(0.22, 1, 0.36, 1) both;
        }}

        .lightbox {{
            position: fixed;
            inset: 0;
            z-index: 999;
            background: rgba(0, 0, 0, 0.94);
            display: flex;
            flex-direction: column;
            align-items: center;
            justify-content: center;
            padding: 16px;
            gap: 12px;
            animation: backdropFade 0.18s ease-out both;
        }}

        .lightbox img {{
            max-width: 96vw;
            max-height: 78vh;
            border-radius: 10px;
            object-fit: contain;
            animation: zoomIn 0.24s cubic-bezier(0.22, 1, 0.36, 1) both;
        }}

        .lightbox-bar {{
            display: flex;
            align-items: center;
            gap: 12px;
            color: #fff;
            font-size: 13px;
        }}

        .lb-btn {{
            background: rgba(255, 255, 255, 0.16);
            color: #fff;
            border: none;
            border-radius: 10px;
            padding: 8px 14px;
            font-family: inherit;
            font-size: 13px;
            cursor: pointer;
            transition: transform 0.15s ease, background 0.15s ease;
        }}

        .lb-btn:active {{ transform: scale(0.94); }}

        /* Professional Transitions & Loading Animations */
        .tab-view {{
            display: flex;
            flex-direction: column;
            gap: 12px;
            animation: tabViewIn 0.24s cubic-bezier(0.22, 1, 0.36, 1) both;
        }}

        .tab-view > .card,
        .tab-view > .post-card {{
            animation: cardSlideUp 0.28s cubic-bezier(0.22, 1, 0.36, 1) both;
        }}

        .tab-view > .post-card:nth-child(2) {{ animation-delay: 25ms; }}
        .tab-view > .post-card:nth-child(3) {{ animation-delay: 50ms; }}
        .tab-view > .post-card:nth-child(4) {{ animation-delay: 75ms; }}
        .tab-view > .post-card:nth-child(5) {{ animation-delay: 100ms; }}

        .advanced-panel {{
            display: flex;
            flex-direction: column;
            gap: 12px;
            animation: slideReveal 0.22s cubic-bezier(0.22, 1, 0.36, 1) both;
        }}

        .spinner {{
            width: 17px;
            height: 17px;
            border: 2.3px solid rgba(255, 255, 255, 0.32);
            border-top-color: #ffffff;
            border-radius: 50%;
            animation: spin 0.75s linear infinite;
            flex-shrink: 0;
        }}

        .loading-shimmer {{
            position: relative;
            overflow: hidden;
        }}

        .loading-shimmer::after {{
            content: "";
            position: absolute;
            inset: 0;
            background: linear-gradient(90deg, transparent, rgba(255, 255, 255, 0.08), transparent);
            transform: translateX(-100%);
            animation: shimmerSweep 1.4s ease-in-out infinite;
        }}

        /* In-App Telegram-Style Updater */
        .version-chip {{
            display: inline-block;
            font-size: 10px;
            font-weight: 700;
            padding: 1px 6px;
            margin-inline-start: 6px;
            border-radius: 999px;
            background: var(--accent-soft);
            color: var(--accent);
            border: 1px solid rgba(51, 144, 236, 0.25);
            vertical-align: middle;
        }}

        .update-pill {{
            background: linear-gradient(135deg, var(--accent) 0%, #1a73e8 100%);
            color: #ffffff;
            border: none;
            border-radius: 999px;
            padding: 6px 11px;
            font-family: inherit;
            font-size: 11.5px;
            font-weight: 700;
            cursor: pointer;
            display: inline-flex;
            align-items: center;
            gap: 5px;
            box-shadow: 0 3px 12px rgba(51, 144, 236, 0.35);
            animation: updatePulse 2.4s ease-in-out infinite;
            transition: transform 0.16s ease, opacity 0.16s ease;
        }}

        .update-pill:active {{ transform: scale(0.93); }}

        .update-banner {{
            background: linear-gradient(135deg, rgba(51, 144, 236, 0.16) 0%, rgba(26, 115, 232, 0.08) 100%);
            border: 1px solid rgba(51, 144, 236, 0.35);
            border-radius: 14px;
            padding: 11px 13px;
            display: flex;
            align-items: center;
            justify-content: space-between;
            gap: 10px;
            animation: slideReveal 0.24s cubic-bezier(0.22, 1, 0.36, 1) both;
        }}

        .update-banner-text {{
            display: flex;
            flex-direction: column;
            gap: 2px;
            min-width: 0;
        }}

        .update-banner-title {{
            font-size: 13px;
            font-weight: 700;
            color: var(--text);
        }}

        .update-banner-sub {{
            font-size: 11.5px;
            color: var(--muted);
        }}

        .changelog-box {{
            background: var(--surface-2);
            border: 1px solid var(--border);
            border-radius: 12px;
            padding: 10px 12px;
            max-height: 180px;
            overflow-y: auto;
            font-size: 12.5px;
            line-height: 1.65;
            white-space: pre-wrap;
            color: var(--text);
        }}

        .update-progress-track {{
            width: 100%;
            height: 10px;
            border-radius: 999px;
            background: var(--surface-2);
            border: 1px solid var(--border);
            overflow: hidden;
        }}

        .update-progress-fill {{
            height: 100%;
            border-radius: 999px;
            background: linear-gradient(90deg, var(--accent), #5eb5f7);
            transition: width 0.22s ease;
        }}

        @keyframes updatePulse {{
            0%, 100% {{ box-shadow: 0 3px 12px rgba(51, 144, 236, 0.35); }}
            50% {{ box-shadow: 0 4px 18px rgba(51, 144, 236, 0.65); }}
        }}

        @keyframes tabViewIn {{
            from {{ opacity: 0; transform: translateY(8px); }}
            to {{ opacity: 1; transform: translateY(0); }}
        }}

        @keyframes cardSlideUp {{
            from {{ opacity: 0; transform: translateY(12px); }}
            to {{ opacity: 1; transform: translateY(0); }}
        }}

        @keyframes slideReveal {{
            from {{ opacity: 0; transform: translateY(-6px); }}
            to {{ opacity: 1; transform: translateY(0); }}
        }}

        @keyframes backdropFade {{
            from {{ opacity: 0; }}
            to {{ opacity: 1; }}
        }}

        @keyframes modalPop {{
            from {{ opacity: 0; transform: scale(0.92) translateY(8px); }}
            to {{ opacity: 1; transform: scale(1) translateY(0); }}
        }}

        @keyframes zoomIn {{
            from {{ opacity: 0; transform: scale(0.92); }}
            to {{ opacity: 1; transform: scale(1); }}
        }}

        @keyframes navPop {{
            0% {{ transform: scale(0.85); }}
            60% {{ transform: scale(1.14); }}
            100% {{ transform: scale(1); }}
        }}

        @keyframes spin {{
            to {{ transform: rotate(360deg); }}
        }}

        @keyframes shimmerSweep {{
            100% {{ transform: translateX(100%); }}
        }}

        @keyframes barGrow {{
            from {{ opacity: 0.4; transform: scaleX(0.35); }}
            to {{ opacity: 1; transform: scaleX(1); }}
        }}

        @media (prefers-reduced-motion: reduce) {{
            *, *::before, *::after {{
                animation-duration: 0.01ms !important;
                animation-iteration-count: 1 !important;
                transition-duration: 0.01ms !important;
            }}
        }}
        "#
    )
}
