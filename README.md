# Scrcpy Desk v2.0

一款使用 **纯 Rust** 构建的极简、高颜值 Android 投屏与虚拟显示器桌面工具，基于 [scrcpy v5.0.1](https://github.com/Genymobile/scrcpy)。

- **零依赖原生运行**：纯 Rust 原生 GUI（`eframe` / `egui`），无需 Electron、无需 WebView2，解压即用、体积仅约 3.5 MB。
- **纯净无冗余**：专注稳定的实体投屏、**虚拟显示器（Virtual Display）**、无线连接与设备管理——**无 AI 功能、无自动化脚本、无任何付费项与广告**。
- **瑞士极简单焦控制舱 + 明暗双主题**：冷白钴蓝浅色风与午夜深蓝深色风一键切换，具备实体手机 ⇄ 虚拟宽屏平滑变形动画、滑块切换、按压回弹与页面过渡动效。

## 界面预览

| 冷白钴蓝主题（虚拟显示器模式） | 午夜深蓝主题（虚拟显示器模式） |
| --- | --- |
| ![Light Theme](assets/screenshots/devices_light.png) | ![Dark Theme](assets/screenshots/devices_dark.png) |

## 核心功能

- **虚拟显示器（Virtual Display）**：完整支持 `scrcpy v5.0.1` 独立副屏能力——桌面宽屏（1920×1080）/ 便携窗口（1280×960）/ 竖屏副屏（1080×1920）/ 跟随主屏预设、窗口拖拽自适应拉伸（`--flex-display`）、独立本地输入法（`--display-ime-policy=local`）、关闭后应用保留回主屏（`--no-vd-destroy-content`）、隐藏系统装饰栏，并支持一键读取手机应用列表指定 `--start-app` 启动。
- **实体主屏低延迟投屏**：顶栏多设备胶囊快速切换，支持自定义备注名、同步录屏（MP4 / MKV）、一键快速截屏、安装 APK、推送文件（支持直接拖拽 `.apk` 或任意文件到窗口）及 8 键硬件遥控。
- **无线 ADB 连接与配对**：支持局域网 IP 直连、USB 一键转无线（TCP/IP 5555）、Android 11+ 无线调试配对码配对，以及历史无线设备一键重连。
- **画质预设与实时日志**：内置均衡/高清/低延迟/仅音频预设与实时命令行预览；Windows 64 位便携版内置官方 `scrcpy v5.0.1` 与 `adb`，解压双击即用。

## 下载使用（Windows 64 位）

前往 [Releases](https://github.com/1hwsawf/scrcpy-desk/releases) 页面下载最新的 `ScrcpyDesk-*-win64-portable.zip`：

1. 解压整个压缩包到任意文件夹（保持 `ScrcpyDesk.exe` 与 `scrcpy/` 文件夹在同一目录）。
2. 双击运行 `ScrcpyDesk.exe`。
3. 手机开启「开发者选项 → USB 调试 / 无线调试」连接即可开始实体投屏或启动虚拟显示器。

## 开源协议

MIT License
