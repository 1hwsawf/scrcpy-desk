'use strict';

module.exports = String.raw`
    :root,
    [data-theme="light"] {
      color-scheme: light;
      --bg: #ffffff;
      --surface: #fafafa;
      --surface-2: #f4f4f5;
      --nav-bg: rgba(255, 255, 255, 0.86);
      --border: #e4e4e7;
      --border-strong: #d4d4d8;
      --fg: #09090b;
      --fg-soft: #27272a;
      --muted: #71717a;
      --primary: #09090b;
      --primary-fg: #fafafa;
      --primary-hover: #27272a;
      --accent: #0891b2;
      --accent-soft: rgba(8, 145, 178, 0.08);
      --accent-border: rgba(8, 145, 178, 0.28);
      --focus-ring: #0891b2;
      --code-bg: #f8fafc;
      --input-bg: #ffffff;
      --ok-bg: #ecfdf5;
      --ok-border: #a7f3d0;
      --ok-fg: #047857;
      --warn-bg: #fffbeb;
      --warn-border: #fde68a;
      --warn-fg: #b45309;
      --err-bg: #fef2f2;
      --err-border: #fecaca;
      --err-fg: #b91c1c;
    }

    [data-theme="dark"] {
      color-scheme: dark;
      --bg: #0a0a0b;
      --surface: #111113;
      --surface-2: #18181b;
      --nav-bg: rgba(10, 10, 11, 0.84);
      --border: rgba(255, 255, 255, 0.1);
      --border-strong: rgba(255, 255, 255, 0.22);
      --fg: #fafafa;
      --fg-soft: #d4d4d8;
      --muted: #a1a1aa;
      --primary: #fafafa;
      --primary-fg: #09090b;
      --primary-hover: #e4e4e7;
      --accent: #22d3ee;
      --accent-soft: rgba(34, 211, 238, 0.12);
      --accent-border: rgba(34, 211, 238, 0.3);
      --focus-ring: #22d3ee;
      --code-bg: #0f1014;
      --input-bg: #0d0d10;
      --ok-bg: rgba(16, 185, 129, 0.14);
      --ok-border: rgba(52, 211, 153, 0.34);
      --ok-fg: #6ee7b7;
      --warn-bg: rgba(245, 158, 11, 0.14);
      --warn-border: rgba(251, 191, 36, 0.34);
      --warn-fg: #fcd34d;
      --err-bg: rgba(239, 68, 68, 0.14);
      --err-border: rgba(248, 113, 113, 0.34);
      --err-fg: #fca5a5;
    }

    *, *::before, *::after { box-sizing: border-box; }

    html {
      scroll-padding-top: 76px;
      -webkit-tap-highlight-color: transparent;
    }

    @media (pointer: fine) {
      html { overscroll-behavior: none; }
    }

    body {
      margin: 0;
      min-height: 100dvh;
      display: flex;
      flex-direction: column;
      background-color: var(--bg);
      color: var(--fg);
      font-family: -apple-system, BlinkMacSystemFont, "Inter", "Segoe UI", "PingFang SC", "Microsoft YaHei", sans-serif;
      font-size: 15px;
      line-height: 1.65;
      overflow-x: clip;
      -webkit-font-smoothing: antialiased;
      transition: background-color 0.16s ease, color 0.16s ease;
    }

    /* Skip link for keyboard & screen-reader accessibility */
    .skip-link {
      position: absolute;
      top: -48px;
      left: 16px;
      z-index: 200;
      padding: 8px 14px;
      border-radius: 8px;
      background: var(--primary);
      color: var(--primary-fg);
      font-size: 13px;
      font-weight: 600;
      transition: top 0.15s ease;
    }
    .skip-link:focus-visible { top: 12px; }

    /* Focus-visible discipline */
    a:focus-visible,
    button:focus-visible,
    input:focus-visible,
    select:focus-visible,
    textarea:focus-visible,
    summary:focus-visible,
    [tabindex]:focus-visible {
      outline: 2px solid var(--focus-ring);
      outline-offset: 2px;
    }

    a { color: inherit; text-decoration: none; touch-action: manipulation; }
    button, input, select, textarea { font: inherit; touch-action: manipulation; }

    h1, h2, h3 {
      scroll-margin-top: 76px;
      text-wrap: balance;
      letter-spacing: -0.025em;
    }
    h1 { font-size: clamp(28px, 4.2vw, 38px); line-height: 1.18; margin: 0 0 10px; font-weight: 700; }
    h2 { font-size: 20px; line-height: 1.3; margin: 36px 0 14px; font-weight: 600; }
    h3 { font-size: 15.5px; line-height: 1.4; margin: 0 0 6px; font-weight: 600; }
    p { text-wrap: pretty; }

    code {
      font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
      font-size: 0.86em;
      background: var(--surface-2);
      border: 1px solid var(--border);
      padding: 1px 6px;
      border-radius: 5px;
      color: var(--fg-soft);
    }

    .tabular { font-variant-numeric: tabular-nums; }
    .muted { color: var(--muted); font-size: 13.5px; }
    .mono {
      font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
      font-size: 12px;
      overflow-wrap: anywhere;
    }

    .container {
      width: 100%;
      max-width: 1040px;
      margin: 0 auto;
      padding-left: max(20px, env(safe-area-inset-left));
      padding-right: max(20px, env(safe-area-inset-right));
    }

    /* Sticky Minimal Top Navigation */
    .nav {
      position: sticky;
      top: 0;
      z-index: 40;
      background: var(--nav-bg);
      backdrop-filter: blur(12px);
      -webkit-backdrop-filter: blur(12px);
      border-bottom: 1px solid var(--border);
      padding-top: env(safe-area-inset-top);
    }
    .nav-inner {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 16px;
      min-height: 58px;
      flex-wrap: wrap;
      padding-top: 6px;
      padding-bottom: 6px;
    }
    .nav-left {
      display: flex;
      align-items: center;
      gap: 20px;
      flex-wrap: wrap;
      min-width: 0;
    }
    .brand {
      display: inline-flex;
      align-items: center;
      gap: 9px;
      font-weight: 700;
      font-size: 15px;
      letter-spacing: -0.02em;
    }
    .brand-mark {
      width: 24px;
      height: 24px;
      border-radius: 6px;
      background: var(--primary);
      color: var(--primary-fg);
      display: inline-flex;
      align-items: center;
      justify-content: center;
      font-size: 12px;
      font-weight: 800;
      flex-shrink: 0;
    }
    .nav-links {
      display: flex;
      align-items: center;
      gap: 4px;
      font-size: 13.5px;
      color: var(--muted);
      flex-wrap: wrap;
    }
    .nav-links a {
      padding: 6px 10px;
      border-radius: 7px;
      transition: color 0.14s ease, background-color 0.14s ease;
    }
    .nav-links a:hover,
    .nav-links a[aria-current="page"] {
      color: var(--fg);
      background: var(--surface-2);
    }
    .nav-right {
      display: flex;
      align-items: center;
      gap: 8px;
      flex-wrap: wrap;
    }

    .search-trigger {
      display: inline-flex;
      align-items: center;
      gap: 8px;
      height: 34px;
      padding: 0 10px 0 12px;
      border-radius: 999px;
      border: 1px solid var(--border);
      background: var(--surface);
      color: var(--muted);
      font-size: 12.5px;
      cursor: pointer;
      transition: border-color 0.14s ease, color 0.14s ease, background-color 0.14s ease;
    }
    .search-trigger:hover {
      border-color: var(--border-strong);
      color: var(--fg);
      background: var(--surface-2);
    }
    .kbd {
      display: inline-flex;
      align-items: center;
      padding: 1px 6px;
      border-radius: 5px;
      border: 1px solid var(--border);
      background: var(--bg);
      font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
      font-size: 11px;
      color: var(--muted);
    }

    .icon-btn {
      width: 34px;
      height: 34px;
      border-radius: 8px;
      border: 1px solid var(--border);
      background: var(--bg);
      color: var(--muted);
      display: inline-flex;
      align-items: center;
      justify-content: center;
      cursor: pointer;
      transition: color 0.14s ease, background-color 0.14s ease, border-color 0.14s ease;
    }
    .icon-btn:hover {
      color: var(--fg);
      background: var(--surface-2);
      border-color: var(--border-strong);
    }
    [data-theme="dark"] .icon-moon { display: none; }
    [data-theme="light"] .icon-sun { display: none; }

    /* Main */
    main {
      flex: 1;
      padding-top: 32px;
      padding-bottom: 72px;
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
      min-height: 36px;
      padding: 7px 15px;
      border-radius: 8px;
      font-size: 13.5px;
      font-weight: 500;
      border: 1px solid var(--border);
      background: var(--bg);
      color: var(--fg);
      cursor: pointer;
      transition: background-color 0.14s ease, border-color 0.14s ease, color 0.14s ease, opacity 0.14s ease;
    }
    .btn:hover {
      background: var(--surface-2);
      border-color: var(--border-strong);
    }
    .btn:disabled { opacity: 0.6; cursor: wait; }
    .btn-primary {
      background: var(--primary);
      color: var(--primary-fg);
      border-color: var(--primary);
      font-weight: 600;
    }
    .btn-primary:hover {
      background: var(--primary-hover);
      border-color: var(--primary-hover);
    }
    .btn-sm { min-height: 30px; padding: 4px 11px; font-size: 12.5px; }
    .btn-danger {
      color: var(--err-fg);
      border-color: var(--err-border);
      background: var(--err-bg);
    }
    .btn-danger:hover { border-color: var(--err-fg); }
    .btn-ghost {
      border-color: transparent;
      background: transparent;
      color: var(--muted);
    }
    .btn-ghost:hover {
      color: var(--fg);
      background: var(--surface-2);
      border-color: transparent;
    }

    /* Layout Primitives */
    .grid-2 { display: grid; gap: 16px; grid-template-columns: repeat(auto-fit, minmax(300px, 1fr)); }
    .grid-3 { display: grid; gap: 14px; grid-template-columns: repeat(3, minmax(0, 1fr)); }
    .list { display: flex; flex-direction: column; gap: 12px; }
    .row {
      display: flex;
      align-items: flex-start;
      justify-content: space-between;
      gap: 16px;
      flex-wrap: wrap;
    }
    .grow { flex: 1; min-width: 0; }

    @media (max-width: 860px) {
      .grid-3 { grid-template-columns: repeat(2, minmax(0, 1fr)); }
    }
    @media (max-width: 600px) {
      .grid-3 { grid-template-columns: 1fr; }
      .search-label { display: none; }
    }

    /* Cards */
    .card {
      background: var(--surface);
      border: 1px solid var(--border);
      border-radius: 12px;
      padding: 20px;
      transition: border-color 0.14s ease, background-color 0.14s ease;
    }
    .card-hover:hover { border-color: var(--border-strong); }

    .badge {
      display: inline-flex;
      align-items: center;
      padding: 2px 9px;
      border-radius: 999px;
      font-size: 11.5px;
      font-weight: 500;
      background: var(--surface-2);
      border: 1px solid var(--border);
      color: var(--fg-soft);
      white-space: nowrap;
    }
    .badge-accent {
      background: var(--accent-soft);
      border-color: var(--accent-border);
      color: var(--accent);
    }

    .meta {
      display: flex;
      gap: 14px;
      flex-wrap: wrap;
      font-size: 12.5px;
      color: var(--muted);
      margin-top: 8px;
      font-variant-numeric: tabular-nums;
    }

    /* Tabs (URL-synced) */
    .tabs {
      display: flex;
      gap: 6px;
      flex-wrap: wrap;
      border-bottom: 1px solid var(--border);
      padding-bottom: 10px;
      margin: 20px 0 22px;
    }
    .tab {
      display: inline-flex;
      align-items: center;
      gap: 6px;
      padding: 6px 12px;
      border-radius: 7px;
      font-size: 13.5px;
      color: var(--muted);
      border: 1px solid transparent;
      transition: color 0.14s ease, background-color 0.14s ease, border-color 0.14s ease;
    }
    .tab:hover { color: var(--fg); background: var(--surface-2); }
    .tab[aria-current="page"] {
      color: var(--fg);
      font-weight: 600;
      background: var(--surface-2);
      border-color: var(--border);
    }

    /* Forms */
    .field { margin-top: 14px; }
    .field:first-child { margin-top: 0; }
    label {
      display: block;
      font-size: 13px;
      font-weight: 500;
      color: var(--fg-soft);
      margin-bottom: 6px;
    }
    .field-hint { font-size: 12px; color: var(--muted); margin-top: 5px; }

    input[type="text"],
    input[type="password"],
    input[type="search"],
    select,
    textarea {
      width: 100%;
      padding: 9px 12px;
      border-radius: 8px;
      border: 1px solid var(--border);
      background-color: var(--input-bg);
      color: var(--fg);
      font-size: 14px;
      transition: border-color 0.14s ease;
    }
    select option {
      background-color: var(--input-bg);
      color: var(--fg);
    }
    input[type="file"] {
      width: 100%;
      padding: 14px;
      border: 1px dashed var(--border-strong);
      border-radius: 8px;
      background: var(--bg);
      color: var(--fg-soft);
      font-size: 13px;
      cursor: pointer;
    }
    textarea { min-height: 92px; resize: vertical; }

    .checkbox-label {
      display: inline-flex;
      align-items: center;
      gap: 8px;
      cursor: pointer;
      font-weight: 400;
      margin: 0;
      color: var(--fg-soft);
    }
    .checkbox-label input[type="checkbox"] {
      width: 16px;
      height: 16px;
      margin: 0;
      accent-color: var(--accent);
    }

    /* Code blocks */
    .code-card {
      border: 1px solid var(--border);
      border-radius: 10px;
      overflow: hidden;
      background: var(--code-bg);
      margin-top: 12px;
    }
    .code-card-head {
      display: flex;
      align-items: center;
      justify-content: space-between;
      padding: 7px 12px;
      border-bottom: 1px solid var(--border);
      background: var(--surface);
      font-size: 12px;
      color: var(--muted);
      font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    }
    pre {
      margin: 0;
      padding: 13px 14px;
      overflow-x: auto;
      font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
      font-size: 12.5px;
      line-height: 1.6;
      color: var(--fg-soft);
    }

    /* Tables */
    .table-wrap { overflow-x: auto; }
    table {
      width: 100%;
      border-collapse: collapse;
      font-size: 13.5px;
      font-variant-numeric: tabular-nums;
    }
    th, td {
      text-align: left;
      padding: 11px 10px;
      border-bottom: 1px solid var(--border);
      vertical-align: middle;
    }
    th { color: var(--muted); font-weight: 500; font-size: 12px; }
    tbody tr:hover { background: var(--surface-2); }

    /* Alerts & Live Region */
    .flash-stack { display: flex; flex-direction: column; gap: 10px; margin-bottom: 20px; }
    .flash {
      padding: 11px 14px;
      border-radius: 9px;
      font-size: 13.5px;
      border: 1px solid transparent;
      overflow-wrap: anywhere;
    }
    .flash-ok { background: var(--ok-bg); border-color: var(--ok-border); color: var(--ok-fg); }
    .flash-warn { background: var(--warn-bg); border-color: var(--warn-border); color: var(--warn-fg); }
    .flash-error { background: var(--err-bg); border-color: var(--err-border); color: var(--err-fg); }

    /* Empty state */
    .empty-state {
      text-align: center;
      padding: 40px 20px;
      border: 1px dashed var(--border-strong);
      border-radius: 12px;
      color: var(--muted);
    }
    .empty-state p { margin: 0 0 14px; }

    /* Native Dialogs (Confirm & Ctrl+K Search) */
    dialog {
      width: min(460px, calc(100vw - 32px));
      padding: 0;
      border: 1px solid var(--border-strong);
      border-radius: 14px;
      background: var(--bg);
      color: var(--fg);
      box-shadow: 0 24px 64px rgba(0, 0, 0, 0.28);
      overscroll-behavior: contain;
    }
    dialog::backdrop {
      background: rgba(0, 0, 0, 0.48);
      backdrop-filter: blur(4px);
    }
    .dialog-body { padding: 20px 22px; }
    .dialog-foot {
      display: flex;
      justify-content: flex-end;
      gap: 10px;
      padding: 14px 22px;
      border-top: 1px solid var(--border);
      background: var(--surface);
    }

    .cmdk-head {
      display: flex;
      align-items: center;
      gap: 10px;
      padding: 12px 16px;
      border-bottom: 1px solid var(--border);
    }
    .cmdk-head input {
      border: none;
      background: transparent;
      padding: 4px 0;
    }
    .cmdk-list { padding: 8px; display: flex; flex-direction: column; gap: 2px; }
    .cmdk-item {
      display: flex;
      align-items: center;
      justify-content: space-between;
      padding: 9px 12px;
      border-radius: 8px;
      font-size: 13.5px;
      color: var(--fg-soft);
      transition: background-color 0.12s ease, color 0.12s ease;
    }
    .cmdk-item:hover { background: var(--surface-2); color: var(--fg); }

    /* Hero helpers */
    .hero {
      text-align: center;
      max-width: 720px;
      margin: 0 auto;
      padding: 36px 0 28px;
    }
    .hero-title {
      font-size: clamp(36px, 6vw, 52px);
      line-height: 1.08;
      letter-spacing: -0.035em;
      font-weight: 800;
      margin: 0 0 14px;
    }
    .hero-lead {
      font-size: 16.5px;
      color: var(--muted);
      margin: 0 auto 24px;
      max-width: 580px;
    }
    .cmd-pill {
      display: inline-flex;
      align-items: center;
      gap: 10px;
      max-width: 100%;
      margin-top: 20px;
      padding: 6px 8px 6px 14px;
      border-radius: 9px;
      border: 1px solid var(--border);
      background: var(--surface);
      font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
      font-size: 12.5px;
      color: var(--fg-soft);
    }
    .cmd-pill-text {
      overflow-x: auto;
      white-space: nowrap;
      scrollbar-width: none;
    }
    .cmd-pill-text::-webkit-scrollbar { display: none; }
    .stat-row {
      display: flex;
      justify-content: center;
      flex-wrap: wrap;
      gap: 10px;
      margin-top: 20px;
    }
    .stat-pill {
      display: inline-flex;
      align-items: center;
      gap: 7px;
      padding: 5px 12px;
      border-radius: 999px;
      border: 1px solid var(--border);
      background: var(--surface);
      font-size: 12.5px;
      color: var(--muted);
      font-variant-numeric: tabular-nums;
    }
    .stat-pill strong { color: var(--fg); font-weight: 600; }

    /* Footer */
    .footer {
      border-top: 1px solid var(--border);
      padding-top: 22px;
      padding-bottom: max(28px, env(safe-area-inset-bottom));
      font-size: 12.5px;
      color: var(--muted);
    }
    .footer-links { display: flex; gap: 16px; flex-wrap: wrap; }
    .footer-links a:hover { color: var(--fg); }

    /* Respect reduced motion */
    @media (prefers-reduced-motion: reduce) {
      *, *::before, *::after {
        animation-duration: 0.01ms !important;
        animation-iteration-count: 1 !important;
        transition-duration: 0.01ms !important;
        scroll-behavior: auto !important;
      }
    }
  `;
