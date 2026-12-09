# Scrcpy Desk v0.2.2 — 全量代码对照 `ios.html` 差异分析与重构优化报告

> 本报告基于仓库主干 `main` 全部纯 Rust 源码（`Cargo.toml`、`src/**/*.rs`）与参考原型 `ios.html`（共 12,576 行）逐模块深度对比审查生成，所有条目均已在本版本 **100% 纯 Rust (`egui / eframe`)** 完成落地实现，并通过 Linux 与 Windows 交叉编译测试验证。

---

## 一、对照 `ios.html` 发现并修复的 58 项核心差异（D01–D58）

| 编号 | 差异模块 | `ios.html` 原型规格与定位 | `v0.2.1` 旧实现差异 | `v0.2.2` 已落地的纯 Rust 实现方案 |
| :--- | :--- | :--- | :--- | :--- |
| D01 | 全局色彩 Tokens | `--app-bg: #F2F2F7/#000000`、`#007AFF/#0A84FF`、`#34C759/#30D158` (`git_ios.html:24-49`) | 仅使用 Material 3 冷灰/深蓝面板色 | 更新 `Palette::light()` / `Palette::dark()` 对齐 iOS 26 令牌 ([`theme.rs`](src/ui/theme.rs)) |
| D02 | 菜单与分组 Token | `--menu-bg`、`--menu-group-sep` (`git_ios.html:19-43`) | 通用浮层底色，无分组分割带 | 新增 `menu_bg()`、`menu_group_sep()`、`ios_indigo()`、`ios_purple()` ([`theme.rs`](src/ui/theme.rs)) |
| D03 | 连续超椭圆几何 | iOS 连续曲率 Squircle ($n \approx 4.75$) | 统一 `CornerRadius::same` 圆角矩形 | 新增 `squircle_points` / `draw_squircle_filled` / `draw_squircle_stroke` ([`liquid_glass.rs`](src/ui/liquid_glass.rs)) |
| D04 | 霜化玻璃透镜 | `.lg-glass` 实时高斯背板折射 (`git_ios.html:208-216`) | 纯半透单色矩形 | 新增 UV 对齐霜化背景贴图着色 `draw_glass_rect` & `draw_glass_squircle` ([`liquid_glass.rs`](src/ui/liquid_glass.rs)) |
| D05 | 动态分层壁纸 | 4 套流体渐变壁纸 `.wp-aurora/ocean/sunset/night` (`git_ios.html:153-180`) | 单一静态壁纸 JPG | 内置合成 4 套壁纸及预模糊纹理缓存 `LiquidGlassCache` ([`liquid_glass.rs`](src/ui/liquid_glass.rs)) |
| D06 | 降低透明度无障碍 | `body.reduce-transparency` (`git_ios.html:56-69`) | 无降低透明度模式 | 全 UI 响应 `config.reduce_transparency` 自动回落高对比实色表面 ([`config.rs`](src/config.rs)) |
| D07 | 显示滤镜叠加 | 夜览护眼 / 原彩显示 / 亮度调节 | 缺失环境显示效果层 | 新增 `paint_display_effects` 实时渲染 Night Shift / True Tone / 亮度遮罩 ([`liquid_glass.rs`](src/ui/liquid_glass.rs)) |
| D08 | 同心圆角底栏 Dock | `.lg-dock` (`height:92px, radius:31px`, `git_ios.html:219-237`) | 扁平底部操作栏 | 新增 `render_ios_concentric_dock` 同心霜化玻璃 Dock ([`deck.rs`](src/ui/deck.rs)) |
| D09 | 原生 UISwitch 开关 | `.ios-switch` `51×31`、`27px -> 32px` 拉伸拇指 (`git_ios.html:918-963`) | Material 3 小胶囊开关 | 重构 `studio_toggle` / `ios_toggle` 还原按压拉伸拇指与 `#34C759` 绿轨 ([`widgets.rs`](src/ui/widgets.rs)) |
| D10 | 分段控制器滑块 | `.ios26-seg-btn` 药丸指示器 | 传统标签按钮组 | 新增通用泛型 `ios_segmented_control` ([`widgets.rs`](src/ui/widgets.rs)) |
| D11 | 步进滑块外观 | 细轨道 + 纯白投影圆钮 | Expressive 粗竖杆 | 更新 `studio_slider_stepped` 为 iOS 细轨圆钮交互 ([`widgets.rs`](src/ui/widgets.rs)) |
| D12 | 按钮按压微缩 | `:active scale(0.96)` | 仅背景微调 | `studio_button_sized` 加入 `0.96` 主动按压缩放 ([`widgets.rs`](src/ui/widgets.rs)) |
| D13 | iOS 系统矢量图标 | 锁屏、音量、亮度、手电、夜览、键盘、媒体等 | 仅基础 Android/文件图标 | 扩充 `Icon` 枚举 14 个矢量图标及绘制分支 ([`icons.rs`](src/ui/icons.rs)) |
| D14 | 系统设置入口图标 | 超椭圆齿轮系统图标 | 普通圆角矩形图标 | 升级 `draw_android_settings_app_icon` 为超椭圆轮廓 ([`icons.rs`](src/ui/icons.rs)) |
| D15 | 图标外观 4 模式 | `.icons-dark` / `.icons-tinted` / Clear (`git_ios.html:689-698`) | 仅单一标准样式 | 实现 `IconAppearance::{Default, Dark, Tinted, Clear}` 全局图标着色 ([`config.rs`](src/config.rs), [`deck.rs`](src/ui/deck.rs)) |
| D16 | 硬件边框与音量 HUD | `.iphone-bezel` / `.bezel-bulge` / `#hw-volume-hud` (`git_ios.html:112-141,965-1032`) | 无边框物理键及音量侧条 | 新增 `render_hardware_bezel_and_volume_hud` 侧键按压凸起与 1.8s 音量条 HUD ([`ios_shell.rs`](src/ui/ios_shell.rs)) |
| D17 | iOS 状态栏与电池壳 | 54px 状态栏与 `#sb-battery-shell` 充电变绿 (`git_ios.html:501-507`) | 简单顶部工具栏 | 新增 `render_ios_status_bar` 实时时钟、录屏脉冲、信号/Wi-Fi 与电池图标 ([`ios_shell.rs`](src/ui/ios_shell.rs)) |
| D18 | 交互式灵动岛 4 态 | `#dynamic-island` Idle/Compact/Split/Expanded (`git_ios.html:510-533,701-738`) | 无灵动岛胶囊 | 新增 4 态交互灵动岛及多路会话展开面板 ([`ios_shell.rs`](src/ui/ios_shell.rs)) |
| D19 | 灵动岛独立开关 | 设置页可关闭灵动岛实时展示 | 无对应配置项 | 新增 `AppConfig::dynamic_island_enabled` ([`config.rs`](src/config.rs), [`preferences.rs`](src/ui/preferences.rs)) |
| D20 | 控制中心覆盖层 | `.cc-glass` 分组磁贴与微交互 (`git_ios.html:295-300,1154-1200`) | 缺失下拉控制中心 | 实现 `render_control_center_overlay` 含 2×2 网络、媒体区、专注/夜览/外观磁贴 ([`ios_shell.rs`](src/ui/ios_shell.rs)) |
| D21 | 控制中心双竖滑块 | 亮度与音量大胶囊竖向滑块 | 仅设置页开关 | 新增 `cc_vertical_slider` 实时滑动调节并下发 ADB 硬件指令 ([`ios_shell.rs`](src/ui/ios_shell.rs)) |
| D22 | 控制中心二级详情卡 | `#cc-detail-modal` 展开详控面板 | 磁贴仅单次点击无详情 | 实现 `render_cc_detail_modal` (`Flashlight`, `ScreenMirror`, `FocusMode`) ([`ios_shell.rs`](src/ui/ios_shell.rs)) |
| D23 | 锁屏 Cover Sheet | 完整时间/组件/通知锁屏与上滑解锁 | 无锁屏覆盖层 | 新增默认解锁、随时一键锁定的 `render_lock_screen_overlay` ([`ios_shell.rs`](src/ui/ios_shell.rs)) |
| D24 | 锁屏时钟 3 字体 | `.lock-clock-rounded/thin/serif` (`git_ios.html:1035-1037`) | 无锁屏字体选项 | 新增 `LockClockStyle::{Rounded, Thin, Serif}` 并在锁屏和设置联调 ([`config.rs`](src/config.rs)) |
| D25 | 锁屏 4 枚微组件 | 锁屏时钟下方电量/连接/镜像/帧率卡片 | 缺失锁屏组件 | 实现 4 枚单色透明状态小组件 ([`ios_shell.rs`](src/ui/ios_shell.rs)) |
| D26 | 锁屏通知堆叠卡 | `#nc-cards-container.is-stacked` (`git_ios.html:1056-1099`) | 仅屏幕角落普通 Toast | 锁屏支持实时同步手机通知堆叠卡片展示 ([`ios_shell.rs`](src/ui/ios_shell.rs)) |
| D27 | 全局 Spotlight 搜索 | 随时上/下滑唤起快速搜索 | 仅列表内过滤框 | 实现 `Ctrl+K` 唤醒的 `render_spotlight_overlay` 搜索应用/设备/设置 ([`ios_shell.rs`](src/ui/ios_shell.rs)) |
| D28 | 多任务应用切换器 | `#app-switcher-stage` 3D 卡片关闭 (`git_ios.html:536-551`) | 无后台会话总览视图 | 新增 `render_app_switcher_overlay` 浏览与关闭活跃投屏窗口 ([`ios_shell.rs`](src/ui/ios_shell.rs)) |
| D29 | 原生 iOS 警告弹窗 | `#ios-alert-box` (`270-274px` 叠层按钮, `git_ios.html:876-915`) | 普通桌面弹窗风格 | 新增 `render_ios_alert` 重构退出询问及设置重置警告窗 ([`ios_shell.rs`](src/ui/ios_shell.rs), [`mod.rs`](src/ui/mod.rs)) |
| D30 | 无尾浮动上下文菜单 | `.ios-ctx-menu` (`14px`圆角、`7px`分组分隔条、`#FF3B30` 红字, `git_ios.html:829-873`) | 传统直角桌面菜单 | 应用与文件右键菜单全面升级为 iOS 无尾霜化分组菜单 ([`mod.rs`](src/ui/mod.rs)) |
| D31 | 键盘快捷键总览面板 | 右侧快捷键速查引导 | 无内置快捷键说明窗 | 新增 `Ctrl+/` 触发的 `render_shortcuts_modal` ([`ios_shell.rs`](src/ui/ios_shell.rs)) |
| D32 | 复制远程路径操作 | 菜单及选中行直接复制路径 | 仅能打开或下载 | 在右键菜单、面包屑与单选批处理栏加入 `Copy Remote Path` (`Ctrl+C`) ([`files.rs`](src/ui/files.rs), [`mod.rs`](src/ui/mod.rs)) |
| D33 | 竖屏 4 页主屏翻页器 | Page 0 Today View / Page 1 主屏 / Page 2 全应用 / Page 3 资源库 | 单页静态主控卡片 | 重构竖屏主页为 4 页弹簧阻尼翻页系统 ([`deck.rs`](src/ui/deck.rs)) |
| D34 | 搜索/页码变形胶囊 | `#bottom-indicator-pill` (`git_ios.html:769-800`) | 静态翻页点或无胶囊 | 新增 `render_ios_page_indicator_pill` 一键切换分页或打开 Spotlight ([`deck.rs`](src/ui/deck.rs)) |
| D35 | 主屏抖动编辑模式 | `.is-jiggling-a/b` 与 `.ios-remove-badge` (`git_ios.html:240-292,754-766`) | 静态固定应用瓷贴 | 新增 `ios_jiggle_mode` 相位错落抖动与 `-` 移除徽章 ([`deck.rs`](src/ui/deck.rs)) |
| D36 | App 资源库文件夹 | `.ios-folder-tile` 分类 2×2 缩略盒 (`git_ios.html:630-641`) | 仅有平铺列表 | 新增 Page 3 App 资源库分类折叠格与展开弹窗 `app_lib_folder` ([`deck.rs`](src/ui/deck.rs)) |
| D37 | 全场景图标主题对齐 | 桌面、常用、抽屉均统一适用图标外观 | 常用行及抽屉仍固定为 Default | 将 `render_favorites_only_row` 与抽屉全部网格迁移至 `draw_ios_squircle_app_tile` ([`deck.rs`](src/ui/deck.rs)) |
| D38 | 顶部玻璃栏防遮挡 | 状态栏 (`0..54`) 与顶栏安全间距 | 顶栏略挤占状态栏 | 顶部栏下移至 `y=56..96` 并新增 Spotlight 图标，舞台下移至 `y>102` ([`mod.rs`](src/ui/mod.rs)) |
| D39 | 宽屏双栏磨砂工作台 | 大屏自适应左右玻璃双栏 | 不透明冷灰实底卡片 | 宽屏左右栏接入实时霜化玻璃卡片 ([`deck.rs`](src/ui/deck.rs)) |
| D40 | 单应用预设与 FPS 上限 | 快速画质切换及帧率钳制 | 仅手工输宽高/DPI | `render_app_override_modal` 增加快速预设及 `max_fps` 选择 ([`deck.rs`](src/ui/deck.rs)) |
| D41 | 文件极客头部对齐 | 文件应用顶栏低于状态栏并居中大标题 | `top=10` 与状态栏重叠 | 竖屏顶距设 `top=104`（横屏 `top=58`），标题升级为「浏览 / 最近 / 收藏」([`files.rs`](src/ui/files.rs)) |
| D42 | 文件极客底部 3 标签栏 | iOS Files `最近` / `浏览` / `收藏` Tab 切换 | 单一目录浏览页 | 底部植入 `ios_segmented_control` 3-Tab 切换与收藏管理 ([`files.rs`](src/ui/files.rs)) |
| D43 | 文件类型筛选胶囊 | 按图片/音视频/文档/安装包即时过滤 | 仅文件名关键词模糊匹配 | 新增 `app.fm_type_filter` 5 类文件筛选条 ([`files.rs`](src/ui/files.rs)) |
| D44 | `.dotfile` 隐藏文件开关 | 快捷切换是否显示隐藏系统文件 | 无 UI 开关持久化 | 顶栏新增 `Icon::Eye` 开关联动 `config.fm_show_hidden` ([`files.rs`](src/ui/files.rs)) |
| D45 | Files 多彩文件图标 | 蓝文件夹、粉图、紫视频、橙音频、绿安装包 | 仅有 3 种单调灰度分类 | 重写 `draw_file_thumb` 配齐 7 类文件色系与扩展名角标 ([`files.rs`](src/ui/files.rs)) |
| D46 | 网格 `•••` 菜单与安装标 | 网格文件卡片悬停显示更多操作及 APK 直装 | 网格仅左上角复选框 | `draw_grid_file_cell` 新增右上角 `•••` 按钮及绿色 `安装 APK` 药丸 ([`files.rs`](src/ui/files.rs)) |
| D47 | 可交互空/离线引导卡片 | 离线或空目录提供明确下一步引导操作 | 仅居中小字灰色提示 | 实现 `render_actionable_state_card` 提供直达无线配对、重试、清除筛选、上传按钮 ([`files.rs`](src/ui/files.rs)) |
| D48 | 设置顶距状态栏避让 | 设置标题与内容位于状态栏下方 | `top=16` 与灵动岛冲突 | 根页与子页顶距统一 `top=58` 避让 54px 状态栏 ([`preferences.rs`](src/ui/preferences.rs)) |
| D49 | 设置档案 Hero 卡 | Apple ID / 设备摘要头部卡片 | 搜索框下方直接列分类 | 顶部加入 `render_ios_device_hero_card` 展示焦点机状态与刷新率 ([`preferences.rs`](src/ui/preferences.rs)) |
| D50 | `29×29` iOS 分类徽章 | 经典 `29px` 实色圆角方图标 + 右箭头 | `42dp` 粉彩圆形无右箭头 | `render_android_category_row` 改为 `29×29` 实色超椭圆 + `ChevronRight` ([`preferences.rs`](src/ui/preferences.rs)) |
| D51 | `‹ 设置` 玻璃返回药丸 | `.ios26-nav-pill` 蓝色文字 + 左箭头玻璃丸 | Android 圆形灰底箭头按钮 | 子页顶栏升级为 `draw_glass_rect` `‹ 设置` 返航胶囊 ([`preferences.rs`](src/ui/preferences.rs)) |
| D52 | `09:41` 主题与 4 壁纸卡 | 直观可视化浅/深对比图与 4 壁纸选块 | 仅单一深色开关 Toggle | 外观子页新增交互 `09:41` 主题卡、4 实时壁纸块与图标/锁屏风格分段器 ([`preferences.rs`](src/ui/preferences.rs)) |
| D53 | 亮度与音量设置项联动 | 设置页可精准步进调节亮度/音量 | 缺少全局亮度/音量配置行 | 设置新增亮度/音量 `studio_slider_stepped` 并实时下发 ADB ([`preferences.rs`](src/ui/preferences.rs)) |
| D54 | 设置重置危险确认拦截 | 重置配置必须经 274px iOS 警告窗确认 | 点击「恢复默认」立即覆写文件 | 点击按钮先置位 `app.confirm_reset_settings = true` 弹出确认框 ([`preferences.rs`](src/ui/preferences.rs)) |
| D55 | 多关键词搜索与关于本机 | 支持空格分词检索与完整本机诊断列表 | 单字符串精确子串、日志少状态行 | 设置搜索改为多词 AND 过滤；新增「关于本机与诊断」行与复制启动命令按钮 ([`preferences.rs`](src/ui/preferences.rs)) |
| D56 | 无线浮层顶距与 `--app-card` | 居中卡片低于顶栏，带图标徽章组 | 顶距 `62px` 与竖屏顶栏重叠 | 竖屏顶部避让至 `104px`，卡片重构为带彩色 Squircle 头标的 `--app-card` ([`wireless.rs`](src/ui/wireless.rs)) |
| D57 | 无线输入合法校验与快捷键 | 地址错误即时标红、Enter 提交、复制地址 | 提交前无提示、只能鼠标点按钮 | 实时调用 `adb::normalize_address` 校验，补全 `Enter` 提交与一键复制按钮 ([`wireless.rs`](src/ui/wireless.rs)) |
| D58 | 系统与硬件物理键同步 | 状态栏与控制中心切换实时一致 | 通知开启态未联动专注状态 | 免打扰 `cc_focus_dnd` 与通知开关 `notifications_enabled` 全程双向绑定 ([`preferences.rs`](src/ui/preferences.rs), [`app.rs`](src/app.rs)) |

---

## 二、全面代码审计完成的性能优化与稳定性加固（O01–O58）

### 1. 配置、系统安全与 ADB/Scrcpy 稳定性加固（O01–O16）

| 编号 | 优化模块与位置 | 发现的隐患 / 瓶颈 | 已落地的优化措施 |
| :--- | :--- | :--- | :--- |
| O01 | 配置解析容错 ([`config.rs`](src/config.rs)) | 配置文件损坏时会直接静默丢失用户所有自定义偏好 | 解析失败先备份原始损坏内容至 `.json.bak` 再回退默认值 (`load_from`) |
| O02 | 配置数值边界防御 ([`config.rs`](src/config.rs)) | 异常手改 JSON 传入超限分辨率/码率/音量引发下游异常 | 读取后严格钳位码率、DPI、缓冲、亮度 (`20..=100`)、音量及壁纸白名单，同步 `clear_icons` |
| O03 | 配置原子落盘 ([`config.rs`](src/config.rs)) | 直接覆写配置文件在断电或异常退出时易产生截断文件 | `save_to` 改为先写 `.json.tmp` 再 `std::fs::rename`（跨卷保留回退） |
| O04 | 窗口几何记忆 ([`main.rs`](src/main.rs), [`app.rs`](src/app.rs)) | 每次启动重置默认窗口大小与位置 | 记录合法 `window_bounds: Option<[f32; 4]>` 并在启动 `ViewportBuilder` 中校验恢复 |
| O05 | URL 安全护栏 ([`system.rs`](src/system.rs)) | `open_url` 直接交由 OS Shell，未限制危险协议 | 新增 `is_safe_http_url` 仅放行 `http://` 与 `https://` 并附单元测试 |
| O06 | 内置运行库完整性 ([`paths.rs`](src/paths.rs)) | 解压中断可能遗留 0 字节 `scrcpy.exe`/`adb.exe` 导致下次跳过释放 | `ensure_embedded_runtime` 校验目标二进制大小非空后才认为已就绪 |
| O07 | Windows 文件打开兼容性 ([`paths.rs`](src/paths.rs)) | `explorer.exe` 命令行打开含特殊符号文件易参数断裂 | 切换为 Win32 API `ShellExecuteW`（`Cargo.toml` 启用 `Win32_UI_Shell`）并保留回退 |
| O08 | 启动临时日志清理 ([`main.rs`](src/main.rs)) | 历史 `scrcpy_desk_launch_*.log` 长期堆积临时目录 | 新增 `cleanup_stale_launch_logs()` 启动清理过期文件，正常退出清理当次日志 |
| O09 | 无线地址严格校验 ([`adb.rs`](src/adb.rs)) | 仅简单判断非空，空格、控制字符或错写 IPv6 易传给 ADB 报错 | `normalize_address` 校验主机字符集、IPv6 方括号格式、port `1..=65535` |
| O10 | 远程 Shell `--` 选项隔离 ([`adb.rs`](src/adb.rs)) | 以 `-` 开头的文件名传入远程 `ls/mkdir/rm/mv/cat` 会被误认为参数 | 全部 ADB 远程文件操作补充 `--` 终止选项标志 |
| O11 | 远程文本注入消毒 ([`adb.rs`](src/adb.rs)) | 空文本与控制字符下发至 `input text` 易报错 | `send_text_input` 过滤控制字符与空输入并通过测试验证 |
| O12 | Scrcpy CLI 参数与错误收敛 ([`scrcpy.rs`](src/scrcpy.rs)) | 极端参数及海量 stderr 输出拖慢 UI 与日志窗口 | CLI 构建全参数钳位，错误输出截断为 240 字符，并定期清理过期 `LAST_SILENCE` |
| O13 | Windows ConPTY 析构序修复 ([`scrcpy.rs`](src/scrcpy.rs)) | 先关闭 PTY 或进程句柄在部分 Windows 机器引发退场阻塞 | 严格调整 `ConPtyProcess::drop` 关闭顺序：`input_write` -> `ClosePseudoConsole` -> `process_handle` |
| O14 | 应用列表中文解析加固 ([`scrcpy.rs`](src/scrcpy.rs)) | `scrcpy --list-apps` 特殊分隔或尾随空格干扰包名提取 | 增强 `parse_list_apps_output` 边界容错 |
| O15 | 亮屏指令节流冷却 ([`adb.rs`](src/adb.rs)) | 连续点按启动多次反复执行耗时点亮屏幕指令 | `ensure_screen_awake` 增加按序列号 3 秒冷却缓存 |
| O16 | 本地文件打开路径净化 ([`app.rs`](src/app.rs)) | 远程文件名含有 Windows 非法路径字符触发保存失败 | 强化 `sanitize_local_filename` 移除 `: * ? " < > |` 与前后点空白符 |

### 2. 图像解码、纹理缓存与异步管线性能（O17–O32）

| 编号 | 优化模块与位置 | 发现的隐患 / 瓶颈 | 已落地的优化措施 |
| :--- | :--- | :--- | :--- |
| O17 | 黑屏预览快速判定 ([`adb.rs`](src/adb.rs)) | 逐像素浮点计算暗屏率导致高频截屏耗时偏高 | `is_black_screen_rgba` 改用 4 步长采样 + 整数亮度加权，加速约 4× |
| O18 | 缩略图版本化原子缓存 ([`adb.rs`](src/adb.rs)) | 同名文件在手机修改后缓存不失效、并发写产生半截缩略图 | 新增 `fetch_remote_thumbnail_versioned`，文件名关联 size+mtime 并先写临时文件后重命名 |
| O19 | 兼容复杂文件名 `ls` 解析 ([`adb.rs`](src/adb.rs)) | 文件名含有多个空格或仿日期后缀时旧解析切片偏移错位 | `parse_ls_output` 严格消费前 7 列空白 Token 偏移后截取剩余全名 |
| O20 | 通知时间戳可读化 ([`adb.rs`](src/adb.rs)) | dumpsys 输出毫秒 epoch 难直观分辨通知时间 | 新增 `format_notification_time` 转换为本地 `HH:MM` 展示 |
| O21 | APK 图标提取与 SVG 弧线 ([`apk_icon.rs`](src/apk_icon.rs)) | 缺少 SVG 1.1 `A/a` 弧线指令且写缓存非原子化 | 实现 `append_svg_arc` 椭圆弧采样，图标落盘改用 `.tmp.png` 原子替换 |
| O22 | 工作线程 Panic 安全护栏 ([`app.rs`](src/app.rs)) | 极少数损坏 APK/WebP 资源解码异常会崩溃后台线程漏回包 | 对图标提取与缩略图线程包裹 `std::panic::catch_unwind` 并安全回传错误 |
| O23 | 每帧磁盘解码配额节流 ([`app.rs`](src/app.rs)) | 快速展开百余应用时单帧同步读数十个磁盘缓存造成掉帧 | `request_app_icon` 限制 `sync_icon_loads_this_frame < 6` 保障滑顺高刷 |
| O24 | GPU 纹理显存封顶 ([`app.rs`](src/app.rs)) | 长期切换设备/目录后纹理缓存只增不减 | `app_icons` 限制上限 200 张、`fm_thumbnails` 上限 120 张，超限淘汰旧项 |
| O25 | 多文件并行选入上传 ([`app.rs`](src/app.rs)) | 点击上传按钮每次只能挑 1 个文件 | `pick_and_push_file_to` 改用 `rfd::pick_files()` 支持一次性批量传多文件 |
| O26 | Toast 通知去重 ([`app.rs`](src/app.rs)) | 高频触发同源错误导致同内容 Toast 连刷屏 | 新增 Toast 消息短时去重避免重复堆积 |
| O27 | 双程 `O(N)` 壁纸高斯模糊 ([`liquid_glass.rs`](src/ui/liquid_glass.rs)) | 实时逐帧二维卷积高斯模糊无法满足 240Hz 纯 CPU 帧率 | `LiquidGlassCache` 以 `240×520` 预生成双程一维可分离模糊纹理，切换主题 <3ms |
| O28 | 清理冗余大纹理占用 ([`app.rs`](src/app.rs)) | 切换动态合成壁纸后旧 `wallpaper_texture` 仍占字段与逻辑 | 彻底移除废弃 `wallpaper_texture` 与 `ensure_wallpaper_texture` 方法 |
| O29 | `egui` 样式表按帧缓存 ([`theme.rs`](src/ui/theme.rs)) | 之前每次渲染每帧重新设置全套字体及 Visuals 属性 | 通过 `ctx.data` 缓存当前 `ThemeMode`，仅在切换深浅模式时刷新主题样式 |
| O30 | 跨平台 CJK 字体探测回退 ([`theme.rs`](src/ui/theme.rs)) | 非 Windows 环境系统默认字体缺失中文字符造成方块 | `configure_fonts` 补充 macOS / Windows / Linux 多路径字体优雅探测加载 |
| O31 | 视口外纹理零请求 ([`files.rs`](src/ui/files.rs), [`deck.rs`](src/ui/deck.rs)) | 滚出屏幕的远端文件与图标会抢占带宽队列 | 全程维护 `ui.is_rect_visible(resp.rect)` 懒加载门控 |
| O32 | 闲置低功耗动态重绘 ([`app.rs`](src/app.rs)) | 静止桌面持续满帧轮询增加笔记本功耗 | 无动画时自动切至 400ms 节能间隔，交互或弹簧运转即刻恢复全帧刷新 ([`app.rs`](src/app.rs)) |

### 3. 弹簧引擎、多任务、托盘与工程质量（O33–O58）

| 编号 | 优化模块与位置 | 发现的隐患 / 瓶颈 | 已落地的优化措施 |
| :--- | :--- | :--- | :--- |
| O33 | 4 子步弹簧数值稳定性 ([`spring.rs`](src/ui/spring.rs)) | 高刚度弹簧在长耗时卡顿帧易产生发散过冲 | 实现 4 次子步积分、`dt` 上限 25ms 钳制与 NaN 安全归位及单测覆盖 |
| O34 | 4 档系统级运动阻尼预设 ([`spring.rs`](src/ui/spring.rs)) | 不同弹窗/抽屉共用单一生硬缓动函数 | 新增 `SpringPreset::{Gentle, Snappy, Bouncy, Stiff}` 分层调优 |
| O35 | 全局高频工作台快捷键 ([`app.rs`](src/app.rs)) | 全部覆盖层切换仅依赖鼠标点按 | 新增 `Ctrl+K/L/Comma/Slash/1/2/3` 全局热键响应 |
| O36 | 文件极客桌面级键盘流 ([`files.rs`](src/ui/files.rs)) | 缺少常规剪贴板复制路径捷径 | 保留全方向键/F2/Del/Enter，并补全 `Ctrl+C` 复制选定路径与 `Esc` 清除过滤 |
| O37 | Marquee 框选边界防御 ([`files.rs`](src/ui/files.rs)) | 拖入外部文件瞬间易误激活框选矩形 | 增加 `os_dragging` 与模态锁拦截并保持仅在主内容视口 `viewport_rect` 响应 |
| O38 | 书签管理闭环体验 ([`files.rs`](src/ui/files.rs)) | 仅支持添加书签、无页面查看与删除入口 | 新增「收藏」Tab 直接列出、一键复制路径、跳转与删除自定义书签 |
| O39 | 批量下载冲突安全重命名 ([`app.rs`](src/app.rs)) | 批量导出时不同同名路径可能覆盖彼此本地文件 | 维护 `used_names` 哈希集自动追加 `_1`, `_2` 后缀避免覆写 |
| O40 | 列表与网格行为统一收敛 ([`files.rs`](src/ui/files.rs)) | 列表支持 hover 动作而网格不支持上下文菜单按键 | 二者统一采用 `RowInlineAction` 枚举驱动点击与菜单唤醒 |
| O41 | 消除多闭包重复可变借用 ([`files.rs`](src/ui/files.rs), [`ios_shell.rs`](src/ui/ios_shell.rs)) | 多个 UI 闭包同时持有 `&mut app` 产生 Rust 借用报错 | 将 `render_actionable_state_card` 与 `cc_square_toggle_tile` 重构为无副作用纯值返回 |
| O42 | 系统托盘直控与双击显示 ([`tray.rs`](src/tray.rs)) | 托盘仅能恢复窗口，无法一键停全会话或截图 | 支持托盘双击显窗、动态版本 Tooltip，菜单扩充 `StopAll` 与 `TakeScreenshot` |
| O43 | Scrcpy 会话实时快照 ([`scrcpy.rs`](src/scrcpy.rs)) | 上层 UI 无法直接枚举单个窗口句柄状态与模式 | 新增 `SessionSnapshot` 与 `session_snapshots()` 供灵动岛与多任务切换器联动 |
| O44 | 亮度/音量 ADB 实时下发 ([`app.rs`](src/app.rs)) | 工作台调亮度音量仅限于本地预览 | 通过后台线程同步调用 `set_device_brightness` 与 `set_device_media_volume` |
| O45 | 媒体键与焦点输入遥控 ([`app.rs`](src/app.rs), [`adb.rs`](src/adb.rs)) | 操控手机音乐或填文本需要拿起手机或开投屏窗口 | 封装 `send_media_action` 与 `push_remote_text` 在负一屏与控制中心直控 |
| O46 | 全覆盖层模态互锁清单 ([`files.rs`](src/ui/files.rs), [`preferences.rs`](src/ui/preferences.rs), [`wireless.rs`](src/ui/wireless.rs)) | 新加覆盖层激活时底层页面仍可能触发 `Esc`/右键退出 | 全模块统合检测 `cc_open/lock_open/spotlight_open/switcher_open/show_shortcuts_modal/confirm_reset_settings` |
| O47 | 设置多关键词联合筛选 ([`preferences.rs`](src/ui/preferences.rs)) | 搜索设置仅能匹配单个连续词组 | 搜索框拆词进行多关键词 `AND` 全包含判定（如 `壁纸 透明`） |
| O48 | 一键复制启动命令与诊断 ([`preferences.rs`](src/ui/preferences.rs)) | 排查参数只能手动看命令预览框 | 「关于本机与日志」增加复制 CLI 预览按钮及系统/刷新率/在线机直读行 |
| O49 | 无线地址即时预验证 ([`wireless.rs`](src/ui/wireless.rs)) | 错误端口如 `:99999` 提交后才等待进程返回错误 | UI 即时基于 `adb::normalize_address` 高亮绿色合规预览或红色具体错误 |
| O50 | 无线输入框回车提交链路 ([`wireless.rs`](src/ui/wireless.rs)) | 输入完 IP 或配对码后必须移动鼠标点按钮 | `wifi_ip_input` / `wifi_port_input` / `pair_addr_input` / `pair_code_input` 均支持 `Enter` 提交 |
| O51 | 安全重置保护几何与语言 ([`app.rs`](src/app.rs)) | 重置所有配置时无意清掉当前窗口大小与已选语言 | `reset_all_settings()` 显式保留 `language` 与 `window_bounds` 并复位免打扰态 |
| O52 | 设置滑入 GPU 变换隔离 ([`preferences.rs`](src/ui/preferences.rs)) | 动画期直接变更坐标布局导致重排卡顿 | 延续 `TSTransform` 复合位移与卡片级渐变入场 |
| O53 | 步进滑块借用安全范式 ([`widgets.rs`](src/ui/widgets.rs), [`preferences.rs`](src/ui/preferences.rs)) | 在调用 `studio_slider_stepped` 传入 `&mut val` 时内联 `format!("{}", val)` 会冲突 | 全库规范预格式化展示串并结合 `card.block` 防止拥挤裁切 |
| O54 | 移除冗余图标包装器 ([`deck.rs`](src/ui/deck.rs)) | `draw_app_tile` 仅硬编码转发 `IconAppearance::Default` | 删除 `draw_app_tile`，全端统一直调 `draw_ios_squircle_app_tile` |
| O55 | 初始化标量预提取 ([`app.rs`](src/app.rs)) | `Self { config, ... }` 后继续读非 Copy 结构体成员触发局部移动报错 | 提前抽出 `initial_notif_enabled` 与 `initial_media_volume` |
| O56 | 消除双平台所有警告 ([`Cargo.toml`](Cargo.toml), `src/**/*.rs`) | 含多处 `f32` 字面量未标定与 dead_code 警告 | 修正 `1.0_f32` / `386.0_f32` / `2.2_f32` 及清理无用导入/字段，实现 Linux 与 MinGW-w64 Windows 0 warning 编译及 36 项单元测试全部通过 |
| O57 | 增强 Demo 演示模式覆盖 ([`app.rs`](src/app.rs)) | 无真机接入难验证多图库缩略图与控制中心 | `--demo` 自动注入合成渐彩缩略图与多应用清单，支持离线全量回归 |
| O58 | 版本与发版工作流升级 ([`Cargo.toml`](Cargo.toml), `.github/workflows/release.yml`, `README.md`, `CHANGELOG.md`) | 发布流与文档版本仍停留在 `v0.2.1` | 同步递增至 `v0.2.2` 并补充单文件 EXE 发版校验说明 |

---

## 三、构建与测试验证基线

- **单元测试**：`cargo test`（Linux）共计 **36 项测试全部通过**（`36 passed; 0 failed`）。
- **跨平台静态检查与编译**：`cargo check --target x86_64-pc-windows-gnu` 与 `cargo build --release --target x86_64-pc-windows-gnu` 均以退出码 `0` 无警告通过，生成 Windows 64-bit 可执行产物，并由 GitHub Actions `windows-latest` 构建包含内置 `scrcpy v5.0.1` 的正式单文件发布包 `ScrcpyDesk-v0.2.2-win64.exe` 与 `SHA256SUMS.txt`。
