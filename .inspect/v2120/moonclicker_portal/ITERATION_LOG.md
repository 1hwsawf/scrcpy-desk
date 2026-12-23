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
