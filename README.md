# Scrcpy Desk v0.0.5

一款使用 **纯 Rust** 构建的极简、高颜值 Android 投屏、虚拟显示器、摄像头与文件管理桌面工具，基于 [scrcpy v5.0.1](https://github.com/Genymobile/scrcpy)。

- **零依赖原生运行**：纯 Rust 原生 GUI（`eframe` / `egui`）+ 原生 Windows 系统托盘，无需 Electron、无需 WebView2，解压即用。
- **纯净无冗余**：专注稳定的投屏、虚拟显示器、摄像头、应用启动、文件管理与系统通知同步——**无 AI 功能、无自动化脚本、无任何付费项**。
- **层次化深色主题 + 浅色双主题 + 真·圆形裁剪换肤**：深色模式使用 `#121418` 近黑深灰画布、明暗表面层级与柔和 WCAG AA 强调色；点击右上角日夜按钮即可体验丝滑的圆形裁剪揭幕动画。

## 界面预览

| 层次化深色主界面（通用图标引擎 + 可编辑预设） | 三步法重构设置页（去外框 + 一项一行 + 分组隔离） |
| --- | --- |
| ![Dark Main Deck](assets/screenshots/main_dark.png) | ![Settings Redesign](assets/screenshots/settings_dark.png) |

| 扫码无线连接 + 上下排全宽表单（Android 11+） | 原生窗口缩放触发小屏模式（自定义常用 App） |
| --- | --- |
| ![QR Wireless](assets/screenshots/wireless_dark.png) | ![Mini Mode](assets/screenshots/mini_dark.png) |

## v0.0.5 核心特性

- **全新深色主题体系**：统一收口至主题变量，采用 `#121418 → #1A1D24 → #22262F → #282D37` 表面层级与 `1px` 细边框、`#E6E8EC` 柔和文字与 WCAG AA 柔化强调色，同时完整保留浅色主题。
- **三步法设置页 & 上下排表单**：去掉最外层嵌套卡片，各项设置左标题右控件独占一行，破坏性重置与清理操作独立置于底部；无线连接表单改为名称在上、输入框全宽并带实时格式校验。
- **扫码无线连接 + 有线自动转无线**：支持 Android 11+ 无线调试二维码扫码配对并自动连接；插上 USB 数据线后自动开启无线调试（`tcpip:5555`）并建立无线连接。
- **原生 Windows 窗口触发小屏模式**：缩小窗口至 `< 780×520` 自动切换迷你小屏模式，拉宽或最大化自动恢复完整界面；锁定 `400×210` 最小尺寸防止窗口过小遮挡内容。
- **可自定义与替换的常用 App**：默认仅包含「微信」与「红果免费短剧」（`com.phoenix.read`），支持自由添加、移除与替换任意槽位。
- **通用 APK 真实图标提取引擎**：纯 Rust 远程按需字节区间读取 ZIP + 二进制 AXML + `resources.arsc` 解析，兼容 Split AAB 分包、200MB+ 超大安装包与混淆资源名，提取后本地磁盘缓存。
- **全功能投屏体验**：支持实体主屏、可编辑预设的虚拟显示器（默认隐藏系统装饰栏 + 实时帧率）、摄像头 + 麦克风收音、多窗口自动防重音、Windows 缩略图文件管理（`F2`/`Delete`/拖拽上传/拖入 APK 自动安装）、防电脑休眠及手机通知直达虚拟屏。

## 下载使用（Windows 64 位）

前往 [Releases](https://github.com/1hwsawf/scrcpy-desk/releases) 页面下载 `ScrcpyDesk-v0.0.5-win64-portable.zip`，解压后双击 `ScrcpyDesk.exe` 即可开箱即用（已内置官方 `scrcpy v5.0.1` + `adb`）。

## 开源协议

MIT License
