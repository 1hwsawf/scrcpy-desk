'use strict';

module.exports = String.raw`
    :root,
    [data-theme="dark"] {
      --fd-bg: #0a0a0a;
      --fd-surface: #111113;
      --fd-surface-2: #18181b;
      --fd-nav-bg: rgba(10, 10, 10, 0.8);
      --fd-border: rgba(255, 255, 255, 0.1);
      --fd-border-hover: rgba(255, 255, 255, 0.22);
      --fd-fg: #fafafa;
      --fd-fg-soft: #d4d4d8;
      --fd-muted: #a1a1aa;
      --fd-primary: #fafafa;
      --fd-primary-fg: #09090b;
      --fd-primary-hover: #e4e4e7;
      --fd-accent: #22d3ee;
      --fd-accent-soft: rgba(34, 211, 238, 0.11);
      --fd-accent-border: rgba(34, 211, 238, 0.28);
      --fd-hero-glow: radial-gradient(60% 45% at 50% 0%, rgba(34, 211, 238, 0.14), rgba(59, 130, 246, 0.05) 45%, transparent 75%);
      --fd-grid-line: rgba(255, 255, 255, 0.032);
      --fd-code-bg: #0e0e11;
      --fd-input-bg: #0d0d0f;
      --fd-kbd-bg: rgba(255, 255, 255, 0.06);
      --fd-ok-bg: rgba(16, 185, 129, 0.12);
      --fd-ok-border: rgba(52, 211, 153, 0.3);
      --fd-ok-fg: #6ee7b7;
      --fd-warn-bg: rgba(245, 158, 11, 0.12);
      --fd-warn-border: rgba(251, 191, 36, 0.3);
      --fd-warn-fg: #fcd34d;
      --fd-err-bg: rgba(239, 68, 68, 0.12);
      --fd-err-border: rgba(248, 113, 113, 0.3);
      --fd-err-fg: #fca5a5;
    }

    [data-theme="light"] {
      --fd-bg: #ffffff;
      --fd-surface: #fafafa;
      --fd-surface-2: #f4f4f5;
      --fd-nav-bg: rgba(255, 255, 255, 0.84);
      --fd-border: rgba(0, 0, 0, 0.09);
      --fd-border-hover: rgba(0, 0, 0, 0.22);
      --fd-fg: #09090b;
      --fd-fg-soft: #27272a;
      --fd-muted: #71717a;
      --fd-primary: #09090b;
      --fd-primary-fg: #fafafa;
      --fd-primary-hover: #27272a;
      --fd-accent: #0891b2;
      --fd-accent-soft: rgba(8, 145, 178, 0.09);
      --fd-accent-border: rgba(8, 145, 178, 0.26);
      --fd-hero-glow: radial-gradient(60% 45% at 50% 0%, rgba(34, 211, 238, 0.12), rgba(59, 130, 246, 0.04) 45%, transparent 75%);
      --fd-grid-line: rgba(0, 0, 0, 0.032);
      --fd-code-bg: #f8fafc;
      --fd-input-bg: #ffffff;
      --fd-kbd-bg: rgba(0, 0, 0, 0.05);
      --fd-ok-bg: #ecfdf5;
      --fd-ok-border: #a7f3d0;
      --fd-ok-fg: #047857;
      --fd-warn-bg: #fffbeb;
      --fd-warn-border: #fde68a;
      --fd-warn-fg: #b45309;
      --fd-err-bg: #fef2f2;
      --fd-err-border: #fecaca;
      --fd-err-fg: #b91c1c;
    }

    * { box-sizing: border-box; }
    html, body {
      margin: 0;
      padding: 0;
      min-height: 100%;
      background-color: var(--fd-bg);
      color: var(--fd-fg);
      font-family: -apple-system, BlinkMacSystemFont, "Inter", "Segoe UI", "PingFang SC", "Microsoft YaHei", sans-serif;
      line-height: 1.65;
      -webkit-font-smoothing: antialiased;
      transition: background-color 0.18s ease, color 0.18s ease;
    }

    body {
      background-image:
        var(--fd-hero-glow),
        linear-gradient(var(--fd-grid-line) 1px, transparent 1px),
        linear-gradient(90deg, var(--fd-grid-line) 1px, transparent 1px);
      background-size: 100% 520px, 48px 48px, 48px 48px;
      background-repeat: no-repeat, repeat, repeat;
    }

    a { color: inherit; text-decoration: none; }

    code {
      font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
      font-size: 0.85em;
      background: var(--fd-surface-2);
      border: 1px solid var(--fd-border);
      padding: 1px 6px;
      border-radius: 5px;
      color: var(--fd-fg-soft);
    }

    .container { max-width: 1120px; margin: 0 auto; padding: 0 24px; }

    /* Fumadocs Top Nav */
    .nav {
      position: sticky;
      top: 0;
      z-index: 50;
      background: var(--fd-nav-bg);
      backdrop-filter: blur(12px);
      -webkit-backdrop-filter: blur(12px);
      border-bottom: 1px solid var(--fd-border);
    }
    .nav-inner {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 16px;
      min-height: 56px;
      flex-wrap: wrap;
    }
    .nav-left {
      display: flex;
      align-items: center;
      gap: 24px;
      flex-wrap: wrap;
    }
    .brand {
      display: inline-flex;
      align-items: center;
      gap: 9px;
      font-weight: 600;
      font-size: 15px;
      letter-spacing: -0.02em;
    }
    .brand-mark {
      width: 24px;
      height: 24px;
      border-radius: 6px;
      background: linear-gradient(135deg, #06b6d4, #22d3ee);
      color: #09090b;
      display: inline-flex;
      align-items: center;
      justify-content: center;
      font-weight: 800;
      font-size: 12px;
      flex-shrink: 0;
    }
    .nav-links {
      display: flex;
      align-items: center;
      gap: 4px;
      font-size: 13.5px;
      color: var(--fd-muted);
      flex-wrap: wrap;
    }
    .nav-links a {
      padding: 5px 10px;
      border-radius: 7px;
      transition: color 0.14s ease, background-color 0.14s ease;
    }
    .nav-links a:hover, .nav-links a.active {
      color: var(--fd-fg);
      background: var(--fd-surface-2);
    }
    .nav-right {
      display: flex;
      align-items: center;
      gap: 8px;
    }

    /* Search trigger button (Ctrl K) */
    .search-trigger {
      display: inline-flex;
      align-items: center;
      gap: 10px;
      height: 32px;
      padding: 0 10px 0 12px;
      border-radius: 999px;
      border: 1px solid var(--fd-border);
      background: var(--fd-surface);
      color: var(--fd-muted);
      font-size: 12.5px;
      cursor: pointer;
      transition: border-color 0.14s ease, color 0.14s ease;
    }
    .search-trigger:hover {
      border-color: var(--fd-border-hover);
      color: var(--fd-fg);
    }
    .kbd {
      display: inline-flex;
      align-items: center;
      padding: 1px 6px;
      border-radius: 5px;
      border: 1px solid var(--fd-border);
      background: var(--fd-kbd-bg);
      font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
      font-size: 11px;
      color: var(--fd-muted);
    }

    .icon-btn {
      width: 32px;
      height: 32px;
      border-radius: 8px;
      border: 1px solid var(--fd-border);
      background: transparent;
      color: var(--fd-muted);
      display: inline-flex;
      align-items: center;
      justify-content: center;
      cursor: pointer;
      transition: color 0.14s ease, background-color 0.14s ease, border-color 0.14s ease;
    }
    .icon-btn:hover {
      color: var(--fd-fg);
      background: var(--fd-surface-2);
      border-color: var(--fd-border-hover);
    }
    [data-theme="dark"] .icon-moon { display: none; }
    [data-theme="light"] .icon-sun { display: none; }

    .inline-form { display: inline; margin: 0; }

    /* Main & Typography */
    main { padding: 36px 0 80px; }
    h1 {
      font-size: clamp(28px, 4vw, 38px);
      line-height: 1.18;
      margin: 0 0 12px;
      letter-spacing: -0.03em;
      font-weight: 700;
    }
    h2 {
      font-size: 22px;
      margin: 44px 0 14px;
      letter-spacing: -0.025em;
      font-weight: 600;
    }
    h3 { font-size: 15.5px; margin: 0 0 6px; font-weight: 600; letter-spacing: -0.01em; }
    .muted { color: var(--fd-muted); font-size: 13.5px; }
    .mono {
      font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
      font-size: 12px;
      word-break: break-all;
    }

    /* Hero (docs.sanaei.dev / Fumadocs style) */
    .fd-hero {
      text-align: center;
      padding: 44px 0 36px;
      max-width: 780px;
      margin: 0 auto;
    }
    .fd-hero-logo {
      width: 54px;
      height: 54px;
      border-radius: 14px;
      margin: 0 auto 20px;
      background: linear-gradient(135deg, #06b6d4, #22d3ee);
      color: #09090b;
      display: flex;
      align-items: center;
      justify-content: center;
      font-size: 26px;
      font-weight: 800;
      box-shadow: 0 8px 32px rgba(34, 211, 238, 0.25);
    }
    .fd-hero-title {
      font-size: clamp(38px, 6vw, 56px);
      line-height: 1.08;
      letter-spacing: -0.04em;
      font-weight: 800;
      margin: 0 0 14px;
    }
    .fd-hero-lead {
      font-size: 17px;
      color: var(--fd-muted);
      max-width: 600px;
      margin: 0 auto 26px;
      line-height: 1.6;
    }

    /* Terminal install / API copy pill */
    .cmd-bar {
      display: inline-flex;
      align-items: center;
      gap: 10px;
      max-width: 100%;
      margin: 22px auto 0;
      padding: 8px 10px 8px 14px;
      border-radius: 10px;
      border: 1px solid var(--fd-border);
      background: var(--fd-surface);
      font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
      font-size: 12.5px;
      color: var(--fd-fg-soft);
    }
    .cmd-prefix { color: var(--fd-accent); user-select: none; font-weight: 700; }
    .cmd-text {
      overflow-x: auto;
      white-space: nowrap;
      scrollbar-width: none;
    }
    .cmd-text::-webkit-scrollbar { display: none; }
    .copy-btn {
      flex-shrink: 0;
      padding: 4px 9px;
      border-radius: 6px;
      border: 1px solid var(--fd-border);
      background: var(--fd-surface-2);
      color: var(--fd-muted);
      font-size: 11.5px;
      cursor: pointer;
      transition: all 0.14s ease;
    }
    .copy-btn:hover { color: var(--fd-fg); border-color: var(--fd-border-hover); }

    /* Stat pills row (like stars / forks / latest on docs.sanaei.dev) */
    .stat-pills {
      display: flex;
      justify-content: center;
      flex-wrap: wrap;
      gap: 10px;
      margin-top: 22px;
    }
    .stat-pill {
      display: inline-flex;
      align-items: center;
      gap: 7px;
      padding: 5px 12px;
      border-radius: 999px;
      border: 1px solid var(--fd-border);
      background: var(--fd-surface);
      font-size: 12.5px;
      color: var(--fd-muted);
    }
    .stat-pill strong {
      color: var(--fd-fg);
      font-weight: 600;
      font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    }
    .stat-dot {
      width: 6px;
      height: 6px;
      border-radius: 50%;
      background: var(--fd-accent);
    }

    /* Section Header */
    .section-head {
      text-align: center;
      max-width: 640px;
      margin: 56px auto 28px;
    }
    .section-head h2 {
      margin: 0 0 8px;
      font-size: clamp(22px, 3vw, 28px);
      letter-spacing: -0.03em;
    }
    .section-head p {
      margin: 0;
      color: var(--fd-muted);
      font-size: 14.5px;
    }

    /* Buttons */
    .actions {
      display: flex;
      gap: 10px;
      flex-wrap: wrap;
      align-items: center;
    }
    .actions-center { justify-content: center; }

    .btn {
      display: inline-flex;
      align-items: center;
      justify-content: center;
      gap: 7px;
      padding: 9px 18px;
      border-radius: 999px;
      font-size: 13.5px;
      font-weight: 500;
      border: 1px solid var(--fd-border);
      background: var(--fd-surface);
      color: var(--fd-fg);
      cursor: pointer;
      transition: all 0.14s ease;
    }
    .btn:hover {
      background: var(--fd-surface-2);
      border-color: var(--fd-border-hover);
    }
    .btn-primary {
      background: var(--fd-primary);
      color: var(--fd-primary-fg);
      border-color: var(--fd-primary);
      font-weight: 600;
    }
    .btn-primary:hover {
      background: var(--fd-primary-hover);
      border-color: var(--fd-primary-hover);
    }
    .btn-sm { padding: 6px 13px; font-size: 12.5px; }
    .btn-danger {
      color: var(--fd-err-fg);
      border-color: var(--fd-err-border);
      background: var(--fd-err-bg);
      padding: 5px 11px;
      font-size: 12px;
      border-radius: 7px;
    }
    .btn-danger:hover { opacity: 0.88; }
    .link-btn {
      background: none;
      border: none;
      color: var(--fd-muted);
      cursor: pointer;
      font-size: 13px;
      padding: 5px 9px;
      border-radius: 7px;
    }
    .link-btn:hover { color: var(--fd-fg); background: var(--fd-surface-2); }

    /* Grids & Fumadocs Hairline Cards */
    .grid { display: grid; gap: 14px; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); }
    .grid-2 { display: grid; gap: 16px; grid-template-columns: repeat(auto-fit, minmax(310px, 1fr)); }
    .grid-3 { display: grid; gap: 14px; grid-template-columns: repeat(3, minmax(0, 1fr)); }
    @media (max-width: 860px) {
      .grid-3 { grid-template-columns: repeat(2, minmax(0, 1fr)); }
    }
    @media (max-width: 580px) {
      .grid-3 { grid-template-columns: 1fr; }
      .search-trigger span.search-label { display: none; }
    }

    .card {
      background: var(--fd-surface);
      border: 1px solid var(--fd-border);
      border-radius: 12px;
      padding: 20px;
      transition: border-color 0.15s ease, background-color 0.15s ease;
    }
    .card-hover:hover {
      border-color: var(--fd-border-hover);
      background: var(--fd-surface-2);
    }
    .fd-icon-box {
      width: 34px;
      height: 34px;
      border-radius: 8px;
      border: 1px solid var(--fd-border);
      background: var(--fd-surface-2);
      color: var(--fd-accent);
      display: inline-flex;
      align-items: center;
      justify-content: center;
      margin-bottom: 12px;
    }

    .list { display: flex; flex-direction: column; gap: 12px; }
    .row {
      display: flex;
      align-items: flex-start;
      justify-content: space-between;
      gap: 16px;
      flex-wrap: wrap;
    }
    .meta {
      display: flex;
      gap: 14px;
      flex-wrap: wrap;
      font-size: 12px;
      color: var(--fd-muted);
      margin-top: 8px;
    }
    .badge {
      display: inline-flex;
      align-items: center;
      padding: 2px 9px;
      border-radius: 999px;
      font-size: 11px;
      background: var(--fd-surface-2);
      border: 1px solid var(--fd-border);
      color: var(--fd-fg-soft);
    }
    .badge-accent {
      background: var(--fd-accent-soft);
      border-color: var(--fd-accent-border);
      color: var(--fd-accent);
    }

    /* Code block with Fumadocs header */
    .code-card {
      border: 1px solid var(--fd-border);
      border-radius: 12px;
      overflow: hidden;
      background: var(--fd-code-bg);
      margin-top: 14px;
    }
    .code-card-head {
      display: flex;
      align-items: center;
      justify-content: space-between;
      padding: 8px 14px;
      border-bottom: 1px solid var(--fd-border);
      background: var(--fd-surface);
      font-size: 12px;
      color: var(--fd-muted);
      font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    }
    .code-card pre {
      margin: 0;
      border: none;
      border-radius: 0;
      background: transparent;
    }

    /* Forms */
    label { display: block; font-size: 13px; color: var(--fd-fg-soft); margin: 13px 0 6px; font-weight: 500; }
    input[type="text"], input[type="password"], select, textarea {
      width: 100%;
      padding: 9px 12px;
      border-radius: 8px;
      border: 1px solid var(--fd-border);
      background: var(--fd-input-bg);
      color: var(--fd-fg);
      font-size: 13.5px;
      font-family: inherit;
      outline: none;
      transition: border-color 0.14s ease;
    }
    input[type="text"]:focus, input[type="password"]:focus, select:focus, textarea:focus {
      border-color: var(--fd-accent);
    }
    input[type="file"] {
      width: 100%;
      padding: 15px;
      border: 1px dashed var(--fd-border-hover);
      border-radius: 9px;
      background: var(--fd-surface-2);
      color: var(--fd-fg-soft);
      font-size: 13px;
      cursor: pointer;
    }
    textarea { min-height: 92px; resize: vertical; }

    /* Flash Messages */
    .flash {
      padding: 11px 15px;
      border-radius: 9px;
      margin-bottom: 18px;
      font-size: 13.5px;
      border: 1px solid transparent;
      word-break: break-all;
    }
    .flash-ok { background: var(--fd-ok-bg); border-color: var(--fd-ok-border); color: var(--fd-ok-fg); }
    .flash-warn { background: var(--fd-warn-bg); border-color: var(--fd-warn-border); color: var(--fd-warn-fg); }
    .flash-error { background: var(--fd-err-bg); border-color: var(--fd-err-border); color: var(--fd-err-fg); }

    /* Tables & Pre */
    .table-wrap { overflow-x: auto; }
    table { width: 100%; border-collapse: collapse; font-size: 13px; }
    th, td {
      text-align: left;
      padding: 11px 10px;
      border-bottom: 1px solid var(--fd-border);
      vertical-align: middle;
    }
    th { color: var(--fd-muted); font-weight: 500; font-size: 12px; }
    tbody tr:hover { background: var(--fd-surface-2); }

    pre {
      background: var(--fd-code-bg);
      border: 1px solid var(--fd-border);
      border-radius: 9px;
      padding: 14px 16px;
      overflow-x: auto;
      font-size: 12px;
      color: var(--fd-fg-soft);
      margin: 14px 0 0;
    }

    details summary { list-style: none; }
    details summary::-webkit-details-marker { display: none; }

    /* Ctrl+K Quick Search Modal */
    .cmdk-backdrop {
      position: fixed;
      inset: 0;
      z-index: 100;
      background: rgba(0, 0, 0, 0.55);
      backdrop-filter: blur(4px);
      display: none;
      align-items: flex-start;
      justify-content: center;
      padding: 12vh 16px 16px;
    }
    .cmdk-backdrop.open { display: flex; }
    .cmdk-dialog {
      width: 100%;
      max-width: 520px;
      background: var(--fd-surface);
      border: 1px solid var(--fd-border-hover);
      border-radius: 14px;
      overflow: hidden;
      box-shadow: 0 24px 64px rgba(0, 0, 0, 0.45);
    }
    .cmdk-head {
      display: flex;
      align-items: center;
      gap: 10px;
      padding: 12px 14px;
      border-bottom: 1px solid var(--fd-border);
    }
    .cmdk-head input {
      border: none;
      background: transparent;
      padding: 4px 0;
      font-size: 14px;
    }
    .cmdk-list { padding: 8px; display: flex; flex-direction: column; gap: 2px; }
    .cmdk-item {
      display: flex;
      align-items: center;
      justify-content: space-between;
      padding: 9px 12px;
      border-radius: 8px;
      font-size: 13.5px;
      color: var(--fd-fg-soft);
    }
    .cmdk-item:hover { background: var(--fd-surface-2); color: var(--fd-fg); }

    /* Footer */
    .footer {
      border-top: 1px solid var(--fd-border);
      padding: 26px 0 40px;
      font-size: 12.5px;
      color: var(--fd-muted);
    }
    .footer-links {
      display: flex;
      gap: 16px;
      flex-wrap: wrap;
    }
    .footer-links a:hover { color: var(--fd-fg); }
  `;
