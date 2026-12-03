# Scrcpy Desk v0.1.1

一款使用 **纯 Rust** 构建的极简、Google Android 原生 Material You（Pixel 晴空蓝）风格沉浸式 Android 投屏、虚拟显示器、摄像头与文件管理桌面工具，基于 [scrcpy v5.0.1](https://github.com/Genymobile/scrcpy)。

- **单文件 EXE 开箱即用**：精简剔除无关脚本/文档后将官方 `scrcpy v5.0.1` + `adb` 合并进单一 `ScrcpyDesk.exe`，首次启动自动解压缓存，无需 Electron、无需 WebView2。
- **纯净无冗余**：专注稳定的投屏、虚拟显示器、摄像头、应用启动、文件管理与系统通知同步——**无 AI 功能、无自动化脚本、无任何付费项**。
- **自适应双形态工作台**：默认 `420×880` 手机比例沉浸式竖屏窗口，拉伸或全屏时自动切换为防重叠左右双栏桌面；内置 Google Pixel 原生风格全窗口「投屏设置」与「文件管理」。

## 界面预览

| 竖屏沉浸主控台 | Android 17「投屏设置」 |
| :---: | :---: |
| <img src="assets/preview_portrait.png" alt="竖屏沉浸主控台" width="320" /> | <img src="assets/preview_settings.png" alt="Android 17 投屏设置" width="320" /> |

<p align="center">
  <img src="assets/preview_wide.png" alt="大屏防重叠双栏工作台" width="760" />
</p>

## v0.1.1 核心特性与 Google 原生视觉美化

- **Google Pixel 原生晴空蓝（Material You Light Blue）**：采用冷白画布 `#F3F6FC` + 纯白无描边 `28dp` 悬浮卡片层级、Google Blue `#2B5FD9` 全胶囊主按钮、淡蓝 Tonal 圆形设置图标按钮，以及配套纯正 Pixel Dark 暗色色板。
- **无描边全胶囊分段切换 & 物理阻尼滑块**：模式切换（实体主屏 / 虚拟屏 / 摄像头）升级为淡蓝 Tonal 全胶囊轨道 + 光学嵌套圆角纯白滑块，平滑位移并联动主按钮文案微动效。
- **Google Pixel 原生「投屏设置」与「文件管理」**：无描边纯白全圆角搜索框、`28dp` 分组圆角卡片与柔和粉彩圆形图标徽章，支持模式设置一键直返主屏与右键快捷返回。
- **Android 17 横向胶囊电量图标 & Popover 设备菜单**：顶部栏配备 Android 17 彩色编码横向胶囊电池与紧贴设备按钮展开的 Popover 菜单。
- **应用管理与虚拟屏体验优化**：应用列表新增 `Scrcpy` 专属分类、支持长按拖动添加「常用应用」、右键单应用自定义分辨率/DPI、虚拟屏默认 `1080×2400 / 420 DPI` 以及无线 ADB 二维码配对。

## 下载使用（Windows 64 位）

前往 [Releases](https://github.com/1hwsawf/scrcpy-desk/releases) 页面下载单一文件 `ScrcpyDesk-v0.1.1-win64.exe`，双击即可运行。

## 开源协议

MIT License
