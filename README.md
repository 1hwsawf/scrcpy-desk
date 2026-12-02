# Scrcpy Desk v4.0

一款使用 **纯 Rust** 构建的极简、高颜值 Android 投屏、虚拟显示器、摄像头与文件管理桌面工具，基于 [scrcpy v5.0.1](https://github.com/Genymobile/scrcpy)。

- **零依赖原生运行**：纯 Rust 原生 GUI（`eframe` / `egui`）+ 原生 Windows 系统托盘，无需 Electron、无需 WebView2，解压即用。
- **纯净无冗余**：专注稳定的投屏、虚拟显示器、摄像头、应用启动、文件管理与系统通知同步——**无 AI 功能、无自动化脚本、无任何付费项**。
- **瑞士极简双主题 + 真·圆形裁剪揭幕动画**：点击右上角日夜切换按钮，截取旧画面作为前景遮罩并以按钮为圆心挖出平滑扩大的透明圆洞，直接露出底下真实深/浅色新界面。

## 界面预览

| 规整主界面（真实缓存图标 + 可编辑预设 + 实时帧率） | Windows 缩略图文件管理（增删改查 + 图片小图） |
| --- | --- |
| ![Main Deck](assets/screenshots/devices_light.png) | ![File Manager](assets/screenshots/files_light.png) |

| 深色主题 + 摄像头模式（分辨率/码率/帧率 + 麦克风收音） | 缩小模式（迷你悬浮控制窗） |
| --- | --- |
| ![Camera Dark](assets/screenshots/camera_dark.png) | ![Mini Mode](assets/screenshots/mini_light.png) |

## v4.0 核心功能亮点

- **真实提取并缓存手机应用图标**：后台自动从手机 APK 提取高清启动图标并缓存在本地 `cache/icons/`，配合中文应用名称呈现桌面图标网格，双击直接以虚拟显示器启动。
- **自适应主题配色的现代 Fluent 右键 & 托盘菜单**：应用右键、文件右键及 Windows 系统托盘右键均采用全新圆角 Fluent 卡片样式，自动适配当前浅色/深色主题。
- **修复多开虚拟显示器声音重复**：同一台手机同时开启多个虚拟显示器窗口时，自动对副窗口追加 `--no-audio`，彻底杜绝双倍声音。
- **摄像头显示模式 + 麦克风收音开关**：支持后置/前置/外置摄像头（`--video-source=camera`），独立调节分辨率、码率、帧率与手机麦克风声音采集（`--audio-source=mic`）。
- **可编辑虚拟显示器预设 + 默认隐藏系统装饰栏 + 实时帧率**：4 组预设分辨率与 DPI 均可随时修改并永久保存；默认开启 `--no-vd-system-decorations`，支持一键开关 `--print-fps` 实时帧率显示。
- **缩小模式 & 点击关闭选择托盘**：一键切换迷你悬浮窗与完整界面；点击窗口关闭按钮（`×`）弹出「最小化到系统托盘 / 直接退出 / 记住选择」对话框。
- **Windows 缩略图文件管理**：图片与屏幕截图直接在文件格子中显示真实小图（支持切换列表视图），完整支持新建目录、上传、重命名、搜索、下载、复制路径、删除、双击打开与拖入 `.apk` 自动安装。
- **黑屏保护预览 + 防电脑休眠 + 手机通知直达虚拟屏**：10 秒实时截屏预览检测到手机息屏黑屏时自动保留上一帧清晰画面；投屏期间禁止电脑休眠息屏；支持接收手机通知并点击直接以虚拟显示器打开对应 App。

## 下载使用（Windows 64 位）

前往 [Releases](https://github.com/1hwsawf/scrcpy-desk/releases) 页面下载 `ScrcpyDesk-v4.0.0-win64-portable.zip`，解压后双击 `ScrcpyDesk.exe` 即可开箱即用（已内置官方 `scrcpy v5.0.1` + `adb`）。

## 开源协议

MIT License
