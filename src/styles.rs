const VAZIRMATN_FACE_CSS: &str = include_str!(concat!(env!("OUT_DIR"), "/vazirmatn_font_css.txt"));

pub fn build_app_css(dark_mode: bool) -> String {
    let color_scheme = if dark_mode { "dark" } else { "light" };
    let (
        chrome,
        bg,
        surface,
        raised,
        text,
        text_secondary,
        text_muted,
        border,
        border_strong,
        accent,
        accent_soft,
        btn_primary_bg,
        btn_primary_fg,
        positive,
        positive_soft,
        negative,
        negative_soft,
        top_highlight,
    ) = if dark_mode {
        (
            "#0f0f10",
            "#141415",
            "#19191b",
            "#232325",
            "#ededed",
            "#a1a1a6",
            "#85858b",
            "rgba(237, 237, 237, 0.08)",
            "rgba(237, 237, 237, 0.14)",
            "#4ea4f6",
            "rgba(78, 164, 246, 0.12)",
            "#ededed",
            "#141415",
            "#4cc38a",
            "rgba(76, 195, 138, 0.10)",
            "#e5484d",
            "rgba(229, 72, 77, 0.10)",
            "inset 0 1px 0 rgba(255, 255, 255, 0.08)",
        )
    } else {
        (
            "#f4f4f5",
            "#fafafa",
            "#ffffff",
            "#f4f4f5",
            "#171717",
            "#525252",
            "#737373",
            "rgba(23, 23, 23, 0.08)",
            "rgba(23, 23, 23, 0.15)",
            "#1d74d4",
            "rgba(29, 116, 212, 0.10)",
            "#171717",
            "#ffffff",
            "#16a34a",
            "rgba(22, 163, 74, 0.08)",
            "#dc2626",
            "rgba(220, 38, 38, 0.08)",
            "0 1px 2px rgba(0, 0, 0, 0.05)",
        )
    };

    format!(
        r#"
        {VAZIRMATN_FACE_CSS}

        :root {{
            color-scheme: {color_scheme};
            --chrome: {chrome};
            --bg: {bg};
            --surface: {surface};
            --raised: {raised};
            --text: {text};
            --text-secondary: {text_secondary};
            --text-muted: {text_muted};
            --border: {border};
            --border-strong: {border_strong};
            --accent: {accent};
            --accent-soft: {accent_soft};
            --btn-primary-bg: {btn_primary_bg};
            --btn-primary-fg: {btn_primary_fg};
            --positive: {positive};
            --positive-soft: {positive_soft};
            --negative: {negative};
            --negative-soft: {negative_soft};
            --top-highlight: {top_highlight};
            --ease: cubic-bezier(0.22, 1, 0.36, 1);
        }}

        *, *::before, *::after {{
            box-sizing: border-box;
        }}

        html, body {{
            margin: 0;
            padding: 0;
            background: var(--bg);
            color: var(--text);
            font-family: 'Vazirmatn', system-ui, -apple-system, sans-serif;
            font-size: 15px;
            font-weight: 400;
            line-height: 1.7;
            letter-spacing: 0;
            -webkit-font-smoothing: antialiased;
            -webkit-tap-highlight-color: transparent;
            direction: rtl;
        }}

        button, input, textarea, select {{
            font-family: inherit;
            letter-spacing: 0;
        }}

        .mono, .tabular {{
            font-variant-numeric: tabular-nums;
        }}

        .mono {{
            font-family: ui-monospace, 'SFMono-Regular', Menlo, Consolas, monospace;
            font-size: 12.5px;
        }}

        .app-shell {{
            min-height: 100vh;
            max-width: 720px;
            margin: 0 auto;
            display: flex;
            flex-direction: column;
            padding-bottom: 80px;
        }}

        /* Top Chrome Bar (56px height, 4px grid, quiet hairline) */
        .topbar {{
            position: sticky;
            top: 0;
            z-index: 60;
            height: 56px;
            background: var(--chrome);
            border-bottom: 1px solid var(--border);
            padding: 0 16px;
            display: flex;
            align-items: center;
            justify-content: space-between;
            gap: 12px;
        }}

        .brand-wrap {{
            display: flex;
            align-items: center;
            gap: 12px;
            min-width: 0;
        }}

        .brand-mark {{
            width: 32px;
            height: 32px;
            border-radius: 8px;
            background: var(--raised);
            border: 1px solid var(--border-strong);
            color: var(--text);
            display: flex;
            align-items: center;
            justify-content: center;
            flex-shrink: 0;
        }}

        .brand-title-row {{
            display: flex;
            align-items: center;
            gap: 8px;
        }}

        .brand-title {{
            font-size: 16px;
            font-weight: 500;
            line-height: 1.2;
            color: var(--text);
            white-space: nowrap;
        }}

        .version-text {{
            font-size: 12px;
            color: var(--text-muted);
            font-variant-numeric: tabular-nums;
        }}

        .brand-sub {{
            font-size: 12.5px;
            line-height: 1.4;
            color: var(--text-muted);
        }}

        .top-actions {{
            display: flex;
            align-items: center;
            gap: 8px;
            flex-shrink: 0;
        }}

        .chrome-btn {{
            height: 36px;
            padding: 0 12px;
            border-radius: 8px;
            border: 1px solid var(--border);
            background: var(--surface);
            color: var(--text-secondary);
            font-size: 13px;
            font-weight: 500;
            cursor: pointer;
            display: inline-flex;
            align-items: center;
            justify-content: center;
            gap: 6px;
            transition: background-color 150ms var(--ease), border-color 150ms var(--ease), color 150ms var(--ease), transform 140ms var(--ease);
        }}

        .chrome-btn:hover {{
            background: var(--raised);
            color: var(--text);
        }}

        .chrome-btn:active {{
            transform: scale(0.98);
        }}

        .chrome-btn:disabled {{
            opacity: 0.5;
            cursor: default;
        }}

        .chrome-icon-btn {{
            width: 36px;
            padding: 0;
        }}

        .status-dot {{
            width: 6px;
            height: 6px;
            border-radius: 50%;
            background: var(--accent);
            flex-shrink: 0;
        }}

        /* Main Workspace Content */
        .content {{
            flex: 1;
            padding: 16px;
            display: flex;
            flex-direction: column;
            gap: 16px;
        }}

        .tab-view {{
            display: flex;
            flex-direction: column;
            gap: 16px;
            animation: viewEnter 200ms var(--ease) both;
        }}

        /* Cards & Architectural Surface Steps */
        .card {{
            background: var(--surface);
            border: 1px solid var(--border);
            border-radius: 12px;
            padding: 16px;
            display: flex;
            flex-direction: column;
            gap: 16px;
        }}

        .section-head {{
            display: flex;
            align-items: center;
            justify-content: space-between;
            gap: 12px;
        }}

        .section-title {{
            font-size: 15px;
            font-weight: 500;
            line-height: 1.4;
            color: var(--text);
        }}

        .meta-muted {{
            font-size: 13px;
            line-height: 1.5;
            color: var(--text-muted);
        }}

        .meta-secondary {{
            font-size: 13.5px;
            line-height: 1.6;
            color: var(--text-secondary);
        }}

        /* Notice Banners & In-App Update Strip */
        .notice {{
            background: var(--surface);
            border: 1px solid var(--border);
            border-inline-start: 2px solid var(--text-muted);
            border-radius: 10px;
            padding: 12px 16px;
            display: flex;
            align-items: center;
            justify-content: space-between;
            gap: 12px;
            font-size: 13.5px;
            line-height: 1.55;
            animation: viewEnter 180ms var(--ease) both;
        }}

        .notice-accent {{
            border-inline-start-color: var(--accent);
        }}

        .notice-ok {{
            border-inline-start-color: var(--positive);
            background: var(--positive-soft);
        }}

        .notice-err {{
            border-inline-start-color: var(--negative);
            background: var(--negative-soft);
        }}

        .notice-body {{
            display: flex;
            flex-direction: column;
            gap: 2px;
            min-width: 0;
        }}

        /* Inputs & Segmented Strips */
        .field-group {{
            display: flex;
            flex-direction: column;
            gap: 8px;
        }}

        .field-label {{
            font-size: 13px;
            font-weight: 500;
            color: var(--text-secondary);
        }}

        .input {{
            width: 100%;
            height: 44px;
            padding: 0 12px;
            border-radius: 8px;
            border: 1px solid var(--border-strong);
            background: var(--raised);
            color: var(--text);
            font-size: 15px;
            outline: none;
            transition: border-color 150ms var(--ease), background-color 150ms var(--ease);
        }}

        .input::placeholder {{
            color: var(--text-muted);
        }}

        .input:focus {{
            border-color: var(--accent);
        }}

        .input-ltr {{
            direction: ltr;
            text-align: end;
        }}

        .input-num {{
            width: 72px;
            height: 36px;
            padding: 0 8px;
            text-align: center;
            font-variant-numeric: tabular-nums;
        }}

        .segment-group {{
            display: flex;
            flex-wrap: wrap;
            gap: 4px;
            padding: 4px;
            background: var(--raised);
            border: 1px solid var(--border);
            border-radius: 10px;
            align-items: center;
        }}

        .segment-btn {{
            height: 32px;
            padding: 0 12px;
            border: none;
            border-radius: 6px;
            background: transparent;
            color: var(--text-secondary);
            font-size: 13px;
            font-weight: 500;
            cursor: pointer;
            display: inline-flex;
            align-items: center;
            justify-content: center;
            gap: 6px;
            font-variant-numeric: tabular-nums;
            transition: background-color 150ms var(--ease), color 150ms var(--ease), transform 140ms var(--ease);
        }}

        .segment-btn:active {{
            transform: scale(0.98);
        }}

        .segment-btn.active {{
            background: var(--surface);
            color: var(--text);
            box-shadow: var(--top-highlight);
            border: 1px solid var(--border);
        }}

        /* Action Buttons */
        .actions-row {{
            display: flex;
            flex-wrap: wrap;
            gap: 8px;
            align-items: center;
        }}

        .btn {{
            height: 36px;
            padding: 0 16px;
            border-radius: 8px;
            border: 1px solid var(--border-strong);
            background: var(--raised);
            color: var(--text);
            font-size: 13px;
            font-weight: 500;
            cursor: pointer;
            text-decoration: none;
            display: inline-flex;
            align-items: center;
            justify-content: center;
            gap: 8px;
            transition: background-color 150ms var(--ease), border-color 150ms var(--ease), opacity 150ms var(--ease), transform 140ms var(--ease);
        }}

        .btn:hover {{
            border-color: var(--text-muted);
        }}

        .btn:active {{
            transform: scale(0.98);
        }}

        .btn:disabled {{
            opacity: 0.45;
            cursor: default;
        }}

        .btn-primary {{
            height: 44px;
            width: 100%;
            padding: 0 16px;
            border-radius: 8px;
            border: 1px solid transparent;
            background: var(--btn-primary-bg);
            color: var(--btn-primary-fg);
            font-size: 14.5px;
            font-weight: 500;
            cursor: pointer;
            display: inline-flex;
            align-items: center;
            justify-content: center;
            gap: 8px;
            transition: opacity 150ms var(--ease), transform 140ms var(--ease);
        }}

        .btn-primary-compact {{
            height: 36px;
            width: auto;
            padding: 0 16px;
            font-size: 13.5px;
        }}

        .btn-primary:active {{
            transform: scale(0.98);
        }}

        .btn-primary:disabled {{
            opacity: 0.55;
            cursor: default;
        }}

        .btn-accent-outline {{
            border-color: var(--accent);
            background: var(--accent-soft);
            color: var(--accent);
        }}

        .btn-danger {{
            border-color: rgba(229, 72, 77, 0.25);
            background: var(--negative-soft);
            color: var(--negative);
        }}

        .btn-ghost {{
            height: 32px;
            padding: 0 10px;
            border: none;
            background: transparent;
            color: var(--text-secondary);
            border-radius: 6px;
            font-size: 13px;
            font-weight: 500;
            cursor: pointer;
            text-decoration: none;
            display: inline-flex;
            align-items: center;
            gap: 6px;
            transition: background-color 150ms var(--ease), color 150ms var(--ease);
        }}

        .btn-ghost:hover {{
            background: var(--raised);
            color: var(--text);
        }}

        /* Hairline List Groups & Switches */
        .list-group {{
            border: 1px solid var(--border);
            border-radius: 10px;
            background: var(--surface);
            overflow: hidden;
        }}

        .list-row {{
            padding: 12px 16px;
            display: flex;
            align-items: center;
            justify-content: space-between;
            gap: 12px;
            border-bottom: 1px solid var(--border);
            transition: background-color 150ms var(--ease);
        }}

        .list-row:last-child {{
            border-bottom: none;
        }}

        .list-row-clickable {{
            cursor: pointer;
            width: 100%;
            text-align: start;
            background: transparent;
            border-inline: none;
            border-top: none;
            color: inherit;
        }}

        .list-row-clickable:hover {{
            background: var(--raised);
        }}

        .row-main {{
            display: flex;
            align-items: center;
            gap: 10px;
            min-width: 0;
        }}

        .row-icon {{
            width: 20px;
            height: 20px;
            color: var(--text-muted);
            display: inline-flex;
            align-items: center;
            justify-content: center;
            flex-shrink: 0;
        }}

        .switch-info {{
            display: flex;
            flex-direction: column;
            gap: 2px;
            min-width: 0;
        }}

        .switch-title {{
            font-size: 14px;
            font-weight: 500;
            color: var(--text);
        }}

        .switch-desc {{
            font-size: 12.5px;
            line-height: 1.5;
            color: var(--text-muted);
        }}

        .switch-track {{
            width: 40px;
            height: 24px;
            border-radius: 12px;
            background: var(--raised);
            border: 1px solid var(--border-strong);
            position: relative;
            flex-shrink: 0;
            transition: background-color 160ms var(--ease), border-color 160ms var(--ease);
        }}

        .switch-track.on {{
            background: var(--accent);
            border-color: var(--accent);
        }}

        .switch-thumb {{
            width: 18px;
            height: 18px;
            border-radius: 50%;
            background: #ffffff;
            position: absolute;
            top: 2px;
            inset-inline-start: 2px;
            transition: transform 160ms var(--ease);
        }}

        .switch-track.on .switch-thumb {{
            transform: translateX(-16px);
        }}

        .panel-stack {{
            display: flex;
            flex-direction: column;
            gap: 16px;
            padding-top: 4px;
            animation: viewEnter 180ms var(--ease) both;
        }}

        /* Reader Masthead & Editorial Dispatch Posts */
        .channel-masthead {{
            border-inline-start: 2px solid var(--accent);
            padding-inline-start: 12px;
            display: flex;
            flex-direction: column;
            gap: 4px;
        }}

        .post-card {{
            background: var(--surface);
            border: 1px solid var(--border);
            border-radius: 12px;
            padding: 16px;
            display: flex;
            flex-direction: column;
            gap: 12px;
        }}

        .post-header {{
            display: flex;
            align-items: baseline;
            justify-content: space-between;
            gap: 12px;
        }}

        .post-author {{
            font-size: 14px;
            font-weight: 500;
            color: var(--text);
        }}

        .post-meta {{
            display: flex;
            align-items: center;
            gap: 12px;
            font-size: 12px;
            color: var(--text-muted);
            font-variant-numeric: tabular-nums;
            flex-shrink: 0;
        }}

        .fwd-line {{
            font-size: 12.5px;
            color: var(--accent);
            font-weight: 500;
        }}

        .reply-rail {{
            background: var(--raised);
            border-inline-start: 2px solid var(--accent);
            border-radius: 6px;
            padding: 8px 12px;
            font-size: 13px;
            line-height: 1.55;
            color: var(--text-secondary);
        }}

        .post-body {{
            font-size: 15px;
            line-height: 1.75;
            word-break: break-word;
            color: var(--text);
        }}

        .post-body a {{
            color: var(--accent);
            text-decoration: underline;
            text-underline-offset: 3px;
        }}

        .post-body pre, .post-body code {{
            background: var(--raised);
            border: 1px solid var(--border);
            border-radius: 6px;
            padding: 2px 6px;
            font-family: ui-monospace, monospace;
            font-size: 13px;
            direction: ltr;
            unicode-bidi: isolate;
        }}

        .media-grid {{
            display: grid;
            grid-template-columns: repeat(auto-fill, minmax(152px, 1fr));
            gap: 8px;
        }}

        .media-grid.single {{
            grid-template-columns: 1fr;
        }}

        .post-img {{
            width: 100%;
            max-height: 360px;
            object-fit: cover;
            border-radius: 8px;
            border: 1px solid var(--border);
            background: var(--raised);
            cursor: pointer;
            transition: opacity 150ms var(--ease);
        }}

        .post-img:hover {{
            opacity: 0.92;
        }}

        .post-video, .post-audio {{
            width: 100%;
            border-radius: 8px;
            background: #000000;
            outline: none;
        }}

        .post-footer {{
            padding-top: 12px;
            border-top: 1px solid var(--border);
            display: flex;
            align-items: center;
            justify-content: space-between;
            gap: 12px;
            font-size: 12.5px;
            color: var(--text-muted);
        }}

        /* Storage Ledger & Stats */
        .stat-strip {{
            display: grid;
            grid-template-columns: repeat(3, 1fr);
            gap: 8px;
        }}

        .stat-cell {{
            background: var(--raised);
            border: 1px solid var(--border);
            border-radius: 8px;
            padding: 12px;
            display: flex;
            flex-direction: column;
            gap: 4px;
        }}

        .stat-val {{
            font-size: 18px;
            font-weight: 500;
            line-height: 1.2;
            color: var(--text);
            font-variant-numeric: tabular-nums;
        }}

        .stat-lbl {{
            font-size: 12.5px;
            color: var(--text-muted);
        }}

        .ledger-track {{
            width: 100%;
            height: 6px;
            border-radius: 4px;
            background: var(--raised);
            overflow: hidden;
            display: flex;
        }}

        .seg-img {{ background: var(--accent); }}
        .seg-vid {{ background: var(--text-secondary); }}
        .seg-aud {{ background: var(--text-muted); }}
        .seg-orp {{ background: var(--negative); }}

        .file-thumb {{
            width: 44px;
            height: 44px;
            border-radius: 6px;
            object-fit: cover;
            background: var(--raised);
            border: 1px solid var(--border);
            flex-shrink: 0;
        }}

        /* Progress Track (RTL fill from start edge) */
        .progress-track {{
            width: 100%;
            height: 6px;
            border-radius: 4px;
            background: var(--raised);
            overflow: hidden;
        }}

        .progress-fill {{
            height: 100%;
            border-radius: 4px;
            background: var(--accent);
            transition: width 200ms var(--ease);
        }}

        .changelog-box {{
            background: var(--raised);
            border: 1px solid var(--border);
            border-radius: 8px;
            padding: 12px;
            max-height: 180px;
            overflow-y: auto;
            font-size: 13px;
            line-height: 1.65;
            white-space: pre-wrap;
            color: var(--text-secondary);
        }}

        /* Bottom Tab Navigation (56px, clean surface step) */
        .bottom-nav {{
            position: fixed;
            bottom: 0;
            left: 0;
            right: 0;
            z-index: 70;
            background: var(--chrome);
            border-top: 1px solid var(--border);
            display: flex;
            justify-content: center;
        }}

        .bottom-nav-inner {{
            width: 100%;
            max-width: 720px;
            height: 56px;
            padding: 4px 12px;
            display: grid;
            grid-template-columns: repeat(3, 1fr);
            gap: 8px;
            align-items: center;
        }}

        .nav-item {{
            height: 44px;
            border: 1px solid transparent;
            background: transparent;
            color: var(--text-muted);
            padding: 4px 8px;
            border-radius: 8px;
            font-size: 12px;
            font-weight: 500;
            display: flex;
            flex-direction: column;
            align-items: center;
            justify-content: center;
            gap: 2px;
            cursor: pointer;
            font-variant-numeric: tabular-nums;
            transition: background-color 150ms var(--ease), color 150ms var(--ease), border-color 150ms var(--ease), transform 140ms var(--ease);
        }}

        .nav-item:active {{
            transform: scale(0.98);
        }}

        .nav-item.active {{
            color: var(--text);
            background: var(--raised);
            border-color: var(--border);
            box-shadow: var(--top-highlight);
        }}

        .nav-item.active svg {{
            color: var(--accent);
        }}

        /* Modals & Lightbox */
        .modal-backdrop {{
            position: fixed;
            inset: 0;
            z-index: 990;
            background: rgba(0, 0, 0, 0.72);
            display: flex;
            align-items: center;
            justify-content: center;
            padding: 16px;
            animation: fadeIn 180ms var(--ease) both;
        }}

        .modal-card {{
            width: 100%;
            max-width: 400px;
            background: var(--surface);
            border: 1px solid var(--border-strong);
            border-radius: 16px;
            padding: 20px;
            display: flex;
            flex-direction: column;
            gap: 16px;
            animation: viewEnter 200ms var(--ease) both;
        }}

        .lightbox {{
            position: fixed;
            inset: 0;
            z-index: 999;
            background: rgba(10, 10, 11, 0.94);
            display: flex;
            flex-direction: column;
            align-items: center;
            justify-content: center;
            padding: 16px;
            gap: 16px;
            animation: fadeIn 180ms var(--ease) both;
        }}

        .lightbox img {{
            max-width: 96vw;
            max-height: 78vh;
            border-radius: 8px;
            object-fit: contain;
        }}

        .lightbox-bar {{
            display: flex;
            align-items: center;
            gap: 12px;
            color: #ededed;
            font-size: 13.5px;
            font-variant-numeric: tabular-nums;
        }}

        .spinner {{
            width: 16px;
            height: 16px;
            border: 1.8px solid currentColor;
            border-top-color: transparent;
            border-radius: 50%;
            animation: spin 750ms linear infinite;
            flex-shrink: 0;
        }}

        .icon-rtl-flip {{
            display: inline-flex;
        }}

        [dir="rtl"] .icon-rtl-flip {{
            transform: scaleX(-1);
        }}

        @keyframes viewEnter {{
            from {{ opacity: 0; transform: translateY(6px); }}
            to {{ opacity: 1; transform: translateY(0); }}
        }}

        @keyframes fadeIn {{
            from {{ opacity: 0; }}
            to {{ opacity: 1; }}
        }}

        @keyframes spin {{
            to {{ transform: rotate(360deg); }}
        }}

        @media (prefers-reduced-motion: reduce) {{
            *, *::before, *::after {{
                animation-duration: 0.01ms !important;
                transition-duration: 0.01ms !important;
            }}
        }}
        "#
    )
}
