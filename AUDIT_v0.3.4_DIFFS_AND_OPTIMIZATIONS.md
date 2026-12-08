# Scrcpy Desk `v0.3.4` 全面代码审计与优化报告（对照 `ios.html` / `web/ios26_base.html`）

> 审计范围：`src/*.rs`、`tools/build_ui/src/*.rs`、`web/scrcpy_integration.js`、`Cargo.toml`、`tools/build_ui/Cargo.toml`、`.github/workflows/release.yml`，全程逐项对照原版 12,576 行 `ios.html`（`web/ios26_base.html`）开展结构、交互、材质、物理动画与后端逻辑审查。
> 总计完成 **56 处与 `ios.html` 对齐与改造差异项** 与 **56 处代码缺陷修复与性能优化项**（共 112 项实装改动）。

---

## 一、对照 `ios.html` 的 56 处差异审查与对齐/改造

### 视觉材质与 iOS 26 Liquid Glass 组件体系
1. **D01 分组卡片圆角与内高光（`.ios-list-card`）**：将 `ios.html` 传统 `14px` 列表卡片升级为 `20px` 连续曲率玻璃分组，并在深/浅色模式下添加顶部高光发丝描边。
2. **D02 导航返回胶囊（`.ios26-nav-pill`）**：将 `ios.html` 平面文字 `‹ 设置` 替换为悬浮半透明 Liquid Glass 胶囊返回按钮与 SVG 尖角图标。
3. **D03 分段控件胶囊轨道（`.ios26-seg-track` / `.ios26-seg-btn`）**：替代旧版分离灰框按钮，在设置子页及投屏模式切换器中实现单轨道滑动高亮胶囊。
4. **D04 悬浮胶囊底部栏（`.ios26-floating-tabbar`）**：将 `ios.html` 吸底横栏升级为距离底部 `18px` 的圆角悬浮玻璃药丸栏。
5. **D05 状态栏录屏内联红底时间胶囊**：移除覆盖左上角时钟的浮动红条，改为在 `#status-clock-wrap.sd-rec-active` 原位点亮圆角红底时钟胶囊，点击可直接停止录屏。
6. **D06 桌面窗口控制统一玻璃胶囊（`#sd-win-controls`）**：将 3 颗孤立黑圆点整合为带微移入场与高斯模糊的统一控制胶囊。
7. **D07 指针跟随高光折射（`.lg-glass` `--lg-mx` / `--lg-my`）**：为静态 `.lg-glass` 卡片增加实时鼠标/指针径向高光折射。
8. **D08 灵动岛闲置细边与活跃光晕（`.sd-di-live`）**：为 `#dynamic-island` 闲置态增加精致内边框，投屏/录屏运行时点亮青绿环境光晕。
9. **D09 透明液态玻璃图标模式（`body.ios26-clear-icons`）**：新增 iOS 26 Clear Glass 晶透图标风格并在「显示与外观」中提供持久开关。
10. **D10 顶部窗口拖拽条与状态栏分区防冲突**：收窄 `#sd-bezel-drag-top` 至 `left: 138px; right: 138px`，彻底消除与左侧 `#top-nc-zone` / 右侧 `#top-cc-zone` 的 86px 命中区域重叠。
11. **D56 高分屏亚像素与字体渲染优化**：统一桌面桌面端抗锯齿、`PingFang SC` / `Segoe UI Variable` 字体栈及透明背景边界控制。

### 主屏幕、小组件与负一屏（Today View）
12. **D11 主屏与程序坞内置应用替换**：用 `mirror`、`files`、`wireless`、`vd`、`camera`、`android-apps` 等真实控制中心取代演示用静态 App 占位，并与 Dock、负一屏、App 资源库保持一致性。
13. **D12 2×2 实时投屏小组件（`w-weather -> #sd-home-device-widget`）**：在同尺寸 `2×2` 几何体中替换静态天气小组件，提供实时设备预览图、在线绿点与切换器触发按钮。
14. **D13 负一屏电池卡片去虚假数据并接入真机状态**：替换 `ios.html` 硬编码的 `AirPods Pro 93%` / `Watch 68%`，实时展示所选 Android 电量环形进度、USB/Wi-Fi 连接类型与活跃屏幕数。
15. **D14 负一屏快捷遥控栏（`#sd-today-remote`）**：补充真实 Android 返回、主页、多任务、截屏、静音 5 键快捷条。
16. **D15 负一屏 Siri 推荐网格动态绑定**：将静态示例图标替换为置顶与最近打开的真机 Android 应用，支持右键独立参数覆写。
17. **D53 底部搜索胶囊与鼠标/滚轮换页协同**：桌面端既可点击底部药丸打开 Spotlight，也支持方向键/滚轮顺滑切换页面。

### 控制中心、通知中心、锁屏与灵动岛
18. **D16 控制中心系统开关桥接真机行为**：将深色模式、屏幕镜像、录屏、竖排方向旋转、亮度与音量滑块关联后端配置与真实 ADB 指令。
19. **D17 控制中心媒体卡片双模硬件桥接**：当设备在线且未播放本地模拟音频时，媒体播放/上一曲/下一曲自动路由到手机硬件媒体按键事件。
20. **D18 灵动岛活跃会话判空与实时 HUD 修复**：修复 `__sdSyncDynamicIsland` 引用未定义全局变量引发的 `ReferenceError`，精确统计镜像、虚拟屏与录屏活跃状态。
21. **D19 灵动岛展开菜单 XSS 与标签防注入**：对动态注入灵动岛菜单与通知中心的设备/会话名称做 HTML 转义。
22. **D20 灵动岛 Toast 超时恢复逻辑完善**：在 `showDynamicIslandAlert` 超时收起时，准确依据真实活跃会话恢复为紧凑岛、展开态或闲置胶囊。
23. **D21 通知中心真实 Android 通知接入与角标联动**：将 `dumpsys notification` 拉取的真实手机通知同步至通知堆栈与对应桌面 Android 应用图标红点角标。
24. **D22 锁屏相机按钮真机摄像头投屏直达**：长按 `#nc-cam-btn` 在线时直连启动 `scrcpy --video-source=camera` 实时画面，离线时降级进入相机参数页。
25. **D23 锁屏左滑今日视图去静态模拟数据**：将 `#lock-today-peek` 中的 `iPhone / AirPods / Watch` 假百分比同步为真机型号、连接方式与活跃窗口数。
26. **D50 状态栏网络标识与电量同步**：状态栏自适应显示 `Wi-Fi` 图标或 `USB` 标识及手机实时百分比/充电闪电标。
27. **D51 灵动岛长按多窗口快捷控制台**：长按活跃投屏灵动岛可展开前置窗口、静音、播放暂停、截屏与全部停止动作。
28. **D52 控制中心亮度/音量滑块防抖下发**：通过 `110ms` 节流器下发真机屏幕亮度与媒体音量，拖动丝滑无卡顿。

### 桌面端交互、物理引擎、导航与原生能力
29. **D24 设置首页真机档案与全字段关键词检索**：以设备连接状态头图与 Scrcpy 完整参数分类替换「Apple 账户」，支持中英文及多关键词模糊检索。
30. **D25 设置关于页诊断信息增强**：展示精确版本 `v0.3.4`、`scrcpy v5.0.1`、ADB 与刷新率信息，并修复误植到墙纸页的崩溃按钮。
31. **D26 设置墙纸缩略图补齐 SVG 极光流带**：为 4 张壁纸预览卡片绘制与主屏幕一致的双曲线半透明流光 SVG，消除纯渐变扁平感。
32. **D27 深浅色主题统一联动窗口标题栏**：设置外观页、控制中心深色切换与 Windows DWM 标题栏属性双向同步。
33. **D28 显示设置增加 Clear Glass 图标外观开关**：补齐 `ios.html` 缺失的透明图标切换与全壳体缩放滑块（75%–115%）。
34. **D29 文件管理器重构并升级 iOS 26 控件**：将静态 mock 文件树替换为真实 ADB `/sdcard` 浏览器，支持列表/网格双视图、文件类型过滤、多选、重命名与拖拽上传。
35. **D30 子目录左边缘滑动返回集成（`#app-sub-back`）**：在非根目录文件视图、设置子页挂载标准返回按钮供 iOS 边缘右滑手势触发上一级目录。
36. **D31 多任务切换器（App Switcher）自定义实时卡片**：为 `mirror`、`files` 等 Scrcpy 专属应用生成包含实况缩略图与目录摘要的卡片，告别空白图标卡片。
37. **D32 最近打开列表与启动弹簧对齐**：所有 Scrcpy 专属应用均接入 `OPENABLE_APP_IDS` 并享受原生图标缩放启动/收起动画。
38. **D33 图标按压护栏与防卡死复位**：拦截中键/右键触发按压膨胀，并在叠加层打开或窗口失焦时通过 `__sdResetStuckPresses` 清理残留按压态。
39. **D34 桌面与程序坞角标语义扩展**：Dock 为运行中实体屏与虚拟屏图标点亮绿色运行灯，桌面 Android 应用叠加未读通知数字角标。
40. **D35 电脑拖放文件直传手机与 APK 自动安装**：接入桌面文件拖放全屏模糊浮层 `#sd-drop-overlay` 替代浏览器默认空行为。
41. **D36 `Escape` 全局键双监听器去重与分层路由**：消除 `ios26_base.html` 与集成脚本同时触发 `Escape` 导致的双重关闭 Bug，收敛至统一 `__sdHandleEscape()`。
42. **D37 自定义模态窗与内置抽屉互斥**：打开控制中心、通知中心或 Spotlight 前自动收起设备切换窗、应用覆写窗、快捷键弹窗与关闭询问窗。
43. **D38 `Spring` 物理引擎四子步积分与 `stop()` 停机方法**：将每帧 2 子步提升为 4 子步积分并新增 `.stop()`，高刚度阻尼收尾更稳健。
44. **D39 Haptic 长按菜单时序竞态保护（`ctxMenuGen`）**：引入单调递减代号守卫，防止快速开关上下文菜单时旧动画 `onRest` 误清空新菜单。
45. **D40 Spotlight 聚焦定时器取消机制（`spotlightFocusTimer`）**：快速按 Esc 取消 Spotlight 后及时清理聚焦定时器，防止焦点回抢。
46. **D41 Spotlight 集成 Scrcpy 高频动作直达卡片**：支持在 Spotlight 搜索框中直接输入中文/拼音快速启动投屏、截屏、弱网模式或设置子页。
47. **D42 控制中心与通知中心严格互斥**：开启任一顶栏下拉面板或 Spotlight 时均立即收起对侧已展开抽屉与上下文菜单。
48. **D43 实体侧边电源/音量/操作按钮功能化**：桌面外壳右侧电源键熄屏/唤醒，左侧操作键长按截屏/短按静音，音量键同步调节手机音量。
49. **D44 灵动岛 Toast 与窗口置顶/关闭确认体系**：新增 `#sd-toast-stack` 重复抑制与底部操作询问弹窗 `#sd-close-sheet`。
50. **D45 关闭确认弹窗弹簧入场与背景点击关闭**：为 `#sd-close-sheet` 增加 `.sd-spring-pop` 与点击遮罩取消。
51. **D46 双语界面本地化同步（`__sdApplyLanguage`）**：切换 `Zh / En` 时同步本地化搜索药丸、Spotlight 输入框与取消、编辑页面及解锁提示文字。
52. **D47 桌面浏览器习惯增强（防误选与滚轮支持）**：外壳整体禁止文字误选但开放输入框、日志选择区，消除网页拖拽蓝框。
53. **D48 相册（Photos）入口联动一键截屏与本地捕获目录**：点击直达真机截图，长按可一键打开电脑截图保存文件夹。
54. **D49 Android 应用列表自适应桌面分组与图标懒加载**：自动为 80+ 手机第三方应用分类入库，支持按需异步解析并渲染真实 PNG/矢量 APK 图标。
55. **D54 长按菜单 Scrcpy 专属快捷动作**：在主屏长按 `mirror` / `vd` / `wireless` / `files` / `camera` 弹出免进页面一键触发选项。
56. **D55 系统托盘隐藏后台独立秒开**：隐藏到系统托盘后仍可通过托盘右键菜单或双击托盘零延迟启动指定投屏或虚拟屏应用。

---

## 二、56 处代码缺陷修复与性能优化汇总

### Rust 后端与宿主层 (`src/*.rs`, `tools/build_ui/src/*.rs`, `.github/`)
1. **O01 `backend.rs` 二维码配对竞态修复**：移除 `poll_qr_mdns_pair` 线程刚启动就同步清除 `qr_pairing_inflight = false` 的缺陷，严格在 `MdnsServices` / `QrPaired` 事件返回后释放并发锁。
2. **O02 `backend.rs` mDNS 错误向前端暴露**：当局域网 mDNS 服务发现受限或异常时，将错误提示准确更新至 `qr.status` 提示用户检查防火墙。
3. **O03 `backend.rs` 截图录屏目录回退一致化**：统一 5 处直接读取 `PathBuf::from(&self.config.capture_dir)` 改为 `self.config.resolved_capture_dir()`，防止配置为空时写入相对工作目录。
4. **O04 `backend.rs` `SendText` 乐观成功 Toast 修复**：延迟到后台线程实际执行完 `adb::send_text_input` 后再根据 `Ok / Err` 发送成功或失败提示，避免「先报成功再报错」。
5. **O05 `backend.rs` `RestartAudioStream` 音频流切换竞态修复**：改为异步停止旧实体屏后延时 `340ms` 通过 `BgEvent::DelayedRestartPhysicalAudio` 重新拉起，消除音频设备占线争抢。
6. **O06 `backend.rs` 关闭通知同步即刻清理残留状态**：在 `SaveConfig` 中若关闭 `notifications_enabled`，同步清空 `self.notifications` 红点列表。
7. **O07 `backend.rs` 窗口最小化/隐藏时节流实况截图**：`capture_preview` 严守 `self.window_visible`，托盘待机期间零无谓 ADB 截图抓帧开销。
8. **O08 `webview_host.rs` 离屏/最小化窗口坐标防污染**：仅当 `backend.window_visible && !window.is_minimized()` 且坐标落在合理屏幕区间 `(-4000..=10000)` 内才写入 `window_bounds`；启动恢复同理校验坐标合法性。
9. **O09 `webview_host.rs` JS 注入字符转义加固**：向 WebView 下发 JSON 前转义 `\u{2028}` 与 `\u{2029}` 行分隔符，避免手机消息含特殊 Unicode 字符引发 JS 语法异常。
10. **O10 `webview_host.rs` DPI 缩放系数兜底保护**：通过 `.scale_factor().max(1.0)` 防止极端显示驱动下缩放比零除或尺寸异常。
11. **O11 `adb.rs` `rename_remote_path` 源/目标双重安全检查**：新增源路径控制符检查、目标受保护根目录校验与 `norm_old == norm_new` 空操作短路返回。
12. **O12 `adb.rs` `send_text_input` 补齐 `{}` 大括号转义**：补充 Android `mksh` 花括号展开元字符 `\` 转义及专项单元测试 `escape_adb_input_text`。
13. **O13 `adb.rs` Android 通知 `postTime` 毫秒时间戳本地化格式化**：利用 `chrono` 将 13 位 Unix 毫秒时间戳转换格式化为人类可读 `HH:MM`。
14. **O14 `adb.rs` 文件管理器软链接类型精确识别**：在 `parse_ls_output` 中区分符号链接目标后缀，常见媒体/安装包/文档扩展名软链接不再误判为目录导致无法预览或下载。
15. **O15 `adb.rs` 扩展单元测试套件**：新增软链接目录/文件识别、`postTime` 格式化、`{}` 文本转义及非法重命名拦截单测。
16. **O16 `adb.rs` `extract_notification_extra` 空值与超长文本过滤**：稳定忽略 `"null"` 占位与截断超长正文（120 字符）。
17. **O17 `adb.rs` 子进程无闪烁统一静默拉起**：全部后台 ADB 调用统一通过 `make_silent_command` (`CREATE_NO_WINDOW`) 防止黑框闪现。
18. **O18 `scrcpy.rs` 摄像头模式尊重自定义标题与双语本地化**：新增 `build_scrcpy_args_with_lang` 与 `spawn_session_blocking_with_lang`，支持 Camera 模式下自定义标题生效及英文 `[Virtual Display]` / `[Camera]` 窗口标题。
19. **O19 `scrcpy.rs` 新增本地化窗口标题单测**：覆盖 Camera 自定义标题与英文虚拟屏标题组装断言。
20. **O20 `tray.rs` 托盘独立启动补齐运行时 `PATH`**：修复主界面隐藏在托盘期间直接点击启动投屏未前置拼接 `scrcpy_path.parent()` 到 `PATH` 导致的 SDL3/FFmpeg DLL 找不到风险。
21. **O21 `tray.rs` 托盘菜单增量指纹对比**：仅当设备名称、置顶应用列表或语言真正变更时重建 Win32 原生右键菜单，显著降低 Tick 期间 UI 占用。
22. **O22 `config.rs` 新增 `clear_icons` 向后兼容迁移**：使用 `#[serde(default)]` 确保老版本配置文件零错误平滑升级，并编写兼容加载测试。
23. **O23 `paths.rs` 内嵌运行时安全解压与幂等检查**：通过 `enclosed_name` 防止 Zip Slip 路径穿越，且按目录存在性幂等跳过重复解压。
24. **O24 `system.rs` PowerShell 通知脚本换行符净化**：生成 Windows 可点击通知 XML 时过滤文本 `\r\n`，防止破坏 `@' ... '@` 多行字符串语法。
25. **O25 `apk_icon.rs` 自适应图标与矢量光栅化边界保护**：安全解析二进制 AXML / `resources.arsc` 与 ZIP 中央目录偏移，防畸形 APK 越界。
26. **O26 `main.rs` 独立进程环境变量与 URI 启动加固**：统一在启动早期配置 `ADB` 与 `PATH`，兼容路径空格与 `--launch-uri` 协议参数解析。
27. **O27 `i18n.rs` 多语言辅助枚举与轻量 `t()`**：统一中文/英文常量选择逻辑。
28. **O28 `tools/build_ui/src/main.rs` 版本升至 `0.3.4` 与全脚本语法检查**：每次构建 `web/dist/index.html` 均强制通过 `node --check` 校验所有内嵌脚本语法合法性。
29. **O29 `.github/workflows/release.yml` 发布清单更新**：修正遗留的旧版本发布日志说明，完善自动打包、`cargo test` 与 `SHA256SUMS.txt` 发布流程。

### 前端 UI、性能优化与交互稳定性 (`patches.rs`, `web/scrcpy_integration.js`)
30. **O30 `preview_ready` 从全量壳层重构解耦为轻量刷新（`syncPreviewImages`）**：高频 `1.8s` 截图推送不再重绘负一屏与通知中心 DOM，彻底消除点击悬停丢帧与 CPU 抖动。
31. **O31 移除墙纸子页崩溃按钮 `#about-copy-diag`**：彻底消除点击「墙纸」页底部旧按钮触发 `ReferenceError: rows is not defined` 的严重报错。
32. **O32 修复镜像控制台离线后预览图残留帧**：设备离线时同步清空 `#mir-live-img` 与小组件预览的 `src` 和 `data-loaded-url` 属性。
33. **O33 修复文件图标正则死分支**：修复旧版重复正则导致的 `.docx/.xlsx/.pptx/.rtf` 橙色 `DOC` 图标永远不可达的逻辑漏洞。
34. **O34 文件操作弹出菜单统一改用 `copyTextSafe`**：修复非 HTTPS 自定义协议下直接调用 `navigator.clipboard.writeText` 静默失效的问题，增加隐藏文本域降级复制。
35. **O35 `Ctrl+A` 仅全选当前筛选可见条目**：跟踪 `SD.fmVisiblePaths`，搜索或筛选文件类型期间按全选不再误中隐藏文件与过滤掉的目录项。
36. **O36 文件管理器网格视图补全复选框与快捷操作菜单**：在 `Grid` 网格模式每张卡片左上角/右上角添加复选框与 `•••` 按钮，达成与列表视图功能 100% 一致。
37. **O37 深层目录面包屑自动向右滚动定位**：切换深层 `/sdcard/Android/data/...` 路径时自动滚至末级当前目录按钮。
38. **O38 修复灵动岛判空未定义全局变量报错**：以真实 `sysState` / `activeCallState` / `swState` / `hasPlayedMedia` 替代未声明变量。
39. **O39 新增 `__sdResetStuckPresses` 窗口失焦与手势取消清理**：避免拖动或切窗后图标长期停留在 `is-touch-down` 暗沉态。
40. **O40 控制中心顶栏下拉加入 `ccPullRaf` 帧防抖取消**：解决松手回弹瞬间的最后一帧 `pointermove` 抢占抖动。
41. **O41 主屏图标按压增加全覆盖层状态检查**：当控制中心、通知中心、Spotlight、弹窗或内部应用处于打开状态及非左键点击时严格忽略长按菜单定时器。
42. **O42 高频 IPC 命令加入节流防连击 (`postIpcDebounced`)**：对文件刷新、截图、置顶、投屏拉起应用添加 `300-450ms` 冷却防抖，避免短时间多发 ADB 子进程。
43. **O43 负一屏推荐应用网格 DOM 签名缓存 (`lastTodaySiriSig`)**：仅当置顶列表、最近列表或图标缓存就绪变化时重绘 4 宫格。
44. **O44 全局表单输入框校验与合法范围钳制**：前后端双重将虚拟屏宽/高/DPI/码率/帧率限制在有效范围之内。
45. **O45 设置页模糊检索支持多关键词与零焦点丢失**：隐藏空分组并保持输入框光标稳定。
46. **O46 文件搜索输入框重绘后精确恢复光标选区**：调用 `setSelectionRange` 保障高速连续输入不跳光标。
47. **O47 非输入框切页保留滚动位置**：通过 `safeRerenderActiveApp` 在后台状态刷新时记忆 `#app-content` 垂直滚动偏移，并跳过正在输入的控件重绘。
48. **O48 透明玻璃与降低透明度无障碍兼顾**：`reduce-transparency` 类下自动禁用重度 `backdrop-filter`，兼顾低配核显电脑流畅度。
49. **O49 Android 图标提取失败与未命中渐进式回退**：支持按包名哈希生成美观字母首字渐变方圆占位图标，提取完成立即无闪烁替换真实图标。
50. **O50 连续相同 Toast 去重（`lastToastSig`）**：900ms 内抑制内容完全相同的连续提示弹窗刷屏。
51. **O51 全前端模板字符串安全转义 (`escHtml`)**：全面防范包含特殊符号的文件名、Wi-Fi SSID、通知正文引发界面 DOM 错乱。
52. **O52 设备切换弹窗键盘快捷呼出与异常恢复提示**：检测未授权 USB 设备自动醒目提示用户勾选手机调试授权，并提供直达刷新/重启 ADB 快捷按键。
53. **O53 虚拟显示器参数编辑页互换横竖屏与实时预设匹配**：新增 `⇄ 互换横竖屏` 与 `推荐竖屏/平板/横屏` 快速高亮匹配。
54. **O54 `__sdCloseOverlays` 返回严格布尔契约**：明确返回本次是否收起任意浮层，保障多层级键盘和触摸回退行为 100% 可预测。
55. **O55 控制台内嵌快捷 ASCII 文本发送框**：回车或点击发送直接将电脑粘贴的网址/密码注入手持设备焦点输入框。
56. **O56 多目标平台编译零警告与全量单测验证**：通过 `cargo test --workspace`（Linux Host）及 `x86_64-pc-windows-gnu` Windows 交叉编译校验，确认无编译器报错及遗漏警告。
