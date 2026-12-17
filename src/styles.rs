const VAZIRMATN_FACE_CSS: &str = include_str!(concat!(env!("OUT_DIR"), "/vazirmatn_font_css.txt"));

// Subtle Telegram-style geometric pattern background (zero loud glow, crisp linework)
const CHAT_BG_DARK: &str = "#0e1621";
const CHAT_BG_LIGHT: &str = "#dfe8ef";
const CHAT_PATTERN_DARK: &str = r#"url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='120' height='120' viewBox='0 0 120 120' fill='none'%3E%3Cg stroke='%23ffffff' stroke-opacity='0.032' stroke-width='1.1' stroke-linecap='round' stroke-linejoin='round'%3E%3Cpath d='M16 26l18-7-5 19-6-6-7 3z'/%3E%3Ccircle cx='78' cy='24' r='6'/%3E%3Cpath d='M92 52c4-5 11-5 15 0s4 11-7 17c-11-6-12-12-8-17z'/%3E%3Crect x='18' y='72' width='16' height='13' rx='3'/%3E%3Cpath d='M58 76l5 10h-10z'/%3E%3Ccircle cx='60' cy='46' r='3'/%3E%3Cpath d='M86 96h14'/%3E%3Cpath d='M36 100c3-4 8-4 11 0'/%3E%3C/g%3E%3C/svg%3E")"#;
const CHAT_PATTERN_LIGHT: &str = r#"url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='120' height='120' viewBox='0 0 120 120' fill='none'%3E%3Cg stroke='%23182533' stroke-opacity='0.045' stroke-width='1.1' stroke-linecap='round' stroke-linejoin='round'%3E%3Cpath d='M16 26l18-7-5 19-6-6-7 3z'/%3E%3Ccircle cx='78' cy='24' r='6'/%3E%3Cpath d='M92 52c4-5 11-5 15 0s4 11-7 17c-11-6-12-12-8-17z'/%3E%3Crect x='18' y='72' width='16' height='13' rx='3'/%3E%3Cpath d='M58 76l5 10h-10z'/%3E%3Ccircle cx='60' cy='46' r='3'/%3E%3Cpath d='M86 96h14'/%3E%3Cpath d='M36 100c3-4 8-4 11 0'/%3E%3C/g%3E%3C/svg%3E")"#;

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
        tg_header,
        tg_canvas,
        tg_pattern,
        tg_bubble,
        tg_bubble_hl,
        tg_bubble_border,
        tg_reply_bg,
        tg_pill_bg,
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
            "#52a8f2",
            "rgba(82, 168, 242, 0.13)",
            "#ededed",
            "#141415",
            "#4cc38a",
            "rgba(76, 195, 138, 0.10)",
            "#e5484d",
            "rgba(229, 72, 77, 0.10)",
            "inset 0 1px 0 rgba(255, 255, 255, 0.08)",
            "#17212b",
            CHAT_BG_DARK,
            CHAT_PATTERN_DARK,
            "#182533",
            "#22374d",
            "rgba(255, 255, 255, 0.05)",
            "rgba(82, 168, 242, 0.13)",
            "rgba(15, 23, 33, 0.62)",
        )
    } else {
        (
            "#ffffff",
            "#f4f4f5",
            "#ffffff",
            "#ececef",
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
            "#ffffff",
            CHAT_BG_LIGHT,
            CHAT_PATTERN_LIGHT,
            "#ffffff",
            "#eef6ff",
            "rgba(16, 32, 48, 0.08)",
            "rgba(29, 116, 212, 0.09)",
            "rgba(24, 37, 51, 0.24)",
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
            --tg-header: {tg_header};
            --tg-canvas: {tg_canvas};
            --tg-bubble: {tg_bubble};
            --tg-bubble-hl: {tg_bubble_hl};
            --tg-bubble-border: {tg_bubble_border};
            --tg-reply-bg: {tg_reply_bg};
            --tg-pill-bg: {tg_pill_bg};
            --ease: cubic-bezier(0.22, 1, 0.36, 1);
        }}

        *, *::before, *::after {{
            box-sizing: border-box;
        }}

        html, body {{
            margin: 0;
            padding: 0;
            width: 100%;
            max-width: 100%;
            overflow-x: hidden;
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
            width: 100%;
            max-width: 720px;
            min-height: 100vh;
            margin: 0 auto;
            display: flex;
            flex-direction: column;
            overflow-x: hidden;
            padding-bottom: calc(68px + env(safe-area-inset-bottom, 0px));
        }}

        .app-shell.chat-mode {{
            background-color: var(--tg-canvas);
            background-image: {tg_pattern};
            background-repeat: repeat;
            background-size: 120px 120px;
            padding-bottom: calc(18px + env(safe-area-inset-bottom, 0px));
        }}

        /* Top Bar: Clean 56px height, zero clutter */
        .topbar {{
            position: sticky;
            top: 0;
            z-index: 60;
            width: 100%;
            min-height: 56px;
            padding-top: env(safe-area-inset-top, 0px);
            background: var(--chrome);
            border-bottom: 1px solid var(--border);
            padding-inline: 16px;
            display: flex;
            align-items: center;
            justify-content: space-between;
            gap: 12px;
        }}

        .app-shell.chat-mode .topbar {{
            background: var(--tg-header);
            border-bottom-color: var(--tg-bubble-border);
            padding-inline: 8px 12px;
        }}

        .topbar-title {{
            font-size: 17px;
            font-weight: 500;
            line-height: 1.2;
            color: var(--text);
            white-space: nowrap;
        }}

        .topbar-left-actions {{
            display: flex;
            align-items: center;
            gap: 8px;
            flex-shrink: 0;
        }}

        .chrome-icon-btn {{
            position: relative;
            width: 38px;
            height: 38px;
            padding: 0;
            border-radius: 8px;
            border: 1px solid transparent;
            background: transparent;
            color: var(--text-secondary);
            cursor: pointer;
            display: inline-flex;
            align-items: center;
            justify-content: center;
            transition: background-color 150ms var(--ease), color 150ms var(--ease), transform 140ms var(--ease);
        }}

        .chrome-icon-btn:hover {{
            background: var(--raised);
            color: var(--text);
        }}

        .chrome-icon-btn:active {{
            transform: scale(0.96);
        }}

        .notif-dot {{
            position: absolute;
            top: 7px;
            inset-inline-start: 7px;
            width: 7px;
            height: 7px;
            border-radius: 50%;
            background: var(--accent);
        }}

        /* Channel Chat Top Header */
        .chat-header-start {{
            display: flex;
            align-items: center;
            gap: 8px;
            min-width: 0;
            flex: 1;
        }}

        .channel-identity-btn {{
            display: flex;
            align-items: center;
            gap: 10px;
            min-width: 0;
            flex: 1;
            padding: 4px 6px;
            border: none;
            border-radius: 8px;
            background: transparent;
            color: inherit;
            text-align: start;
            cursor: pointer;
            transition: background-color 150ms var(--ease);
        }}

        .channel-identity-btn:hover {{
            background: var(--raised);
        }}

        .avatar-circle {{
            width: 38px;
            height: 38px;
            border-radius: 50%;
            background: var(--raised);
            border: 1px solid var(--border-strong);
            color: var(--accent);
            font-size: 15px;
            font-weight: 500;
            display: inline-flex;
            align-items: center;
            justify-content: center;
            overflow: hidden;
            flex-shrink: 0;
        }}

        .avatar-circle.lg {{
            width: 68px;
            height: 68px;
            font-size: 24px;
        }}

        .avatar-img {{
            width: 100%;
            height: 100%;
            object-fit: cover;
            display: block;
        }}

        .chat-header-meta {{
            display: flex;
            flex-direction: column;
            min-width: 0;
        }}

        .chat-header-title {{
            font-size: 15px;
            font-weight: 500;
            line-height: 1.3;
            color: var(--text);
            white-space: nowrap;
            overflow: hidden;
            text-overflow: ellipsis;
        }}

        .chat-header-sub {{
            font-size: 12px;
            line-height: 1.3;
            color: var(--text-muted);
            white-space: nowrap;
            overflow: hidden;
            text-overflow: ellipsis;
        }}

        /* Left Slide-Out Hamburger Drawer */
        .drawer-backdrop {{
            position: fixed;
            inset: 0;
            z-index: 950;
            background: rgba(0, 0, 0, 0.56);
            display: flex;
            justify-content: flex-end;
            animation: fadeIn 160ms var(--ease) both;
        }}

        /* In RTL, justify-content: flex-end puts child on the physical LEFT edge */
        .drawer-panel {{
            width: 284px;
            max-width: 82vw;
            height: 100%;
            background: var(--chrome);
            border-inline-start: 1px solid var(--border-strong);
            padding-top: env(safe-area-inset-top, 0px);
            padding-bottom: calc(16px + env(safe-area-inset-bottom, 0px));
            display: flex;
            flex-direction: column;
            animation: drawerSlideLeft 200ms var(--ease) both;
        }}

        .drawer-header {{
            padding: 20px 16px 16px;
            border-bottom: 1px solid var(--border);
            display: flex;
            align-items: center;
            justify-content: space-between;
            gap: 12px;
        }}

        .drawer-nav {{
            flex: 1;
            padding: 8px;
            display: flex;
            flex-direction: column;
            gap: 4px;
            overflow-y: auto;
        }}

        .drawer-item {{
            width: 100%;
            height: 44px;
            padding: 0 12px;
            border-radius: 8px;
            border: 1px solid transparent;
            background: transparent;
            color: var(--text-secondary);
            font-size: 14px;
            font-weight: 500;
            display: flex;
            align-items: center;
            justify-content: space-between;
            gap: 12px;
            cursor: pointer;
            text-align: start;
            transition: background-color 140ms var(--ease), color 140ms var(--ease);
        }}

        .drawer-item:hover {{
            background: var(--raised);
            color: var(--text);
        }}

        .drawer-item.active {{
            background: var(--surface);
            border-color: var(--border);
            color: var(--text);
        }}

        .drawer-item.active svg {{
            color: var(--accent);
        }}

        .drawer-footer {{
            padding: 12px 16px 0;
            border-top: 1px solid var(--border);
            display: flex;
            flex-direction: column;
            gap: 4px;
        }}

        /* Main Content */
        .content {{
            flex: 1;
            padding: 16px;
            display: flex;
            flex-direction: column;
            gap: 16px;
        }}

        .content.chat-content {{
            padding: 12px 12px 16px;
            gap: 12px;
        }}

        .tab-view {{
            display: flex;
            flex-direction: column;
            gap: 16px;
            animation: viewEnter 180ms var(--ease) both;
        }}

        /* Cards & Section Headers */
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

        /* Notices */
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
            animation: viewEnter 160ms var(--ease) both;
        }}

        .notice-accent {{ border-inline-start-color: var(--accent); }}
        .notice-ok {{ border-inline-start-color: var(--positive); background: var(--positive-soft); }}
        .notice-err {{ border-inline-start-color: var(--negative); background: var(--negative-soft); }}

        .notice-body {{
            display: flex;
            flex-direction: column;
            gap: 2px;
            min-width: 0;
        }}

        /* Forms & Controls */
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
            transition: border-color 150ms var(--ease);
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

        .pages-stack {{
            display: flex;
            flex-direction: column;
            gap: 10px;
            width: 100%;
            min-width: 0;
        }}

        .pages-segments {{
            width: 100%;
            min-width: 0;
            display: grid;
            grid-template-columns: repeat(4, minmax(0, 1fr));
            gap: 4px;
            padding: 4px;
            background: var(--raised);
            border: 1px solid var(--border);
            border-radius: 10px;
        }}

        .pages-segments .segment-btn {{
            min-width: 0;
            padding: 0 4px;
            font-size: 12px;
        }}

        .pages-custom-row {{
            display: flex;
            align-items: center;
            justify-content: space-between;
            gap: 10px;
            padding: 6px 10px;
            border-radius: 8px;
            background: var(--raised);
            border: 1px solid var(--border);
        }}

        .stepper {{
            display: flex;
            align-items: center;
            gap: 4px;
            flex-shrink: 0;
        }}

        .stepper-btn {{
            width: 32px;
            height: 32px;
            border-radius: 6px;
            border: 1px solid var(--border-strong);
            background: var(--surface);
            color: var(--text);
            font-size: 16px;
            font-weight: 500;
            line-height: 1;
            display: inline-flex;
            align-items: center;
            justify-content: center;
            cursor: pointer;
        }}

        .input-num {{
            width: 52px;
            height: 32px;
            padding: 0 4px;
            text-align: center;
            font-size: 14px;
            font-variant-numeric: tabular-nums;
            border-radius: 6px;
            border: 1px solid var(--border-strong);
            background: var(--surface);
            color: var(--text);
            outline: none;
            flex-shrink: 0;
        }}

        .input-num:focus {{
            border-color: var(--accent);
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
            padding: 0 10px;
            border: 1px solid transparent;
            border-radius: 6px;
            background: transparent;
            color: var(--text-secondary);
            font-size: 12.5px;
            font-weight: 500;
            white-space: nowrap;
            cursor: pointer;
            display: inline-flex;
            align-items: center;
            justify-content: center;
            font-variant-numeric: tabular-nums;
            transition: background-color 140ms var(--ease), color 140ms var(--ease);
        }}

        .segment-btn.active {{
            background: var(--surface);
            color: var(--text);
            border-color: var(--border);
            box-shadow: var(--top-highlight);
        }}

        .actions-row {{
            display: flex;
            flex-wrap: wrap;
            gap: 8px;
            align-items: center;
        }}

        .btn {{
            height: 36px;
            padding: 0 14px;
            border-radius: 8px;
            border: 1px solid var(--border-strong);
            background: var(--raised);
            color: var(--text);
            font-size: 13px;
            font-weight: 500;
            white-space: nowrap;
            cursor: pointer;
            text-decoration: none;
            display: inline-flex;
            align-items: center;
            justify-content: center;
            gap: 6px;
            transition: background-color 140ms var(--ease), border-color 140ms var(--ease), transform 140ms var(--ease);
        }}

        .btn:active {{ transform: scale(0.98); }}
        .btn:disabled {{ opacity: 0.45; cursor: default; }}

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
            transition: opacity 140ms var(--ease), transform 140ms var(--ease);
        }}

        .btn-primary-compact {{
            height: 36px;
            width: auto;
            padding: 0 16px;
            font-size: 13px;
        }}

        .btn-primary:active {{ transform: scale(0.98); }}
        .btn-primary:disabled {{ opacity: 0.55; cursor: default; }}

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
            transition: background-color 140ms var(--ease), color 140ms var(--ease);
        }}

        .btn-ghost:hover {{ background: var(--raised); color: var(--text); }}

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
            transition: background-color 140ms var(--ease);
        }}

        .list-row:last-child {{ border-bottom: none; }}

        .list-row-clickable {{
            cursor: pointer;
            width: 100%;
            text-align: start;
            background: transparent;
            border-inline: none;
            border-top: none;
            color: inherit;
        }}

        .list-row-clickable:hover {{ background: var(--raised); }}

        .row-main {{
            display: flex;
            align-items: center;
            gap: 12px;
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
            transition: background-color 150ms var(--ease), border-color 150ms var(--ease);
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
            transition: transform 150ms var(--ease);
        }}

        .switch-track.on .switch-thumb {{
            transform: translateX(-16px);
        }}

        /* Telegram Channel Chat Stream */
        .chat-search-bar {{
            background: var(--tg-header);
            border: 1px solid var(--tg-bubble-border);
            border-radius: 12px;
            padding: 10px;
            display: flex;
            flex-direction: column;
            gap: 8px;
            animation: viewEnter 160ms var(--ease) both;
        }}

        .chat-feed {{
            display: flex;
            flex-direction: column;
            gap: 8px;
        }}

        .date-divider {{
            align-self: center;
            padding: 3px 12px;
            border-radius: 999px;
            background: var(--tg-pill-bg);
            color: #e8eef5;
            font-size: 12px;
            font-weight: 500;
            font-variant-numeric: tabular-nums;
            margin: 6px 0 2px;
            backdrop-filter: blur(6px);
        }}

        .tg-msg-row {{
            display: flex;
            align-items: flex-end;
            gap: 6px;
            width: 100%;
            max-width: 100%;
        }}

        .msg-bubble {{
            flex: 0 1 auto;
            width: fit-content;
            min-width: min(210px, 100%);
            max-width: min(88%, 540px);
            background: var(--tg-bubble);
            border: 1px solid var(--tg-bubble-border);
            border-radius: 14px;
            border-end-start-radius: 4px;
            overflow: hidden;
            box-shadow: 0 1px 2px rgba(0, 0, 0, 0.24);
            display: flex;
            flex-direction: column;
            transition: background-color 220ms var(--ease), border-color 220ms var(--ease);
        }}

        .msg-bubble.msg-highlight {{
            background: var(--tg-bubble-hl);
            border-color: var(--accent);
        }}

        .tg-side-btn {{
            width: 28px;
            height: 28px;
            border-radius: 50%;
            background: var(--tg-pill-bg);
            color: #e2eaf2;
            border: none;
            display: inline-flex;
            align-items: center;
            justify-content: center;
            text-decoration: none;
            cursor: pointer;
            flex-shrink: 0;
            margin-bottom: 2px;
            transition: transform 140ms var(--ease), opacity 140ms var(--ease);
        }}

        .tg-side-btn:active {{
            transform: scale(0.92);
        }}

        .tg-bubble-head {{
            padding: 8px 12px 4px;
            display: flex;
            flex-direction: column;
            gap: 4px;
        }}

        .tg-bubble-body {{
            padding: 8px 12px 6px;
            display: flex;
            flex-direction: column;
            gap: 6px;
        }}

        .tg-bubble-body.flush-top {{
            padding-top: 7px;
        }}

        .fwd-line {{
            font-size: 12.5px;
            color: var(--accent);
            font-weight: 500;
        }}

        .reply-rail-btn {{
            width: 100%;
            text-align: start;
            background: var(--tg-reply-bg);
            border: none;
            border-inline-start: 2.5px solid var(--accent);
            border-radius: 6px;
            padding: 5px 9px;
            display: flex;
            flex-direction: column;
            gap: 1px;
            cursor: pointer;
            transition: opacity 140ms var(--ease);
        }}

        .reply-rail-btn:hover {{
            opacity: 0.9;
        }}

        .reply-author {{
            font-size: 12px;
            font-weight: 500;
            color: var(--accent);
        }}

        .reply-text {{
            font-size: 12px;
            color: var(--text-secondary);
            white-space: nowrap;
            overflow: hidden;
            text-overflow: ellipsis;
        }}

        /* Full Telegram Rich Formatting inside Message Body */
        .post-body {{
            font-size: 14.5px;
            line-height: 1.62;
            word-break: break-word;
            color: var(--text);
        }}

        .post-body b, .post-body strong {{
            font-weight: 700;
            color: var(--text);
        }}

        .post-body i, .post-body em {{
            font-style: italic;
        }}

        .post-body u, .post-body ins {{
            text-decoration: underline;
            text-underline-offset: 3px;
        }}

        .post-body s, .post-body del, .post-body strike {{
            text-decoration: line-through;
            color: var(--text-secondary);
        }}

        .post-body blockquote {{
            margin: 6px 0;
            padding: 6px 10px;
            border-inline-start: 2.5px solid var(--accent);
            border-radius: 6px;
            background: var(--tg-reply-bg);
            color: var(--text-secondary);
            font-size: 13.5px;
            line-height: 1.55;
        }}

        .post-body .tg-spoiler,
        .post-body tg-spoiler {{
            display: inline-block;
            background: var(--raised);
            color: transparent;
            text-shadow: 0 0 7px var(--text-muted);
            filter: blur(4px);
            border-radius: 4px;
            padding: 0 4px;
            cursor: pointer;
            user-select: none;
            outline: none;
            transition: filter 180ms var(--ease), color 180ms var(--ease), text-shadow 180ms var(--ease), background-color 180ms var(--ease);
        }}

        .post-body .tg-spoiler:focus,
        .post-body .tg-spoiler:active,
        .post-body tg-spoiler:focus,
        .post-body tg-spoiler:active {{
            color: var(--text);
            text-shadow: none;
            filter: blur(0);
            background: var(--accent-soft);
            user-select: text;
        }}

        .post-body a {{
            color: var(--accent);
            text-decoration: none;
        }}

        .post-body a:hover {{
            text-decoration: underline;
        }}

        .post-body code {{
            background: rgba(0, 0, 0, 0.24);
            border: 1px solid var(--border);
            border-radius: 4px;
            padding: 1px 5px;
            font-family: ui-monospace, monospace;
            font-size: 13px;
            direction: ltr;
            unicode-bidi: isolate;
        }}

        .post-body pre {{
            background: rgba(0, 0, 0, 0.28);
            border: 1px solid var(--border);
            border-radius: 8px;
            padding: 9px 11px;
            margin: 6px 0;
            overflow-x: auto;
            font-family: ui-monospace, monospace;
            font-size: 12.5px;
            line-height: 1.5;
            direction: ltr;
            text-align: left;
        }}

        .post-body pre code {{
            background: transparent;
            border: none;
            padding: 0;
        }}

        .media-grid {{
            display: grid;
            grid-template-columns: repeat(2, 1fr);
            gap: 2px;
            width: 100%;
            background: var(--tg-bubble);
        }}

        .media-grid.single {{
            grid-template-columns: 1fr;
        }}

        .post-img {{
            width: 100%;
            height: 200px;
            object-fit: cover;
            display: block;
            background: var(--raised);
            cursor: pointer;
        }}

        .media-grid.single .post-img {{
            height: auto;
            max-height: 400px;
        }}

        .post-video {{
            width: 100%;
            max-height: 380px;
            display: block;
            background: #000000;
            outline: none;
        }}

        .post-audio {{
            width: 100%;
            height: 40px;
            outline: none;
        }}

        .tg-meta {{
            display: flex;
            align-items: center;
            justify-content: space-between;
            gap: 8px;
            padding-top: 2px;
            font-size: 11.5px;
            line-height: 1.2;
            color: var(--text-muted);
            font-variant-numeric: tabular-nums;
        }}

        .tg-meta-stamp {{
            display: inline-flex;
            align-items: center;
            gap: 6px;
            flex-wrap: wrap;
        }}

        .tg-views {{
            display: inline-flex;
            align-items: center;
            gap: 3px;
        }}

        .mini-link {{
            border: none;
            background: transparent;
            padding: 2px 4px;
            font-size: 11.5px;
            color: var(--text-muted);
            text-decoration: none;
            cursor: pointer;
            display: inline-flex;
            align-items: center;
            opacity: 0.72;
        }}

        .mini-link:hover {{ color: var(--text); opacity: 1; }}
        .mini-link.danger:hover {{ color: var(--negative); }}

        /* Floating Scroll-to-Bottom Button */
        .fab-scroll-bottom {{
            position: fixed;
            bottom: calc(16px + env(safe-area-inset-bottom, 0px));
            inset-inline-end: 14px;
            z-index: 65;
            width: 42px;
            height: 42px;
            border-radius: 50%;
            border: 1px solid var(--tg-bubble-border);
            background: var(--tg-header);
            color: var(--text);
            box-shadow: 0 4px 14px rgba(0, 0, 0, 0.38);
            display: flex;
            align-items: center;
            justify-content: center;
            cursor: pointer;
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
            padding: 12px 10px;
            display: flex;
            flex-direction: column;
            gap: 4px;
            min-width: 0;
        }}

        .stat-val {{
            font-size: 16px;
            font-weight: 500;
            line-height: 1.2;
            color: var(--text);
            font-variant-numeric: tabular-nums;
            white-space: nowrap;
            overflow: hidden;
            text-overflow: ellipsis;
        }}

        .stat-lbl {{
            font-size: 12px;
            color: var(--text-muted);
            white-space: nowrap;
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

        /* Bottom Tab Navigation (clean 56px) */
        .bottom-nav {{
            position: fixed;
            bottom: 0;
            left: 0;
            right: 0;
            z-index: 70;
            background: var(--chrome);
            border-top: 1px solid var(--border);
            padding-bottom: env(safe-area-inset-bottom, 0px);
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
            transition: background-color 140ms var(--ease), color 140ms var(--ease), border-color 140ms var(--ease);
        }}

        .nav-item.active {{
            color: var(--text);
            background: var(--raised);
            border-color: var(--border);
            box-shadow: var(--top-highlight);
        }}

        .nav-item.active svg {{ color: var(--accent); }}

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
            animation: fadeIn 160ms var(--ease) both;
        }}

        .modal-card {{
            width: 100%;
            max-width: 400px;
            max-height: 86vh;
            overflow-y: auto;
            background: var(--surface);
            border: 1px solid var(--border-strong);
            border-radius: 16px;
            padding: 20px;
            display: flex;
            flex-direction: column;
            gap: 16px;
            animation: viewEnter 180ms var(--ease) both;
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
            animation: fadeIn 160ms var(--ease) both;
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

        @keyframes drawerSlideLeft {{
            from {{ transform: translateX(-100%); }}
            to {{ transform: translateX(0); }}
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
