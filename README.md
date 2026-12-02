# Scrcpy Desk

一款使用 **纯 Rust** 构建的极简、高颜值 Android 投屏与设备管理桌面工具，基于 [scrcpy v5.0.1](https://github.com/Genymobile/scrcpy)。

- **零依赖原生运行**：纯 Rust 原生 GUI（`eframe` / `egui`），无需 Electron、无需 WebView2，解压即用、启动瞬开、内存占用极低。
- **纯净无冗余**：专注于稳定的投屏、无线连接与设备管理核心能力——**无 AI 功能、无自动化脚本、无任何付费项与广告**。
- **极简明暗双主题**：默认暖白陶瓷工作室浅色主题，侧边栏一键切换深色石墨主题。

## 界面预览

| 浅色陶瓷工作室主题（默认） | 深色石墨主题 |
| --- | --- |
| ![Light Theme](assets/screenshots/devices_light.png) | ![Dark Theme](assets/screenshots/devices_dark.png) |

## 核心功能

- **多设备自动发现与投屏**：自动检测 USB / Wi-Fi 设备，显示型号、Android 版本、分辨率与实时电量，支持自定义备注名与多设备同时独立投屏。
- **无线 ADB 连接与配对**：支持局域网 IP 直连、**USB 一键转无线（TCP/IP 5555）**、Android 11+ 无线调试配对码配对，以及常用无线设备历史一键重连。
- **快捷设备操作**：一键快速截屏、同步录屏（MP4 / MKV）、安装 APK、推送文件（支持直接拖拽 `.apk` 或任意文件到主窗口）、以及底部快捷硬件遥控条（返回 / 主页 / 多任务 / 电源 / 音量 / 通知栏 / 旋转）。
- **清晰直观的投屏预设与参数**：内置「均衡推荐 / 高清流畅 / 低延迟省流 / 仅传输音频 / 自定义」预设，支持分辨率、码率、帧率、H.264/H.265/AV1、音频转发、窗口置顶、无边框、投屏息屏、保持唤醒、只读模式，并提供实时命令行预览。
- **内置运行环境与实时日志**：Windows 64 位便携版内置官方 `scrcpy v5.0.1` 与 `adb`，同时支持自定义路径、一键重启 ADB 服务与可筛选的实时运行日志。

## 下载使用（Windows 64 位）

前往 [Releases](https://github.com/1hwsawf/scrcpy-desk/releases) 页面下载最新的 `ScrcpyDesk-*-win64-portable.zip`：

1. 解压整个压缩包到任意文件夹（保持 `ScrcpyDesk.exe` 与 `scrcpy/` 文件夹在同一目录）。
2. 双击运行 `ScrcpyDesk.exe`。
3. 手机开启「开发者选项 → USB 调试」并连接数据线，或在「无线连接」页面配对/连接即可开始投屏。

## 从源码构建

```bash
# 运行单元测试
cargo test

# 本地编译发布版
cargo build --release
```

## 开源协议

MIT License
