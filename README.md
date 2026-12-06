# Scrcpy Desk v0.1.8

一款使用 **纯 Rust** 构建的极简、Google Android 原生 Material You 风格沉浸式 Android 投屏、虚拟显示器、摄像头与文件极客桌面工具，基于 [scrcpy v5.0.1](https://github.com/Genymobile/scrcpy)。

- **单文件 EXE 开箱即用**：精简剔除无关脚本/文档后将官方 `scrcpy v5.0.1` + `adb` 合并进单一 `ScrcpyDesk.exe`，首次启动自动解压缓存，无需 Electron、无需 WebView2。
- **纯净无冗余**：专注稳定的投屏、虚拟显示器、摄像头、应用启动、文件极客与系统通知同步——**无 AI 功能、无自动化脚本、无任何付费项**。
- **自适应双形态工作台**：默认 `420×880` 手机比例沉浸式竖屏窗口，拉伸或全屏时自动切换为防重叠左右双栏桌面；内置 Google 原生风格全窗口「投屏设置」与「文件极客」。

## 界面预览

| 竖屏沉浸主控台 | Android 17「投屏设置」 |
| :---: | :---: |
| <img src="assets/preview_portrait.png" alt="竖屏沉浸主控台" width="320" /> | <img src="assets/preview_settings.png" alt="Android 17 投屏设置" width="320" /> |

<p align="center">
  <img src="assets/preview_wide.png" alt="大屏防重叠双栏工作台" width="760" />
</p>

## v0.1.8 视觉精修与交互升级

- **设置页精细排版对齐**：彻底修复单行设置项左右不居中的问题；统一全站下拉胶囊宽度，统一分辨率乘号 `×` 格式。
- **应用图标真实圆角裁剪与抽屉提效**：修复方形 PNG 应用图标露出直角毛边的问题；长应用名统一单行精准省略避免断字参差；将「文件极客 / 投屏设置」重排为搜索栏下方紧凑双胶囊工具栏，为「全部应用」腾出整行首屏空间；主屏底部常用应用不足 4 个时补齐极简 `+ 全部应用` 快捷入口。
- **摄像头参数卡原地快调 & 电池高对比优化**：摄像头预览卡新增简洁状态标题，单击「镜头 / 帧率 / 麦克风」卡片即可原地切换前/后置、循环 30/60/120 FPS 与开关麦克风；优化浅色模式下顶部电池未填充轨道对比度。
- **Windows 原生标题栏自动融入主题**：通过 Win32 DWM API 自动同步浅色/深色标题栏底色，告别顶部突兀白条。

## 下载使用（Windows 64 位）

前往 [Releases](https://github.com/1hwsawf/scrcpy-desk/releases) 页面下载单一文件 `ScrcpyDesk-v0.1.8-win64.exe`，双击即可运行。

## 开源协议

MIT License
