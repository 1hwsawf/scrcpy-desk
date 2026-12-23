## [2026-12-24] v2.25.0 - 管理后台 API 令牌页跨平台 CI/CD 命令面板闭环
- **优先级与痛点**：P2 —— 管理后台 API 令牌页（`/admin?tab=tokens`）底部的示例区块此前仅为静态纯文本：缺少一键复制按钮、未覆盖后端已支持的 `kind=script` 自动化上传接口、仅提供 Unix `curl` 语法（在 Windows PowerShell 中直接粘贴执行会因 `curl` 别名与 `\` 续行符报错），且刚生成新令牌时未自动填入示例命令中。
- **闭环改动清单**：
  - **前端（`templates/admin.html`）**：
    - 将静态示例块重构为交互式跨平台 CI/CD 命令面板（`#admCiPanel`，复用统一 Design Tokens 与 `.os-switch` 组件）：支持「上传 APK」「上传扩展」「上传脚本」「删除资源」4 大真实后端接口场景切换。
    - 新增「Linux / macOS (`curl`)」与「PowerShell (`curl.exe` + 反引号续行)」双平台切换，并自动读取与同步全站 `localStorage` (`autolua-verify-os`) 终端偏好。
    - 刚生成新令牌（`new_token_once`）时自动将明文 Bearer Token 预填至所有场景命令并展示「已自动填入新令牌」徽章；右上角提供接入全站剪贴板与无障碍播报的「复制命令」按钮（切换场景或平台时实时同步 `data-copy`）。
- **验收结果**：`py_compile` & `ast.parse` 通过；全站 10 模板编译通过、`url_for()` 死链审计 0 异常；10 段内联 `<script>` 全部通过 `node --check`；`admin.html` 令牌页默认态与自动填入新令牌态 SSR 渲染自测全部通过。
- **下一轮建议**：
  1. 为全站页脚（`templates/base.html`）补充「版本 Atom 订阅」「脚本 Atom 订阅」与 `Sitemap` 快捷直链，完善全站信息架构与阅读器/爬虫可达性。
  2. 为首页（`/`）公开 API 实测台补充双 Atom 订阅源快捷入口，统一开发者集成体验。
  3. 为版本中心（`/releases`）新增按「架构 ABI / 构建类型」筛选与搜索栏，便于多架构（`arm64-v8a` / `x86_64` / `universal`）历史版本快速定位。

---

## [2026-12-24] v2.24.0 - 管理后台系统运行环境与 SQLite 数据库健康概览闭环
- **优先级与痛点**：P2 —— 自托管管理员在管理后台（`/admin`）此前只能看到资源占用统计，无法直接查看 SQLite 数据库文件体积（含 `-wal`/`-shm`）、当前日志模式（如 `WAL`）、宿主磁盘剩余空间（及高占用预警）、服务运行时长以及 Python / SQLite 运行时与上传上限，排查磁盘满载或配置问题时必须登录服务器执行命令。
- **闭环改动清单**：
  - **后端（`app.py`）**：
    - 扩展 `format_size()` 支持 `GB` 级容量展示；新增 `APP_STARTED_AT`、`_format_uptime()` 与 `_system_health(db)`，实时采集 SQLite 主库及 WAL/SHM 总大小、`PRAGMA journal_mode`、`shutil.disk_usage(DATA_DIR)` 剩余空间与占用率（>= 85% 自动标记 `disk_warn`）、服务运行时长、Python/SQLite 版本及 `MAX_UPLOAD_MB`。
    - 将 `system` 健康指标接入 `_admin_metrics(db)` 与 `GET /api/v1/admin/overview` 实时返回。
  - **前端（`templates/admin.html`）**：
    - 在存储分布卡片下方新增克制高对比度的 `.adm-health-strip` 运行环境与数据库健康概览条（复用 `--surface`、`--border`、`--ok-fg`、`--warn-fg` Design Tokens，磁盘使用率 >= 85% 自动高亮警示态）。
    - 接入顶部「刷新概览」异步更新链路，点击刷新即可实时同步 SQLite 体积、日志模式、磁盘可用空间、占比与运行时长。
- **验收结果**：`py_compile` & `ast.parse` 通过；`_format_uptime`、`format_size` 与 `_system_health` 单元测试通过；全站 10 模板编译通过、`url_for()` 死链审计 0 异常；10 段内联 `<script>` 全部通过 `node --check`；`admin.html` 健康条渲染与刷新钩子测试通过。
- **下一轮建议**：
  1. 为页脚补充「版本 Atom 订阅」「脚本 Atom 订阅」与 `Sitemap` 快捷链接，完善全站信息架构与阅读器/爬虫可达性。
  2. 为首页（`/`）公开 API 实测台补充「订阅源（Atom XML）」快捷预览与一键复制订阅地址入口，统一开发者集成体验。
  3. 为管理后台（`/admin`）API 令牌页新增一键复制 `curl` 上传脚本/APK 示例命令（自动带入当前域名），降低 CI/CD 自动化发布接入成本。

---

## [2026-12-23] v2.23.0 - 全站长页面平滑「返回顶部」浮动按钮与阅读进度环闭环
- **优先级与痛点**：P3 —— 版本中心时间线、脚本广场、扩展市场、留言板及管理后台多表页在桌面端与移动端均属于较长列表页，用户向下浏览后缺少一键快速回到顶部搜索/筛选栏的全局交互入口。
- **闭环改动清单**：
  - **全站基础模板（`templates/base.html`）**：
    - 新增克制高对比度的全局浮动按钮 `#backToTopBtn`（沿用 `--surface`、`--surface-2`、`--border`、`--accent`、`--shadow-md` Design Tokens，无廉价发光特效），外圈内嵌 SVG 实时阅读进度环（`#bttRingFill`）。
    - 接入 `requestAnimationFrame` 节流的 passive `scroll` / `resize` 监听：滚动超过 `360px` 时平滑淡入并启用键盘焦点（`tabindex="0"`、`aria-hidden="false"`）；靠近顶部时自动隐藏且移出 Tab 序避免误聚焦。
    - 点击平滑滚回页面顶部并触发屏幕阅读器播报（`announce('已返回页面顶部')`），完整尊重 `prefers-reduced-motion: reduce` 与移动端 `safe-area-inset-bottom` 安全区。
- **验收结果**：`py_compile` & `ast.parse` 通过；全站 10 模板编译通过、`url_for()` 死链审计 0 异常；10 段内联 `<script>` 全部通过 `node --check`；`base.html` 按钮结构、进度环与无障碍属性渲染自测全部通过。
- **下一轮建议**：
  1. 为首页（`/`）公开接口测试区补充「双 Atom 订阅源」快捷复制与一键打开入口，统一开发者集成体验。
  2. 为管理后台（`/admin`）新增「系统运行环境与数据库健康概览」轻卡片（SQLite 文件大小、WAL 模式、Python 运行时与磁盘配额状态），便于自托管排查。
  3. 为页脚补充双 Atom 订阅与 Sitemap 快捷直链，进一步完善全站信息架构与爬虫/阅读器可达性。

---

## [2026-12-23] v2.22.0 - 脚本广场直达分享链接与预览器 URL 同步闭环
- **优先级与痛点**：P2 —— 版本中心（`/releases`）与扩展市场（`/extensions`）均已支持一键「分享版本」「分享扩展」，但社区最高频访问的脚本广场（`/scripts`）此前仍缺少「分享脚本」直达入口；用户只能复制裸 ZIP 下载链接，无法直接分享「打开即自动预览包内 Lua 源码」的 `/scripts?inspect=<id>` 链接，且打开 ZIP 源码预览器弹窗时浏览器地址栏也不会同步更新 `?inspect=<id>`。
- **闭环改动清单**：
  - **前端（`templates/scripts.html`）**：
    - 在 SSR 渲染与异步「刷新」渲染的每张脚本卡片操作区新增「分享脚本」一键复制按钮（复制完整 `/scripts?inspect=<id>` 直达预览链接），并将原「复制链接」明确为「复制下载链接」，与版本中心、扩展市场保持一致的操作语义。
    - 在 ZIP 源码预览器弹窗顶部操作区新增 `#inspectorShareBtn`（「分享脚本」），接入全站 `data-copy` 剪贴板机制与无障碍播报；打开任意脚本预览时自动更新分享链接，并通过 `history.replaceState` 同步地址栏 `?inspect=<id>` 参数（保留其他筛选条件），关闭弹窗或按 `ESC` 时自动清理该参数。
- **验收结果**：`py_compile` & `ast.parse` 通过；全站 10 模板编译通过、`url_for()` 死链审计 0 异常；10 段内联 `<script>` 全部通过 `node --check`；`scripts.html` 卡片分享按钮、预览器分享按钮与 URL 同步渲染测试全部通过。
- **下一轮建议**：
  1. 在 `templates/base.html` 为全站长页面新增平滑「返回顶部」浮动按钮（滚动超出一屏淡入，尊重 `prefers-reduced-motion`）。
  2. 为首页（`/`）公开接口测试区补充「双 Atom 订阅源」快捷复制与一键打开入口，统一开发者集成体验。
  3. 为管理后台（`/admin`）新增「系统运行环境与数据库健康概览」轻卡片（SQLite 文件大小、WAL 状态、Python/运行时信息），便于自托管排查。

---

## [2026-12-23] v2.21.0 - 脚本广场 Atom 1.0 订阅源与双订阅闭环
- **优先级与痛点**：P2 —— 版本中心已在 v2.18.0 支持 Atom 1.0 订阅，但社区高频更新的脚本广场（`/scripts`）仍缺少标准订阅源，用户无法通过 RSS 阅读器或通知机器人自动追踪新脚本上架与版本更新，也无法按单个分类（如「游戏」「图色」）精细订阅。
- **闭环改动清单**：
  - **后端（`app.py`）**：
    - 新增 `GET /scripts/feed.xml`（`scripts_feed_xml`，`application/atom+xml; charset=utf-8`，10 分钟公共缓存）：输出最近 30 条脚本发布/更新记录的标准 Atom 1.0 XML，支持可选 `?category=<分类>` 白名单筛选；每条 `<entry>` 包含指向 `/scripts?inspect=<id>`（自动打开 ZIP 源码预览器）的 `alternate` 链接、带字节大小与 `application/zip` 类型的直接下载 `enclosure` 节点、`<category>`、`<author>`、RFC-3339 时间戳与结构化摘要；空库或非法分类自动安全兜底。
  - **前端（`templates/base.html`、`templates/scripts.html`）**：
    - 在 `base.html` `<head>` 新增 `<link rel="alternate" type="application/atom+xml" title="AutoLua 脚本广场订阅 (Atom)">`，与版本发布订阅共同构成全站自动发现双订阅源。
    - 在 `scripts.html` 顶部操作区新增与版本中心视觉一致的「Atom 订阅」按钮（带 RSS SVG 图标），且会根据当前选中分类自动携带 `?category=` 参数与对应提示文案。
- **验收结果**：`py_compile` & `ast.parse` 通过（新增 `scripts_feed_xml` 路由）；全站 10 模板编译通过、`url_for()` 死链审计 0 异常；10 段内联 `<script>` 全部通过 `node --check`；`scripts_feed_xml` 空库/全量/分类筛选/非法分类与 XML 特殊字符转义解析（`ElementTree.fromstring`）及模板渲染全部通过。
- **下一轮建议**：
  1. 在 `templates/base.html` 为全站长页面新增平滑「返回顶部」浮动按钮（滚动超出一屏淡入，尊重 `prefers-reduced-motion`）。
  2. 为首页（`/`）或关于区补充轻量「公开接口与订阅源一览」快捷入口（汇总最新 APK JSON、脚本 JSON 与双 Atom 订阅地址）。
  3. 为脚本广场（`/scripts`）新增「分享脚本」一键复制直达预览链接（`/scripts?inspect=<id>`）按钮，补齐与版本中心、扩展市场一致的分享闭环。

---

## [2026-12-23] v2.20.0 - 扩展市场锚点直链分享与精准定位高亮闭环
- **优先级与痛点**：P2 —— 扩展资源中心（`/extensions`）中的每个模型/词库虽然拥有固定不变的 `slug`，但此前页面卡片缺少锚点 ID 与分享直链，群聊或文档引用某扩展时只能分享裸下载链接，无法直达对应的版本、SHA-256 与 Lua 集成示例卡片；同时全局 `Ctrl+K` 搜索点击扩展结果会携带 `?q=<slug>` 过滤掉其余扩展，体验与版本中心（`/releases#release-<id>`）割裂。
- **闭环改动清单**：
  - **后端（`app.py`）**：
    - 更新 `_search_all()` 中扩展结果的 `pageUrl` 为 `url_for("extensions", _anchor=f"ext-{r['slug']}")`，全局 `Ctrl+K` 搜索现在可直接跳转并精准高亮目标扩展卡片而不丢失页面上下文。
  - **前端（`templates/extensions.html`）**：
    - 为 SSR 渲染与异步「刷新」渲染的每张扩展卡片统一分配基于固定 `slug` 的稳定锚点 `id="ext-<slug>"`（`.ext-item`，`scroll-margin-top: 84px`），标题旁新增可点击 `#` 锚点直链，操作区新增「分享扩展」一键复制完整 `/extensions#ext-<slug>` 链接按钮（与「复制拉取链接」「下载文件」职责清晰区分）。
    - 新增 `:target` 与 `.is-targeted` 定位高亮边框（复用 `--accent` / `--accent-soft` Design Tokens），并接入 `highlightTargetFromHash()` 支持首次打开、浏览器 `hashchange` 及异步刷新后自动平滑滚动并高亮目标卡片（尊重 `prefers-reduced-motion`）。
- **验收结果**：`py_compile` & `ast.parse` 通过；全站 10 模板编译通过、`url_for()` 死链审计 0 异常；10 段内联 `<script>` 全部通过 `node --check`；`extensions.html` 空状态及锚点/分享/高亮渲染自测全部通过。
- **下一轮建议**：
  1. 在 `templates/base.html` 为全站长页面新增平滑「返回顶部」浮动按钮（滚动超出一屏淡入，尊重 `prefers-reduced-motion`）。
  2. 为脚本广场（`/scripts`）补充标准 Atom 订阅源（`/scripts/feed.xml`），形成「版本 + 脚本」双订阅闭环。
  3. 为扩展市场（`/extensions`）新增按分类/用途快捷筛选或复制完整「一键 Lua 热更新模板」弹窗，进一步降低脚本开发者接入成本。

---

## [2026-12-23] v2.19.0 - 留言板安全代码排版、快捷插入与实时预览闭环
- **优先级与痛点**：P2 —— AutoLua 留言与反馈中心（`/guestbook`）是用户提交 Lua 脚本报错日志、复现代码以及管理员给出修复示例的核心渠道，但此前留言与官方回复均以纯文本渲染，反引号代码块无法高亮排版也无法一键复制，长报错行在移动端阅读困难，且发帖前缺少快捷代码插入与实时预览能力。
- **闭环改动清单**：
  - **后端（`app.py`）**：
    - 新增 `format_guestbook_text` 并注册为 Jinja2 过滤器 `fmt_gb_text`：严格先执行 `markupsafe.escape` 全局 HTML 转义（零 XSS 风险），仅安全解析反引号行内代码（`` `...` ``）与围栏代码块（```` ```lang ... ``` ````），输出带语言标签、一键「复制代码」按钮（接入全站 `data-copy` 剪贴板机制）与横向可滚动 `<pre><code>` 的结构化排版。
  - **前端（`templates/guestbook.html`）**：
    - 留言正文与官方回复均升级为 `.gb-rich-body` 富文本代码排版（复用 `--surface`、`--surface-2`、`--border`、`--mono` 等统一 Design Tokens，移动端代码区独立横向滚动，零页面溢出）。
    - 留言编辑器顶部新增轻量「代码排版工具栏」：支持一键包裹/插入「行内代码」、一键插入「Lua 代码块」，以及「预览 / 返回编辑」切换（含空内容兜底提示，预览内代码块同样支持一键复制）。
    - 异步「刷新」链路同步实现前端等义安全的 `formatGbText()` 渲染器，并在渲染后调用 `window.bindAutoLuaCopyButtons()` 确保 SSR 与异步刷新体验完全一致。
- **验收结果**：`py_compile` & `ast.parse` 通过；全站 10 模板编译通过、`url_for()` 死链审计 0 异常；10 段内联 `<script>` 全部通过 `node --check`；Python 与 JS 双端 `format_guestbook_text` / `formatGbText` 功能与 `<script>`/`<img onerror>`/属性逃逸 XSS 测试及 `guestbook.html` SSR 渲染全部通过。
- **下一轮建议**：
  1. 在 `templates/base.html` 为全站长页面新增平滑「返回顶部」浮动按钮（滚动超出一屏淡入，尊重 `prefers-reduced-motion`）。
  2. 为脚本广场（`/scripts`）补充标准 Atom 订阅源（`/scripts/feed.xml`），形成「版本 + 脚本」双订阅闭环。
  3. 为扩展市场（`/extensions`）新增锚点直链分享与精准高亮定位（如 `/extensions#ext-<id>`），补齐与版本中心一致的分享体验。

---

## [2026-12-23] v2.18.0 - 版本中心 Atom 订阅源与全站自动发现闭环
- **优先级与痛点**：P2 —— 此前用户与开发者只能手动刷新官网或版本中心才能获知新版本 APK 发布，缺少标准 RSS / Atom 订阅源，无法接入 RSS 阅读器、Telegram/Discord Bot 或 CI 通知流。
- **闭环改动清单**：
  - **后端（`app.py`）**：
    - 新增 `GET /releases/feed.xml`（`application/atom+xml; charset=utf-8`，附带 10 分钟公共缓存）：自动输出最近 30 条发行版本的标准 Atom 1.0 XML，包含 RFC-3339 时间戳、精准版本锚点链接（`/releases#release-<id>`）、APK/ZIP 直接下载附件（`rel="enclosure"` 含文件体积与 MIME 类型）以及含架构、类型、SHA-256 与更新日志的结构化摘要；空库时安全输出合法空 `<feed>`。
  - **前端（`templates/base.html`、`templates/releases.html`）**：
    - 在 `base.html` `<head>` 声明 `<link rel="alternate" type="application/atom+xml">`，使浏览器与 RSS 客户端可在全站任意页面自动发现版本订阅源。
    - 在 `releases.html` 顶部操作区新增「Atom 订阅」入口按钮（带清晰 SVG 图标与 `title` 说明）。
- **验收结果**：`py_compile` & `ast.parse`（51 个 Flask 路由端点）通过；全站 10 模板 `url_for()` 死链审计 0 异常；10 段内联 `<script>` 全部通过 `node --check`；Atom 1.0 XML 特殊字符转义解析与模板自动发现标签渲染测试全部通过。
- **下一轮建议**：
  1. 在 `templates/base.html` 为全站长页面新增平滑「返回顶部」浮动按钮（滚动超出一屏淡入，尊重 `prefers-reduced-motion`）。
  2. 为留言板（`/guestbook`）新增安全行内代码与反引号代码块排版渲染，方便用户清晰粘贴报错日志或 Lua 片段。
  3. 为脚本广场（`/scripts`）同样补充标准 Atom 订阅源（`/scripts/feed.xml`），形成「版本 + 脚本」双订阅闭环。

---

## [2026-12-23] v2.17.0 - 版本中心锚点直链分享与精准定位高亮闭环
- **优先级与痛点**：P2/P3 —— 版本中心（`/releases`）时间线上的每个发行版本卡片此前没有锚点 ID 与直链分享入口，群聊或文档只能分享裸下载链接而无法精准定位到对应版本的更新日志与 SHA-256 校验卡片；同时全局 `Ctrl+K` 搜索点击 APK 结果会触发关键词过滤、隐藏其他版本。
- **闭环改动清单**：
  - **后端（`app.py`）**：
    - 更新 `_search_all()` 中 APK 结果的 `pageUrl` 为 `url_for("releases", _anchor=f"release-{r['id']}")`，使全局 `Ctrl+K` 搜索可直接精准跳转至对应版本卡片。
  - **前端（`templates/releases.html`）**：
    - 为 SSR 渲染与异步「刷新」渲染的每张版本卡片统一分配稳定锚点 `id="release-<id>"`（`scroll-margin-top: 84px`），标题旁新增可点击 `#` 锚点直链，操作区区分「复制下载链接」与「分享版本」（一键复制完整 `/releases#release-<id>` 直链）。
    - 新增 `:target` 与 `.is-targeted` 定位高亮边框（使用 `--accent` / `--accent-soft` Design Token），并接入 `highlightTargetFromHash()` 支持首次打开、浏览器 `hashchange` 及异步刷新后平滑滚动并精准高亮目标版本（尊重 `prefers-reduced-motion`）。
- **验收结果**：`py_compile` & `ast.parse`（50 个 Flask 路由端点）通过；全站 10 模板 `url_for()` 死链审计 0 异常；10 段内联 `<script>` 全部通过 `node --check`；`releases.html` 版本锚点、分享按钮与高亮逻辑渲染测试全部通过。
- **下一轮建议**：
  1. 在 `templates/base.html` 为全站长页面新增平滑「返回顶部」浮动按钮（滚动超出一屏淡入，尊重 `prefers-reduced-motion`）。
  2. 为留言板（`/guestbook`）新增安全行内代码与反引号代码块排版渲染，方便用户清晰粘贴报错日志或 Lua 片段。
  3. 为版本中心（`/releases`）新增 RSS / Atom 订阅源（`/releases/feed.xml`），方便用户通过 RSS 阅读器自动接收新版本发布通知。

---

## [2026-12-23] v2.16.0 - 管理后台磁盘存储分布可视化闭环
- **优先级与痛点**：P2 —— 管理后台（`/admin`）此前仅展示一个总计「资源存储占用」数值，自托管管理员无法一眼判断磁盘空间主要消耗在历史 APK 安装包、大型扩展模型还是社区脚本包上，不便针对性清理旧文件。
- **闭环改动清单**：
  - **后端（`app.py`）**：
    - 扩展 `_admin_metrics(db)` 与 `GET /api/v1/admin/overview`，新增 `storage_breakdown` / `storageBreakdown`，分别计算 `apks`、`extensions`、`scripts` 三类资源的字节数、格式化体积与占比百分比（空库自动防除零返回 `0.0%`）。
  - **前端（`templates/admin.html`）**：
    - 在顶部运维 KPI 条下方新增高对比度三段式堆叠「资源存储分布」卡片（`.adm-storage-card`），采用统一 Design Token 配色（`--primary` APK / `--accent` 扩展 / `--ok-fg` 脚本），附带可点击直达对应管理标签页的图例明细。
    - 完整接入「刷新概览」异步更新链路：点击刷新后实时同步三段进度条宽度、格式化体积与百分比读数。
- **验收结果**：`py_compile` & `ast.parse`（50 个 Flask 路由端点）通过；全站 10 模板 `url_for()` 死链审计 0 异常；10 段内联 `<script>` 全部通过 `node --check`；`admin.html` 有数据与 0 字节空库存储分布渲染测试全部通过。
- **下一轮建议**：
  1. 在版本中心（`/releases`）新增按版本号锚点直链分享（如 `/releases#v1.2.0` + 目标卡片高亮），方便群聊与文档精准引用特定发行版本。
  2. 在 `base.html` 为全站长页面新增平滑「返回顶部」浮动按钮（滚动超出一屏淡入，尊重 `prefers-reduced-motion`）。
  3. 为留言板（`/guestbook`）新增 Markdown 轻量安全排版支持（代码块与行内代码渲染），方便用户清晰粘贴报错日志或 Lua 片段。

---

## [2026-12-23] v2.15.0 - 脚本 ZIP 预览器 IDE 级阅读体验升级（包内筛选、行号标尺与自动换行）
- **优先级与痛点**：P2 —— 脚本广场（`/scripts`）的 ZIP 在线预览弹窗此前存在两个高频痛点：当脚本包内含大量图色模板 `.png` 与多模块 `.lua` 文件时，左侧目录树缺少文件名搜索与「仅看 Lua」筛选；右侧源码视图仅为纯 `<pre>` 文本，缺少行号标尺、总行数统计与移动端自动换行切换。
- **闭环改动清单**：
  - **前端（`templates/scripts.html`）**：
    - 左侧文件树升级为带粘性筛选栏的 `.inspector-sidebar`：新增包内文件名实时搜索框（`#inspectorTreeFilter`）、当包内含 Lua 文件时自动出现的「仅 Lua」筛选开关（`#inspectorLuaOnly`）以及无匹配结果时的内联空状态与「重置筛选」按钮。
    - 右侧源码查看器升级为带等宽不可选行号标尺的 `.code-lines` 视图（使用 `DocumentFragment` 高性能渲染 + 行悬停高亮），顶部操作栏新增总行数徽章与「自动换行」开关（偏好持久化至 `localStorage` `autolua-viewer-wrap`），同时「复制内容」按钮严格复制不含行号的原始纯文本。
    - 响应式适配：760px 以下移动端侧边栏自动折叠为顶部固定高度可滚动区，代码区支持一键开启自动换行避免横向溢出。
- **验收结果**：`py_compile` & `ast.parse`（50 个 Flask 路由端点）通过；全站 10 模板 `url_for()` 死链审计 0 异常；10 段内联 `<script>` 全部通过 `node --check`；`scripts.html` 新版预览器结构与持久化钩子渲染测试全部通过。
- **下一轮建议**：
  1. 在管理后台（`/admin`）新增 APK / 扩展 / 脚本三类资源的磁盘存储占比分布条，辅助自托管运维容量规划。
  2. 为全站长页面增加平滑「返回顶部」浮动按钮（滚动超出一屏自动淡入，尊重 `prefers-reduced-motion`）。
  3. 在版本中心（`/releases`）新增按版本号锚点直链分享（如 `/releases#v1.2.0` + 卡片高亮），方便群聊或文档直接引用特定发行版本。

---

## [2026-12-23] v2.14.0 - 跨平台 SHA-256 校验命令闭环（PowerShell + Linux/macOS 智能切换）
- **优先级与痛点**：P2 —— 版本中心（`/releases`）与扩展资源（`/extensions`）此前仅提供 Linux/macOS 专用的 `sha256sum -c -` 校验命令，大量 Windows / WSA 用户复制后无法直接运行，需要手动改写为 PowerShell 命令。
- **闭环改动清单**：
  - **全局组件（`templates/base.html`）**：
    - 新增统一 Design Token 样式的 `.os-switch` / `.os-switch-btn` 分段平台切换控件。
    - 新增全局 `window.initAutoLuaOsSwitches(root)`：首次访问自动根据 `navigator.platform` / `userAgent` 识别 Windows 或 Unix 平台，切换后通过 `localStorage`（`autolua-verify-os`）持久化并全局同步页内所有命令卡片及「复制命令」按钮内容。
  - **版本中心（`templates/releases.html`）与扩展资源（`templates/extensions.html`）**：
    - SSR 渲染与异步「刷新」渲染均全面升级为跨平台命令卡片：同时内置 `Linux / macOS`（`sha256sum -c -` / `curl`）与 `PowerShell`（`Get-FileHash -Algorithm SHA256` / `Invoke-WebRequest`）命令，异步刷新后自动保持用户已选平台偏好。
- **验收结果**：`py_compile` & `ast.parse`（50 个 Flask 路由端点）通过；全站 10 模板 `url_for()` 死链审计 0 异常；10 段内联 `<script>` 全部通过 `node --check`；`releases.html` 与 `extensions.html` 跨平台命令卡片与大写 SHA-256 PowerShell 校验表达式渲染测试全部通过。
- **下一轮建议**：
  1. 在管理后台（`/admin`）新增 APK / 扩展 / 脚本磁盘存储占比可视化条，辅助自托管运维进行容量监控。
  2. 为脚本广场（`/scripts`）ZIP 内容预览弹窗增加包内文件名实时筛选框与源码行号展示，提升大脚本包在线审查体验。
  3. 为全站长页面增加平滑「返回顶部」浮动按钮（滚动超出一屏自动淡入，尊重 `prefers-reduced-motion`）。

---

## [2026-12-23] v2.13.0 - 全局 Ctrl+K 搜索最近记录持久化闭环
- **优先级与痛点**：P2 —— 全局 `Ctrl+K` 聚合搜索已覆盖全站所有页面，但每次重新打开弹窗都从空白开始，高频检索特定脚本名、版本号或扩展 slug 的用户需要反复重新输入；此外快捷导航中留言板入口文案仍停留在旧版「匿名留言板」。
- **闭环改动清单**：
  - **前端（`templates/base.html`）**：
    - 在全局 `Ctrl+K` 搜索弹窗新增「最近搜索」胶囊记录区（`#cmdkRecentGroup`），通过 `localStorage`（`autolua-recent-searches`）安全持久化最近 6 条去重搜索词（隐私模式/禁用存储自动降级无报错）。
    - 点击实时搜索结果或按 `Enter` 提交检索时自动记录关键词；再次打开 `Ctrl+K` 或清空输入框时自动展示最近搜索胶囊，支持一键回填并立即检索、单条 `×` 移除、以及一键「清空」全部记录（带屏幕阅读器 `announce` 播报）。
    - 同步更新快捷导航文案为「留言与反馈中心」，保持全站命名一致。
- **验收结果**：`py_compile` & `ast.parse`（50 个 Flask 路由端点）通过；全站 10 模板 `url_for()` 死链审计 0 异常；10 段内联 `<script>` 全部通过 `node --check`；全局模板渲染及最近搜索持久化钩子验证通过。
- **下一轮建议**：
  1. 在版本中心（`/releases`）与扩展资源（`/extensions`）为 SHA-256 校验区新增 Windows PowerShell（`Get-FileHash`）与 Linux/macOS（`sha256sum`）跨平台一键复制命令。
  2. 在管理后台（`/admin`）新增 APK / 扩展 / 脚本磁盘存储占比分布条，辅助自托管运维容量规划。
  3. 为脚本广场（`/scripts`）ZIP 内容预览弹窗增加文件内文本关键字高亮/行号显示，提升在线审查 Lua 脚本可读性。

---

## [2026-12-23] v2.12.0 - 首页交互式 Lua 脚本示例与公开 API 实测台闭环
- **优先级与痛点**：P2 —— 首页（`/`）此前仅通过纯文字介绍 AutoLua 的图色匹配、拟人触控、定时护栏与扩展直拉能力，并静态罗列 HTTP 接口路径，开发者首次访问时既看不到真实的 Lua 脚本写法，也无法在不离开页面的情况下实测本站点的公开 JSON 接口响应结构。
- **闭环改动清单**：
  - **前端（`templates/index.html`）**：
    - 新增「Lua 脚本示例与接口实测台」双栏交互区（860px 以下移动端自适应单栏堆叠，无横向溢出）。
    - **左侧 Lua 脚本示例**：提供「图色匹配 / 拟人触控 / 定时护栏 / 扩展直拉」4 组真实 AutoLua Lua 5.3 脚本片段，采用 `role="tablist"` / `role="tab"` / `role="tabpanel"` 无障碍结构（支持 `←` / `→` 键盘切换）与一键复制按钮。
    - **右侧公开 API 在线实测台**：直接对接本站点真实公开接口（`/api/v1/latest-apk`、`/api/v1/apks`、`/api/v1/scripts`、`/api/v1/extensions`），点击即可发起实时 `fetch` 请求，展示 HTTP 状态码徽章、毫秒级耗时（`tabular-nums`）、格式化 JSON 响应与一键复制，完整覆盖初始空态、悬停/激活态、Skeleton + Spinner 加载态（含 `reqSeq` 竞态保护）及断网可重试错误态。
- **验收结果**：`py_compile` & `ast.parse`（50 个 Flask 路由端点）通过；全站 10 模板 `url_for()` 死链审计 0 异常；10 段内联 `<script>` 全部通过 `node --check`；`index.html` 有数据/空数据/XSS 转义渲染测试全部通过。
- **下一轮建议**：
  1. 在版本中心（`/releases`）与扩展资源（`/extensions`）为 SHA-256 校验区新增 Windows PowerShell（`Get-FileHash`）与 Linux/macOS（`sha256sum`）跨平台命令一键切换复制。
  2. 在管理后台（`/admin`）新增存储分布可视化条（APK / 扩展 / 脚本磁盘占比），辅助自托管运维进行容量规划。
  3. 为全局 `Ctrl+K` 搜索弹窗新增最近搜索历史（`localStorage` 持久化 + 一键清空），提升高频检索效率。

---

## [2026-12-23] v2.11.0 - 全站 SEO / Open Graph、无 404 品牌 Favicon 与动态 Sitemap 闭环
- **优先级与痛点**：P0/P3 —— 此前网站缺少 `/favicon.ico`（导致浏览器每次访问都产生 404 请求报错），缺少 `/robots.txt` 与 `/sitemap.xml`，全站模板缺少页面级 `<meta name="description">`、`<link rel="canonical">` 与 Open Graph / Twitter Card 分享标签；此外错误兜底页（`error.html`）仍使用 `href="javascript:history.back()"` 伪协议且缺少快捷恢复入口。
- **闭环改动清单**：
  - **后端（`app.py`）**：
    - 新增 `/favicon.svg` 与 `/favicon.ico` 路由，输出极简高对比度 AutoLua 品牌矢量图标（带 24h 强缓存），彻底消除浏览器控制台 404 报错。
    - 新增 `/robots.txt`（放行公开页面、屏蔽 `/admin`、`/account`、`/login`、`/register`、`/api/` 并声明 Sitemap 地址）与动态 `/sitemap.xml`（实时聚合 `apks`、`scripts`、`extensions`、`guestbook` 最新更新时间戳生成标准 XML）。
  - **前端（`templates/base.html`、`error.html` 及各页面模板）**：
    - 在 `base.html` 统一接入 `<link rel="icon">`、`<link rel="canonical">`、Open Graph（`og:site_name` / `og:type` / `og:title` / `og:description` / `og:url`）、Twitter Card 及可覆写的 `meta_description` / `robots` 块。
    - 为首页、版本中心、脚本广场、扩展资源、留言板分别定制精准的 `meta_description`；为管理后台、账号设置、认证页、错误页自动标记 `noindex, nofollow`。
    - 重构 `templates/error.html`：移除 `javascript:` 伪链接，改为带回退保护的 `<button>`，并新增版本中心、脚本广场、扩展资源、留言板快捷恢复导航。
- **验收结果**：`py_compile` & `ast.parse`（50 个 Flask 路由端点）通过；全站 10 模板 `url_for()` 死链审计 0 异常；9 段内联 `<script>` 全部通过 `node --check`；公开页与私有页/错误页 SEO/OG/`noindex` 渲染测试及 `FAVICON_SVG` XML 合法性解析均全部通过。
- **下一轮建议**：
  1. 在版本中心（`/releases`）与扩展资源（`/extensions`）为 SHA-256 校验区新增 Windows PowerShell（`Get-FileHash`）与 Linux/macOS（`sha256sum`）跨平台命令一键切换复制。
  2. 为首页（`/`）新增交互式「快速集成与脚本调试」示例选项卡（无障碍 / Shizuku / Root / MCP），提升首次访问开发者的转化效率。
  3. 为管理后台（`/admin`）新增系统健康与存储分布可视化条（APK / 脚本 / 扩展磁盘占比），辅助自托管运维容量规划。

---

## [2026-12-23] v2.10.0 - 脚本广场分类计数、作者维度筛选与实时刷新闭环
- **优先级与痛点**：P2 —— 脚本广场（`/scripts`）此前分类标签无数量徽章（用户容易点进空分类），卡片上的作者名仅为不可点击的纯文本（无法一键查看同一作者发布的全部脚本），且是全站核心列表页中最后一个缺少异步「刷新」按钮与 Skeleton/错误重试闭环的页面。
- **闭环改动清单**：
  - **后端（`app.py`）**：
    - 扩展 `_query_scripts(db, q, cat, sort, author="")` 支持精确按 `author_name` 筛选，并新增 `_script_category_counts(db)` 实时统计各分类脚本数。
    - `scripts()` 与 `GET /api/v1/scripts` 均支持 `?author=` 参数；API 同步返回 `totalAll`、`totalDownloads` 与 `categoryCounts` 供前端即时刷新。
  - **前端（`templates/scripts.html`）**：
    - 分类标签栏新增实时等宽数字徽章（`全部` 及各分类计数），切换分类或搜索时完整保留 `author` 筛选上下文。
    - 脚本卡片作者名升级为可点击链接，筛选生效后在工具条展示可一键移除的「作者：xxx ×」胶囊标签。
    - 顶部新增「刷新」按钮，完整覆盖 Skeleton 骨架屏、Spinner、`reqSeq` 竞态保护、空状态引导与可重试错误态；同时将 ZIP 内容预览按钮升级为事件委托绑定，确保异步刷新后点击预览与复制链接依然立即可用。
- **验收结果**：`py_compile` & `ast.parse`（46 个 Flask 路由端点）通过；全站 10 模板 `url_for()` 死链审计 0 异常；9 段内联 `<script>` 全部通过 `node --check`；`scripts.html` 完整数据/作者胶囊/分类计数/XSS 转义/空状态渲染测试与 SQLite 作者筛选/分类聚合测试全部通过。
- **下一轮建议**：
  1. 为全站补充页面级 SEO Meta、`og:*` 社交分享标签以及自动生成的 `/sitemap.xml` 与 `/robots.txt`。
  2. 重构错误兜底页（`templates/error.html`），按状态码提供清晰的引导说明与核心模块快捷入口，提升 404/403/500 体验。
  3. 为版本中心（`/releases`）与扩展资源（`/extensions`）新增「下载校验脚本（Windows PowerShell + Linux/macOS）」一键切换复制，照顾 Windows 端用户习惯。

---

## [2026-12-23] v2.9.0 - 登录/注册认证中心重构与实时校验闭环
- **优先级与痛点**：P1/P2 —— 认证页（`/login`、`/register`）此前仅 55 行极简表单，存在明显体验短板：切换登录/注册模式会丢失 `?next=` 回调地址；密码框无可见性切换与 Caps Lock 提示；注册时无实时用户名可用性检测、无密码强度评估与确认密码一致性提示，用户只能在提交失败整页刷新后才得知错误。
- **闭环改动清单**：
  - **后端（`app.py`）**：
    - 新增 `GET /api/v1/auth/check-username?u=` 公开接口，实时校验用户名正则格式及是否已被占用并返回结构化 JSON。
    - `login()` 与 `register()` 新增注入 `is_first_user` 首次部署状态标志；`register()` 非管理员注册完成后支持安全跳转 `next` 目标页。
  - **前端（`templates/auth.html`）**：
    - 新增顶部「账号登录 / 创建账号」分段切换器，切换时完整保留 `?next=` 跳转参数；首次部署空库时自动展示清晰的管理员初始化引导条。
    - 为所有密码框增加无障碍可见性切换按钮（`aria-pressed` + SVG 图标）与 Caps Lock 大写锁定实时提醒。
    - 注册模式新增 320ms 防抖异步用户名可用性检测（含 Spinner 加载态、`reqSeq` 竞态保护、`--ok-fg` 可用态、`--err-fg` 冲突态与断网重试按钮）、4 段克制配色密码强度指示条（弱/一般/较强/强）、确认密码实时比对及提交前内联错误提示条（自动聚焦首个异常字段）。
- **验收结果**：`py_compile` & `ast.parse`（46 个 Flask 路由端点）通过；全站 10 模板 `url_for()` 死链审计 0 异常；9 段内联 `<script>` 全部通过 `node --check`；`auth.html` 4 种边界场景（首次初始化、普通注册、登录、`?next=` 透传、XSS 转义）与用户名正则校验测试全部通过。
- **下一轮建议**：
  1. 为全站补充页面级 SEO Meta、Open Graph 社交分享标签以及自动生成的 `/sitemap.xml` 与 `/robots.txt`。
  2. 为脚本广场（`/scripts`）增加分类数量徽章与按作者筛选，方便用户追踪同一作者的全部脚本。
  3. 重构错误页（`templates/error.html`）并补充常用快捷导航与一键返回上一页体验，完善全站 404/403/500 兜底观感。

---

## [2026-12-23] v2.8.0 - 管理后台全局运维概览与实时表格筛选闭环
- **优先级与痛点**：P1/P2 —— 管理后台（`/admin`）是全站最后一个尚未完成现代化的核心页面：此前缺乏全站运维 KPI 概览（待回复留言数、全站累计下载、存储占用、注册用户），且 6 个管理列表均无搜索或状态筛选功能，管理员在排查待回复反馈、检索特定用户或定位脚本/APK 时效率低下。
- **闭环改动清单**：
  - **后端（`app.py`）**：
    - 新增 `_admin_metrics(db)` 聚合查询（全站 APK + 扩展 + 脚本累计下载与存储占用、待回复留言数、各模块总数），注入 `admin()` 模板上下文。
    - 新增 `GET /api/v1/admin/overview`（`@admin_required`）实时概览接口，支持后台顶部 KPI 与选项卡计数异步刷新。
  - **前端（`templates/admin.html`）**：
    - 新增 4 项高对比度运维 KPI 卡片（待回复留言含 `--warn-fg` 告警高亮、全站累计下载、资源存储占用、注册用户）及「刷新概览」按钮（覆盖 Skeleton 骨架屏、Spinner、竞态保护 `reqSeq` 与可重试错误态）。
    - 为 APK、扩展、脚本、留言审核、用户管理 5 个核心数据表统一增加实时筛选工具条（关键词即时搜索、匹配数提示与一键清空/重置空状态）；在「留言审核」增加「全部 / 待回复 / 已回复」快捷切换与状态徽章，在「用户管理」增加「全部 / 管理员 / 普通用户」角色筛选。
    - 响应式适配：640px 以下移动端 KPI 与骨架屏自动切换为 2 列网格，无横向溢出。
- **验收结果**：`py_compile` & `ast.parse`（45 个 Flask 路由端点）通过；全站 10 模板 `url_for()` 死链审计 0 异常；8 段内联 `<script>` 全部通过 `node --check`；`admin.html` 全 6 个选项卡（含 XSS 转义与空状态）渲染测试及 SQLite 聚合查询测试全部通过。
- **下一轮建议**：
  1. 为 `/scripts` 增加脚本分类快捷计数徽章与作者维度筛选，提升多脚本浏览效率。
  2. 为 `/auth` 登录/注册页增加实时密码强度指示与表单内联校验反馈，完善未登录入口体验。
  3. 为全站补充动态 SEO Meta / Open Graph 标签与 `/sitemap.xml` 自动生成，提升搜索引擎收录与链接分享卡片观感。

---

## v2.7.0 — 账号中心反馈追踪与个人概览闭环（2026-12-23）
- **核心痛点**：`app.py` 的 `/account` 路由每次都会查询当前用户的 `my_messages`（最近 20 条留言反馈）并传入模板，但 `templates/account.html` 从未渲染它们；用户在留言板提交 Bug 反馈或功能建议后，无法在个人中心集中追踪官方回复状态，也缺少个人脚本累计下载等概览数据与异步刷新能力。
- **变更内容**：
  - **后端（`app.py`）**：
    - `account()` 新增计算并传入 `my_scripts_downloads`（名下脚本累计下载）、`my_messages_total`（累计留言数）与 `my_replied_count`（已获官方回复数）。
    - 新增 `GET /api/v1/account/activity`（`@login_required`）个人动态接口，返回当前用户的统计概览、脚本列表及反馈/官方回复列表（仅限本人数据，零敏感字段泄露）。
  - **前端（`templates/account.html`）**：
    - 顶部新增 4 项高对比度个人数据概览卡片（已发布脚本、脚本累计下载、我的反馈留言、已获官方回复）与「刷新动态」按钮。
    - 新增「我的留言与官方回复」分区：支持客户端一键按「全部 / 已回复 / 待回复」筛选，展示分类标签、回复状态徽章、高对比度官方回复高亮框（复用与留言板一致的左侧强调线与 `--accent-soft` Token）、带确认弹窗的删除操作以及引导前往留言板的空状态。
    - 完整覆盖默认态、悬停/激活态、Skeleton + Spinner 加载态（含 `reqSeq` 竞态保护与 `aria-busy`）、空状态及可重试错误态，并在 640px 以下移动端自动切换为 2 列网格与换行布局，无横向溢出。
- **验证结果**：`py_compile` & `ast.parse`（44 路由端点）通过；全站 10 模板 `url_for()` 死链审计 0 异常；7 段内联 `<script>` 全部通过 `node --check`；`account.html` 完整数据/XSS 转义/空状态/唯一管理员边界渲染测试与 SQLite 聚合查询测试全部通过。

---

# ITERATION_LOG

记录 AutoLua（MoonClicker）自托管分发与脚本平台的每次闭环迭代。

## [2026-12-23] v2.6.0 - 全局增强型拖拽上传组件与前端文件预检闭环
- **优先级与痛点**：
  - **P1（核心交互质感升级）+ P2（上传预检防踩坑闭环）**：全站 4 处核心上传入口（脚本广场发布/更新 `.zip`、管理后台上传 APK 与扩展资源）此前均为原生未定制的 `<input type="file">`，无拖拽反馈、无已选文件体积展示与一键清除，更缺少前端类型与体积预检——用户若误选超限文件或错误格式，需白白上传至服务端才触发 413/400 报错。
- **闭环改动清单**：
  - `templates/base.html`：为 `<body>` 注入 `data-max-upload-mb="{{ max_upload_mb }}"`，实现统一 Design Tokens 风格的渐进增强拖拽上传组件（`.dz-wrap` / `.dz-box`），自动增强全站所有 `<input type="file">`：
    - **全状态覆盖**：默认态（图标 + 格式/体积提示）、悬停与拖拽高亮态（`.is-dragover`）、已选通过态（文件名防溢出 + 格式化体积 + 校验通过提示 + 更换/清除按钮）、错误态（拦截 0 B 空文件、不支持的后缀与超限体积，内联 `role="alert"` 明确报错并自动清空无效文件）与上传加载态（提交时展示内联 Spinner 与“正在上传文件，请勿关闭页面…”）。
    - **无障碍与兼容细节**：支持键盘 `Tab` 聚焦与 `Enter`/`Space` 唤起选择；接管隐藏原生输入框的 `required` 属性为 `data-dz-required`，彻底避免浏览器控制台 `invalid form control is not focusable` 警告，同时保留无 JS 环境降级可用性。
  - `templates/admin.html` & `templates/scripts.html`：为 APK 上传、扩展上传、新脚本发布与脚本替换压缩包 4 处文件输入框补充精准的 `data-hint` 场景文案。
- **验收结果**：
  - 静态与语法检查：`py_compile`、`ast.parse` 0 报错；`node --check` 校验全站 6 处内联 `<script>` 0 语法错误；全部 10 个 Jinja2 模板编译 0 报错。
  - 路由与死链审计：全部 10 个模板中的 `url_for()` 引用与 `app.py` 42 个视图函数 100% 匹配，无 404/BuildError。
  - 模板渲染验证：脚本广场与管理后台（APK/扩展标签页）均正确输出 `data-max-upload-mb`、场景 `data-hint` 与 `.dz-box` 组件结构。
- **下一轮建议**：
  1. **账号中心反馈追踪闭环**：渲染 `app.py` 在 `/account` 已查询但未展示的 `my_messages`，让已登录用户在个人中心一站式查看自己提交的留言与官方回复状态。
  2. **运维可观测性与站点细节**：新增 `/healthz` 健康检查端点与 `Dockerfile` `HEALTHCHECK`，补全 OpenGraph / Meta 描述标签与自定义 SVG Favicon。
  3. **后台数据统计概览**：在管理后台顶部增加精简的站点核心指标条（总下载量、待回复留言数、存储占用概览），便于日常巡检。

## [2026-12-23] v2.5.0 - 留言板升级为「反馈与留言中心」（分类筛选 + 官方回复 + 草稿保留）
- **优先级与痛点**：
  - **P1（核心业务页体验重构）+ P2（反馈工单闭环）**：`/guestbook` 此前是唯一尚未重构的前台核心页面：访客提交 Bug 或功能建议后，管理员只能删除无法回复，形成反馈断层；列表不支持按分类、关键词或“已回复”筛选；表单缺少字数实时统计，且触发 10 秒防刷限流时直接重定向会丢失用户已输入的全部内容。
- **闭环改动清单**：
  - `app.py`：`init_db()` 对 `guestbook` 表实施平滑增量迁移（自动补齐 `category`、`admin_reply`、`replied_at`、`replied_by` 列，100% 兼容旧库）；新增 `GUESTBOOK_CATEGORIES` 与 `_query_guestbook()` 支持关键词、分类与 `replied=1` 筛选；限流或校验拦截时通过 `session["gb_draft"]` 保留草稿并回填；新增 `POST /guestbook/<id>/reply`（管理员官方回复/编辑/清空）及脱敏公开接口 `GET /api/v1/guestbook`（不暴露 `contact` 与 `ip_hash`）。
  - `templates/guestbook.html`：按统一 Design Tokens 全面重构，新增统计胶囊（全部留言、官方已回复）、实时刷新按钮、分类选择、实时字数计数器（`0 / 1000`，>=900 字高亮预警）与草稿自动回填；新增 URL 同步搜索栏、「仅看官方已回复」筛选胶囊与分类 Tab；展示高对比度官方回复引用卡片与管理员折叠回复表单；完整覆盖**默认态、悬停/激活态、加载态（Skeleton 骨架屏 + 按钮 Spinner + 请求序号防连点）、空状态（无留言 / 筛选无结果分流）与错误态（刷新失败内联提示 + 重试按钮）**。
  - `templates/admin.html`：后台「留言审核」标签页同步展示留言分类、现有官方回复与内联折叠式回复表单，并补充「查看前台留言板」快捷入口。
- **验收结果**：
  - 静态与语法检查：`py_compile`、`ast.parse` 0 报错；`node --check` 校验全站 6 处内联 `<script>` 0 语法错误；全部 10 个 Jinja2 模板编译 0 报错。
  - 路由与死链审计：全部 10 个模板中的 `url_for()` 引用与 `app.py` 42 个视图函数 100% 匹配，无 404/BuildError。
  - 边界与安全自测：单元测试验证旧表平滑迁移、分类/关键词/已回复筛选、含 `<script>` 的 XSS 转义、草稿回填及访客/管理员/空库渲染，全部通过。
- **下一轮建议**：
  1. **运维可观测性与站点细节**：新增 `/healthz` 健康检查端点与 `Dockerfile` `HEALTHCHECK`，补全 OpenGraph / Meta 描述标签与自定义 SVG Favicon。
  2. **上传交互体验升级**：为脚本广场与后台 APK/扩展上传区升级拖拽上传区域、前端文件类型与体积预检及真实上传进度条。
  3. **账号中心增强**：在 `/account` 的「我的留言」区展示个人历史留言及官方回复状态，形成用户侧反馈追踪闭环。

## [2026-12-23] v2.4.0 - 扩展资源中心（`/extensions`）体验重构 + 单扩展增量校验接口（`/api/v1/extensions/<slug>`）
- **优先级与痛点**：
  - **P1（核心业务页体验重构）+ P2（客户端增量校验接口闭环）**：扩展资源页此前仍停留在初版简陋形态，缺少统计概览、排序筛选、实时刷新与错误重试，且将 64 位 SHA-256 裸露在卡片正文导致移动端拥挤；同时 AutoLua 客户端缺少单扩展元数据查询接口，下载大模型前无法低成本校验版本或哈希是否变更，页面也缺少开箱即用的集成拉取片段。
- **闭环改动清单**：
  - `app.py`：抽离 `_query_extensions()` 使 `GET /extensions` 与 `GET /api/v1/extensions` 同步支持 `q`（名称/slug/用途）与 `sort`（`newest` 更新时间 / `downloads` 拉取次数 / `size` 文件大小），并在列表 JSON 中补充 `total`、`totalAll`、`totalDownloads` 与 `metaUrl`；新增 `GET /api/v1/extensions/<slug>` 公开元数据接口（不存在返回 404 JSON）。
  - `templates/extensions.html`：按统一 Design Tokens 全面重构，新增页头统计胶囊（扩展总数、累计拉取）、实时刷新按钮、管理员直达上传入口与 URL 同步排序筛选栏；扩展卡片移除裸露哈希并新增可折叠「客户端集成与 SHA-256 校验」面板，内置 `GET /api/v1/extensions/<slug>`、`SHA-256`、`curl` 下载校验命令与 `AutoLua / Lua` 增量拉取代码片段（均支持一键复制）；完整覆盖**默认态、悬停/激活态、加载态（Skeleton 骨架屏 + 刷新按钮 Spinner + 请求序号防连点）、空状态（无数据 / 搜索无结果分流）与错误态（刷新失败内联提示 + 重试按钮）**。
  - `templates/index.html` & `templates/admin.html`：首页客户端 API 列表补充 `GET /api/v1/extensions/<slug>`；后台扩展列表区补充「查看前台扩展资源」快捷入口。
- **验收结果**：
  - 静态与语法检查：`py_compile`、`ast.parse` 0 报错；`node --check` 校验全站 5 处内联 `<script>` 0 语法错误；全部 10 个 Jinja2 模板编译 0 报错。
  - 路由与死链审计：全部 10 个模板中的 `url_for()` 引用与 `app.py` 40 个视图函数 100% 匹配，无 404/BuildError。
  - 功能与边界自测：单元测试覆盖 `_query_extensions()` 三维排序与关键词过滤，以及含 `<script>` 的 XSS 转义与空库/筛选无结果渲染，全部通过。
- **下一轮建议**：
  1. **运维可观测性与站点细节**：新增 `/healthz` 健康检查端点与 `Dockerfile` `HEALTHCHECK`，补全 OpenGraph / Meta 描述标签与自定义 SVG Favicon。
  2. **上传交互体验升级**：为脚本广场与后台 APK/扩展上传区升级拖拽上传卡片、前端文件类型/体积实时预检与上传进度反馈。
  3. **匿名留言板交互升级**：为 `/guestbook` 增加关键词检索、字数实时计数与提交冷却倒计时提示，避免触发 10 秒限流导致意外重填。

## [2026-12-23] v2.3.0 - `Ctrl+K` 全局聚合实时搜索面板（`/api/v1/search` + 全键盘导航）
- **优先级与痛点**：
  - **P2（核心高频缺失）+ P1（全局导航交互升级）**：顶部导航栏显眼的 `搜索… Ctrl K` 入口此前只能过滤 6~7 条静态页面链接，输入 APK 版本号、扩展 slug 或脚本关键词时无法展示真实数据，且不支持 `↑` / `↓` 键盘切换与 `Enter` 选中跳转，按回车仅会硬跳脚本广场搜索。
- **闭环改动清单**：
  - `app.py`：新增 `_search_all()` 与 `GET /api/v1/search?q=<keyword>&limit=<1..10>` 公开聚合搜索接口，在单次 SQLite 连接中跨表检索 `apks`（版本号/架构/更新日志）、`scripts`（名称/简介/作者/分类，直达 `/scripts?inspect=<id>` ZIP 透视器）与 `extensions`（名称/slug/说明），自带关键词长度截断（80 字符）与分页上限保护。
  - `templates/base.html`：全面重构 `Ctrl+K` 快捷搜索弹窗（严格复用 Design Tokens、明暗双主题一致、移动端无横向溢出）：新增 180ms 防抖实时检索、分组结果展示（脚本广场 / 版本中心 / 扩展资源 / 快捷导航）、全键盘导航（`↑`/`↓`/`Home`/`End`/`Enter`/`ESC` + 鼠标悬停同步高亮与自动滚动）；完整覆盖**默认态、悬停/激活态、加载态（顶部 Spinner + 3 行 Skeleton 骨架屏 + `AbortController`/递增序号防竞态）、空状态（全站无匹配时提供三端快捷跳转）与错误态（接口异常内联提示 + 重试按钮）**，并补充 `combobox`/`listbox`/`liveAnnouncer` 无障碍支持。
  - `templates/index.html`：在首页「客户端拉取 API」列表中补充 `GET /api/v1/search?q=<keyword>`。
- **验收结果**：
  - 静态与语法检查：`py_compile`、`ast.parse` 0 报错；`node --check` 校验全站 4 处内联 `<script>` 0 语法错误。
  - 路由与死链审计：全部 10 个模板中的 `url_for()` 引用与 `app.py` 39 个视图函数 100% 匹配，无 404/BuildError。
  - 功能与边界自测：单元测试覆盖空查询、跨表聚合匹配（APK/脚本/扩展）、80 字符截断、分页边界、无结果空态及 Jinja2 模板渲染（访客/管理员），全部通过。
- **下一轮建议**：
  1. **运维可观测性与站点细节**：新增 `/healthz` 健康检查端点与 `Dockerfile` `HEALTHCHECK`，补全 OpenGraph / Meta 描述标签与自定义 SVG Favicon。
  2. **上传交互体验升级**：为脚本广场与后台 APK/扩展上传区升级拖拽上传卡片、前端文件格式/体积实时预检与真实进度反馈。
  3. **扩展资源中心增强**：为 `/extensions` 补充按下载量/更新时间排序、客户端拉取代码片段（`curl` / Lua HTTP 示例）一键复制与 SHA-256 折叠校验区。

## [2026-12-23] v2.2.0 - 脚本 ZIP 包在线透视器（目录树 + 代码/README 预览）与首页动态脚本闭环
- **优先级与痛点**：
  - **P2（核心高频缺失）+ P1（首页动态闭环补全）**：用户在脚本广场（`/scripts`）此前只能看到一句话简介并“盲盒下载” `.zip` 压缩包，无法在下载前查看包内文件结构、`.lua` 源码或 `README.md`，也不支持按下载量排序与 SHA-256 校验；同时 `app.py` 首页已查询 `recent_scripts` 却未在 `index.html` 渲染，且首页统计胶囊仅“APK 存档”可点击跳转。
- **闭环改动清单**：
  - `app.py`：抽离 `_query_scripts()` 让 `GET /scripts` 与 `GET /api/v1/scripts` 同步支持 `q`、`category`、`sort`（最新更新 / 最多下载）；新增 `GET /api/v1/scripts/<id>/inspect`（安全解析 ZIP 文件树、统计 `.lua` 与文件数、自动优选 `README` 或入口 `.lua` 默认预览，防路径穿越、防 `__MACOSX` 杂项与防超限内存读取）及 `GET /api/v1/scripts/<id>/file?path=...`（按需预览任意安全文本文件，24 KB 截断提示、二进制/图片文件友好识别）。
  - `templates/scripts.html`：升级顶部统计胶囊与 URL 同步排序筛选栏；卡片新增「预览内容」、「复制链接」与可折叠 `SHA-256` 校验区；新建响应式原生 `<dialog>` ZIP 透视器（桌面双栏文件树 + 代码预览 / 移动端上下堆叠），完整覆盖**默认态、悬停/激活态、加载态（Skeleton 骨架屏 + 切换文件 Spinner + 防连点竞态序号）、空状态（无文本文件 / 二进制图片提示）与错误态（接口失败/压缩包损坏提示 + 重试按钮）**，并支持 `?inspect=<id>` 深链直达。
  - `templates/index.html` & `templates/base.html`：将首页 5 个统计胶囊全部升级为可点击跳转链接并统一悬停态；新增「最新社区脚本」3 列动态卡片区（带预览直达与一键下载，空库显示发布引导）；在客户端 API 展示区补全 `GET /api/v1/scripts/<id>/inspect`。
  - `templates/admin.html` & `templates/account.html`：在后台脚本管理表与个人「我发布的脚本」表中补充「预览」直达入口。
- **验收结果**：
  - 静态与语法检查：`py_compile`、`ast.parse` 0 报错；`node --check` 校验全站 4 处内联 `<script>` 0 语法错误。
  - 路由与死链审计：全部 10 个模板中的所有 `url_for()` 引用与 `app.py` 38 个视图函数 100% 匹配，无 404/BuildError。
  - 边界与安全自测：单元测试覆盖路径穿越拦截、超大文件 24 KB 截断、伪装 `.lua` 二进制检测、纯图片压缩包空预览态、SQLite 排序与筛选，以及含 `<script>` 的 Jinja2 XSS 转义与空库渲染，全部通过。
- **下一轮建议**：
  1. **`Ctrl+K` 全局聚合实时搜索**：新增 `/api/v1/search?q=` 接口，支持在快捷面板中防抖检索 APK 版本、脚本广场与扩展资源，支持上下方向键与回车直达。
  2. **运维可观测性与站点细节**：新增 `/healthz` 健康检查端点与 `Dockerfile` `HEALTHCHECK`，补全 OpenGraph / Meta 描述标签与自定义 SVG Favicon。
  3. **脚本发布体验增强**：为脚本广场与后台上传区补充拖拽上传交互、实时文件大小校验与上传进度反馈。

## [2026-12-23] v2.1.0 - 版本发布与下载中心（`/releases`）全链路闭环 + 局域网 HTTP 剪贴板兼容修复
- **优先级与痛点**：
  - **P2（核心缺失功能）+ P0（局域网静默失效缺陷）**：作为软件分发官网，首页虽展示 `APK 存档` 计数，但普通访客缺少公开的历史版本与更新日志入口，无法按架构（如 `arm64-v8a` / `x86_64` / `x86`）或构建类型（`release` / `debug`）筛选、回退旧版或校验 SHA-256；后台上传表单也缺少 `x86` / `x86_64` 架构选项。
  - 同时，原全局 `[data-copy]` 复制逻辑直接依赖 `navigator.clipboard`，在自托管局域网 HTTP 环境（非 HTTPS）下会静默失效。
- **闭环改动清单**：
  - `app.py`：新增 `GET /releases` 版本中心页面路由与 `GET /api/v1/apks` 公开 JSON 接口，支持 `q`（关键词）、`abi`、`build_type`、`sort`（最新发布 / 下载次数）四维筛选与排序；增强 `GET /api/v1/latest-apk` 支持可选 `?abi=` 参数（向后完全兼容）。
  - `templates/releases.html`：新建版本中心页面，严格复用 Design Tokens（明暗双主题一致、高对比度极简排版），包含最新推荐版本卡片、URL 同步筛选栏、垂直版本时间线、可折叠 SHA-256 哈希与 `sha256sum` 一键校验命令；覆盖 **默认态、悬停/激活态、加载态（Skeleton 骨架屏 + 按钮旋转动画）、空状态（无数据 / 筛选无结果分流）、错误态（实时刷新失败内联提示与重试按钮）**，并完成移动端响应式适配。
  - `templates/base.html`：在顶部主导航、页脚及 `Ctrl+K` 快捷面板接入 `版本中心` 入口；为 `Ctrl+K` 面板增加输入实时过滤；重构 `[data-copy]` 复制逻辑，增加非 HTTPS 环境的 `textarea + execCommand('copy')` 降级与失败反馈，并暴露 `window.bindAutoLuaCopyButtons` 供异步刷新节点复用。
  - `templates/index.html`：打通首页 Hero 按钮、`APK 存档` 统计胶囊、快速上手说明、客户端 API 列表（补充 `GET /api/v1/apks`）及最新版本卡片中的版本中心与 SHA-256 复制入口。
  - `templates/admin.html`：在 APK 上传表单补全 `x86_64`、`x86` 架构选项，并在 APK 列表区新增“查看前台版本中心”快捷入口。
  - `.env.example`：补齐 `README.md` 引用的环境变量示例文件。
- **验收结果**：
  - Python 静态/字节码检查：`py_compile` 与 `ast.parse` 0 报错。
  - 路由与死链审计：扫描全部 10 个模板中的所有 `url_for()` 引用，100% 匹配 `app.py` 已定义视图函数，无 404/BuildError。
  - 模板与边界自测：使用 Jinja2 引擎渲染有数据、空库（管理员/访客）、筛选无结果及含 `<script>` 的 XSS 测试用例全部通过；SQLite 查询逻辑验证通过。
  - 前端脚本语法：`node --check` 校验 `base.html` 与 `releases.html` 全部内联脚本 0 语法错误。
- **下一轮建议**：
  1. **首页动态内容与脚本详情闭环**：在首页真正渲染 `app.py` 已查询但未展示的 `recent_scripts` 最新脚本卡片，并为脚本广场增加 ZIP 包内文件树/README 预览与排序（最新/下载最多）。
  2. **Ctrl+K 全局聚合实时搜索**：新增 `/api/v1/search?q=` 接口，让 `Ctrl+K` 弹窗直接实时检索 APK 版本、脚本广场与扩展资源，支持上下方向键与回车直达。
  3. **API 与部署可观测性增强**：新增 `/healthz` 健康检查端点与 `Dockerfile` `HEALTHCHECK`，同时完善站点 OpenGraph / Meta 描述标签与自定义 SVG Favicon。
