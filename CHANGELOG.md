# Changelog

所有对 Scrcpy Desk 项目的显著变更均记录于此。

## [v0.2.2] - 2026-12-09

### 新增与设计升级（对标 `ios.html` iOS 26 Liquid Glass）
- **纯粹 Rust 渲染升级 (`liquid_glass.rs`, `spring.rs`, `theme.rs`)**：
  - 引入 4 子步谐振阻尼物理引擎 `Spring` / `Spring2D`（含 `Gentle`、`Snappy`、`Bouncy`、`Stiff` 预设，25ms `dt` 上限保护）。
  - 实现 4 套桌面动态分层合成壁纸（`wp-aurora` / `wp-ocean` / `wp-sunset` / `wp-night`）、双程 $O(N)$ 可分离霜化高斯模糊缓存、连续超椭圆 ($n=4.75$) 图标裁切、降低透明度模式，以及 Night Shift / True Tone / 亮度调节叠加层。
  - 全库主题切换 `Palette` 至 `#F2F2F7/#000000`、`#007AFF/#0A84FF`、`#34C759/#30D158`，并还原 `51×31` 按压拉伸 `ios_toggle` 与 `ios_segmented_control` 滑块分段器。
- **系统级壳层交互 (`ios_shell.rs`, `deck.rs`)**：
  - 新增 54px iOS 顶部状态栏与交互式灵动岛（Idle / Compact / Split / Expanded 多路控制）、控制中心（双竖向亮度/音量滑块 + 2×2 连接卡 + 二级详情窗）、锁屏 Cover Sheet（3 种时钟样式 + 4 枚微组件 + 通知堆叠）、`Ctrl+K` Spotlight 搜索、多任务 3D 切换器、274px 叠层 Alert 及 `Ctrl+/` 快捷键面板。
  - 竖屏工作台升级为 4 页阻尼翻页器（负一屏 Today View + 媒体遥控与文本推送 / 主屏控制卡 / 全应用网格含 `ios_jiggle_mode` 抖动编辑 / App 资源库折叠文件夹），全部应用与常用行统一支持 `Default / Dark / Tinted / Clear` 4 种图标外观。
- **文件极客、设置与无线配对升级 (`files.rs`, `preferences.rs`, `wireless.rs`)**：
  - 文件极客重构为 `最近 / 浏览 / 收藏` 3 标签底栏、5 类文件筛选条、`.dotfile` 显示开关、`draw_file_thumb` 彩色文件图标、网格 `•••` 菜单及 `安装 APK` 按钮、`Ctrl+C` 复制远程路径，以及离线/空态快速引导卡片。
  - 投屏设置适配状态栏避让顶距，顶部新增设备档案卡与多关键词 AND 搜索，`29×29` 实色超椭圆分类图标、`‹ 设置` 玻璃返回胶囊、浅深对比预览卡、4 壁纸缩略图、`关于本机与诊断` 面板与 iOS 安全重置确认窗。
  - 无线连接页接入 `adb::normalize_address` 实时合法性校验、输入框 `Enter` 直接提交及地址一键复制。

### 安全性、稳定性与性能优化
- `AppConfig` 增加损坏配置文件自动 `.json.bak` 备份、全字段极端值边界钳位、`tmp` + `rename` 原子写入及窗口位置/大小恢复 (`window_bounds`)。
- `system::open_url` 增加 `http/https` 白名单拦截；`adb` 远程命令补全 `--` 选项防注入，`normalize_address` 严检 IPv4/IPv6/端口，`is_black_screen_rgba` 提升 4× 像素采样速度，`ensure_screen_awake` 接入 3 秒防抖。
- Windows `open_file_in_os` 改用原生 Win32 `ShellExecuteW`；修复 `ConPtyProcess::drop` 析构序锁死；图标与缩略图缓存原子落盘、panic 安全包裹、6/帧解码配额节流与 GPU 纹理容量封顶 (`200 / 120`)；托盘新增双击显窗与「全部停止投屏 / 立即截屏」控制项。

---

## [v0.2.1]

- 回归 100% 纯 Rust (`egui / eframe`) 极简桌面构架，发布单文件 Windows 64-bit EXE。
