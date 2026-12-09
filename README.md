# Scrcpy Desk v0.2.1

一款使用 **纯 Rust** 构建的极简、系统级磨砂质感沉浸式 Android 投屏、虚拟显示器、摄像头与文件极客桌面工具，基于 [scrcpy v5.0.1](https://github.com/Genymobile/scrcpy)。

- **单文件 EXE 开箱即用**：精简剔除无关脚本/文档后将官方 `scrcpy v5.0.1` + `adb` 合并进单一 `ScrcpyDesk.exe`，首次启动自动解压缓存，无需 Electron、无需 WebView2。
- **纯净无冗余**：专注稳定的投屏、虚拟显示器、摄像头、应用启动、文件极客与系统通知同步——**无 AI 功能、无自动化脚本、无任何付费项**。
- **自适应双形态工作台**：默认 `420×880` 手机比例沉浸式竖屏窗口，拉伸或全屏时自动切换为防重叠左右双栏桌面；内置原生阻尼动效全窗口「投屏设置」与桌面级「文件极客」。

## 界面预览

| 竖屏沉浸主控台 | Android 17「投屏设置」 |
| :---: | :---: |
| <img src="assets/preview_portrait.png" alt="竖屏沉浸主控台" width="320" /> | <img src="assets/preview_settings.png" alt="Android 17 投屏设置" width="320" /> |

<p align="center">
  <img src="assets/preview_wide.png" alt="大屏防重叠双栏工作台" width="760" />
</p>

## v0.2.1 纯 Rust 原生架构回归与稳定性全面修复

- **回归纯 Rust 原生 GUI（无 WebView2）**：完整保留原生 `egui / eframe` 系统级冷灰磨砂质感、120Hz/240Hz GPU 弹簧阻尼设置转场与桌面级「文件极客」体验。
- **投屏与虚拟桌面交互修复**：修复顶部设备栏切换弹窗首次点击易误关、双栏/抽屉双击应用重复拉起及「全部关闭」虚拟屏音量静音竞争问题；增加异步启动防抖锁，托盘与快捷方式启动自动补充 `PATH` 与前台焦点权限，并移除桌面快捷方式 2.2 秒后的管道断连隐患。
- **文件极客与无线扫码修复**：修复滚动条拖拽触发框选冲突、切换目录搜索残留、深层面包屑右侧遮挡及软件链接列表浏览问题；多选批量下载/删除合并为单一批处理任务，并对危险根目录删除与重命名加入双重路径校验；修复无线二维码扫码连接 IP 前缀误匹配与并发状态覆盖。
- **Windows 与底层安全加固**：修复 `explorer.exe` 直接打开含特殊字符文件名、通知 XML 换行/引号转义、ZIP/ARSC 畸形资源边界校验、托盘隐藏窗口期间停止无谓截图抓帧等十余项细节问题。

## 下载使用（Windows 64 位）

前往 [Releases](https://github.com/1hwsawf/scrcpy-desk/releases) 页面下载单一文件 `ScrcpyDesk-v0.2.1-win64.exe`，双击即可运行。

## 开源协议

MIT License
