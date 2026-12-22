'use strict';

module.exports = String.raw`
    :root {
      --bg: #090a0f;
      --bg-elev: #11131a;
      --bg-elev-2: #161923;
      --text: #f4f6fb;
      --text-soft: #cbd5e1;
      --muted: #8b95a7;
      --border: rgba(255, 255, 255, 0.09);
      --border-hover: rgba(129, 140, 248, 0.42);
      --accent: #f8fafc;
      --accent-text: #090a0f;
      --cyan: #22d3ee;
      --indigo: #818cf8;
      --emerald: #34d399;
      --violet: #c084fc;
      --ok-bg: rgba(16, 185, 129, 0.14);
      --ok-border: rgba(52, 211, 153, 0.35);
      --ok-text: #a7f3d0;
      --warn-bg: rgba(245, 158, 11, 0.14);
      --warn-border: rgba(251, 191, 36, 0.35);
      --warn-text: #fde68a;
      --err-bg: rgba(239, 68, 68, 0.14);
      --err-border: rgba(248, 113, 113, 0.35);
      --err-text: #fecaca;
    }

    * { box-sizing: border-box; }
    html, body {
      margin: 0;
      padding: 0;
      min-height: 100%;
      background-color: var(--bg);
      color: var(--text);
      font-family: -apple-system, BlinkMacSystemFont, "Inter", "Segoe UI", "PingFang SC", "Microsoft YaHei", sans-serif;
      line-height: 1.65;
      -webkit-font-smoothing: antialiased;
    }

    body {
      background-image:
        radial-gradient(62% 38% at 50% 0%, rgba(99, 102, 241, 0.18), rgba(34, 211, 238, 0.06) 45%, transparent 78%),
        linear-gradient(rgba(255, 255, 255, 0.028) 1px, transparent 1px),
        linear-gradient(90deg, rgba(255, 255, 255, 0.028) 1px, transparent 1px);
      background-size: 100% 620px, 44px 44px, 44px 44px;
      background-repeat: no-repeat, repeat, repeat;
    }

    a { color: inherit; text-decoration: none; }
    code {
      font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
      font-size: 0.86em;
      background: rgba(255, 255, 255, 0.06);
      border: 1px solid var(--border);
      padding: 1px 6px;
      border-radius: 5px;
      color: #e2e8f0;
    }

    .container { max-width: 1040px; margin: 0 auto; padding: 0 22px; }

    /* Top Nav */
    .nav {
      position: sticky;
      top: 0;
      z-index: 50;
      background: rgba(9, 10, 15, 0.76);
      backdrop-filter: blur(14px);
      -webkit-backdrop-filter: blur(14px);
      border-bottom: 1px solid var(--border);
    }
    .nav-inner {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 16px;
      min-height: 62px;
      flex-wrap: wrap;
    }
    .brand {
      display: inline-flex;
      align-items: center;
      gap: 10px;
      font-weight: 700;
      font-size: 16px;
      letter-spacing: -0.02em;
    }
    .brand-icon {
      width: 26px;
      height: 26px;
      border-radius: 7px;
      background: linear-gradient(135deg, #22d3ee, #818cf8);
      display: inline-flex;
      align-items: center;
      justify-content: center;
      color: #090a0f;
      font-weight: 800;
      font-size: 13px;
      box-shadow: 0 0 18px rgba(129, 140, 248, 0.35);
    }
    .nav-links {
      display: flex;
      align-items: center;
      gap: 6px;
      font-size: 14px;
      color: var(--muted);
      flex-wrap: wrap;
    }
    .nav-links a {
      padding: 6px 12px;
      border-radius: 8px;
      transition: color 0.15s ease, background 0.15s ease;
    }
    .nav-links a:hover, .nav-links a.active {
      color: var(--text);
      background: rgba(255, 255, 255, 0.06);
    }
    .nav-auth {
      display: flex;
      align-items: center;
      gap: 8px;
    }
    .inline-form { display: inline; margin: 0; }

    /* Typography */
    main { padding: 40px 0 76px; }
    h1 {
      font-size: clamp(28px, 4.5vw, 38px);
      line-height: 1.2;
      margin: 0 0 12px;
      letter-spacing: -0.03em;
      font-weight: 700;
    }
    h2 {
      font-size: 20px;
      margin: 40px 0 16px;
      letter-spacing: -0.02em;
      font-weight: 600;
    }
    h3 { font-size: 16px; margin: 0 0 8px; font-weight: 600; }
    .muted { color: var(--muted); font-size: 13.5px; }
    .mono {
      font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
      font-size: 12px;
      word-break: break-all;
    }

    /* Hero */
    .hero {
      text-align: center;
      padding: 36px 0 42px;
    }
    .hero-pill {
      display: inline-flex;
      align-items: center;
      gap: 8px;
      padding: 5px 14px;
      border-radius: 999px;
      background: rgba(255, 255, 255, 0.04);
      border: 1px solid var(--border);
      color: var(--text-soft);
      font-size: 12px;
      font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
      margin-bottom: 20px;
    }
    .hero-dot {
      width: 7px;
      height: 7px;
      border-radius: 50%;
      background: var(--cyan);
      box-shadow: 0 0 10px var(--cyan);
    }
    .hero-title {
      font-size: clamp(40px, 6.5vw, 60px);
      line-height: 1.08;
      margin: 0 0 16px;
      letter-spacing: -0.04em;
      font-weight: 800;
      background: linear-gradient(180deg, #ffffff 30%, #94a3b8 100%);
      -webkit-background-clip: text;
      background-clip: text;
      color: transparent;
    }
    .hero-lead {
      font-size: 16px;
      color: var(--muted);
      max-width: 650px;
      margin: 0 auto 28px;
    }
    .actions {
      display: flex;
      gap: 12px;
      flex-wrap: wrap;
      align-items: center;
    }
    .actions-center { justify-content: center; }

    /* Buttons */
    .btn {
      display: inline-flex;
      align-items: center;
      justify-content: center;
      gap: 8px;
      padding: 10px 18px;
      border-radius: 9px;
      font-size: 14px;
      font-weight: 500;
      border: 1px solid var(--border);
      background: rgba(255, 255, 255, 0.04);
      color: var(--text);
      cursor: pointer;
      transition: all 0.16s ease;
    }
    .btn:hover {
      background: rgba(255, 255, 255, 0.09);
      border-color: rgba(255, 255, 255, 0.2);
    }
    .btn-primary {
      background: var(--accent);
      color: var(--accent-text);
      border-color: var(--accent);
      font-weight: 600;
      box-shadow: 0 0 24px rgba(248, 250, 252, 0.16);
    }
    .btn-primary:hover {
      background: #ffffff;
      border-color: #ffffff;
      box-shadow: 0 0 30px rgba(248, 250, 252, 0.26);
    }
    .btn-sm { padding: 7px 13px; font-size: 13px; border-radius: 8px; }
    .btn-danger {
      color: var(--err-text);
      border-color: var(--err-border);
      background: rgba(239, 68, 68, 0.08);
      padding: 5px 11px;
      font-size: 12px;
    }
    .btn-danger:hover { background: rgba(239, 68, 68, 0.2); }
    .link-btn {
      background: none;
      border: none;
      color: var(--muted);
      cursor: pointer;
      font-size: 13px;
      padding: 6px 10px;
      border-radius: 8px;
    }
    .link-btn:hover { color: var(--text); background: rgba(255, 255, 255, 0.06); }

    /* Cards & Grids */
    .grid { display: grid; gap: 14px; grid-template-columns: repeat(auto-fit, minmax(210px, 1fr)); }
    .grid-2 { display: grid; gap: 16px; grid-template-columns: repeat(auto-fit, minmax(310px, 1fr)); }
    .card {
      background: linear-gradient(180deg, rgba(22, 25, 35, 0.88), rgba(17, 19, 26, 0.92));
      border: 1px solid var(--border);
      border-radius: 14px;
      padding: 20px 22px;
      transition: border-color 0.18s ease, transform 0.18s ease;
    }
    .card-hover:hover {
      border-color: var(--border-hover);
      transform: translateY(-1px);
    }
    .stat-num {
      font-size: 28px;
      font-weight: 700;
      letter-spacing: -0.02em;
      color: #ffffff;
      margin: 4px 0 2px;
    }
    .feature-head {
      display: flex;
      align-items: center;
      gap: 11px;
      margin-bottom: 8px;
    }
    .icon-well {
      width: 34px;
      height: 34px;
      border-radius: 9px;
      display: inline-flex;
      align-items: center;
      justify-content: center;
      border: 1px solid var(--border);
      flex-shrink: 0;
    }
    .ic-cyan { background: rgba(34, 211, 238, 0.12); color: var(--cyan); border-color: rgba(34, 211, 238, 0.25); }
    .ic-indigo { background: rgba(129, 140, 248, 0.12); color: var(--indigo); border-color: rgba(129, 140, 248, 0.25); }
    .ic-emerald { background: rgba(52, 211, 153, 0.12); color: var(--emerald); border-color: rgba(52, 211, 153, 0.25); }
    .ic-violet { background: rgba(192, 132, 252, 0.12); color: var(--violet); border-color: rgba(192, 132, 252, 0.25); }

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
      color: var(--muted);
      margin-top: 8px;
    }
    .badge {
      display: inline-flex;
      align-items: center;
      padding: 2px 9px;
      border-radius: 999px;
      font-size: 11px;
      background: rgba(255, 255, 255, 0.05);
      border: 1px solid var(--border);
      color: var(--text-soft);
    }
    .badge-accent {
      background: rgba(34, 211, 238, 0.12);
      border-color: rgba(34, 211, 238, 0.3);
      color: var(--cyan);
    }

    /* Forms */
    label { display: block; font-size: 13px; color: var(--text-soft); margin: 13px 0 6px; }
    input[type="text"], input[type="password"], select, textarea {
      width: 100%;
      padding: 10px 12px;
      border-radius: 9px;
      border: 1px solid var(--border);
      background: #0c0e14;
      color: var(--text);
      font-size: 14px;
      font-family: inherit;
      outline: none;
      transition: border-color 0.15s ease;
    }
    input[type="text"]:focus, input[type="password"]:focus, select:focus, textarea:focus {
      border-color: var(--indigo);
    }
    input[type="file"] {
      width: 100%;
      padding: 16px;
      border: 1px dashed rgba(129, 140, 248, 0.38);
      border-radius: 10px;
      background: rgba(129, 140, 248, 0.04);
      color: var(--text-soft);
      font-size: 13px;
      cursor: pointer;
    }
    textarea { min-height: 94px; resize: vertical; }

    /* Flash Messages */
    .flash {
      padding: 11px 15px;
      border-radius: 10px;
      margin-bottom: 18px;
      font-size: 13.5px;
      border: 1px solid transparent;
      word-break: break-all;
    }
    .flash-ok { background: var(--ok-bg); border-color: var(--ok-border); color: var(--ok-text); }
    .flash-warn { background: var(--warn-bg); border-color: var(--warn-border); color: var(--warn-text); }
    .flash-error { background: var(--err-bg); border-color: var(--err-border); color: var(--err-text); }

    /* Tables & Code */
    .table-wrap { overflow-x: auto; }
    table { width: 100%; border-collapse: collapse; font-size: 13px; }
    th, td {
      text-align: left;
      padding: 11px 10px;
      border-bottom: 1px solid var(--border);
      vertical-align: middle;
    }
    th { color: var(--muted); font-weight: 500; font-size: 12px; text-transform: uppercase; letter-spacing: 0.04em; }
    tbody tr:hover { background: rgba(255, 255, 255, 0.02); }

    pre {
      background: #07080c;
      border: 1px solid var(--border);
      border-radius: 10px;
      padding: 14px 16px;
      overflow-x: auto;
      font-size: 12px;
      color: #cbd5e1;
      margin: 14px 0 0;
    }

    details summary { list-style: none; }
    details summary::-webkit-details-marker { display: none; }

    .footer {
      border-top: 1px solid var(--border);
      padding: 24px 0 40px;
      font-size: 12px;
      color: var(--muted);
    }
  `;
