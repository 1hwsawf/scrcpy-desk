# Scrcpy Desk v0.1.4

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

## v0.1.4 核心升级与 Bug 修复

- **顶部一体化悬浮胶囊 & 深色电池修复**：采用设备名称 + Android 17 电量合一的全宽悬浮胶囊，修复深色模式下电池图标显示异常问题，并全面适配 Google Pixel 原生日间色板（`#EFEEF6` / `#485E92`）。
- **谷歌「文件极客 (Files by Google)」1:1 界面还原**：全新 50dp 全圆角搜索框 + 2×3 彩色分类卡片网格（下载 / 图片 / 视频 / 音频 / 文档 / 安装包）+ 内部存储面包屑与快捷排序。
- **投屏设置参数大幅扩充 & 丝滑转场动效**：新增最大分辨率、渲染引擎、画面方向、视频/音频缓冲延迟、音频来源/编码/码率、UHID/AOA 键鼠模式、剪贴板/触摸点/熄屏/无边框/全屏、虚拟屏 IME/保活、摄像头宽高比与水平镜像；重构「实时日志与关于」为四卡片清晰布局；首页移除多余返回箭头与大号 56dp 搜索框，采用双向 Shared-Axis X 丝滑切换动画。
- **多项关键 Bug 修复**：修复桌面快捷方式在后台打开的问题（现通过无控制台前台直启）；修复点击关闭按钮未弹出「最小化到托盘 / 退出」选择框的问题；精简应用列表，移除多余管理/添加入口，纯右键 + 拖动管理常用应用。

## 下载使用（Windows 64 位）

前往 [Releases](https://github.com/1hwsawf/scrcpy-desk/releases) 页面下载单一文件 `ScrcpyDesk-v0.1.4-win64.exe`，双击即可运行。

## 开源协议

MIT License
