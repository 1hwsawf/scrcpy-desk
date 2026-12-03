# Scrcpy Desk v0.0.16

一款使用 **纯 Rust** 构建的极简、Android 17 Material 3 Expressive 风格沉浸式 Android 投屏、虚拟显示器、摄像头与文件管理桌面工具，基于 [scrcpy v5.0.1](https://github.com/Genymobile/scrcpy)。

- **单文件 EXE 开箱即用**：精简剔除无关脚本/文档后将官方 `scrcpy v5.0.1` + `adb` 合并进单一 `ScrcpyDesk.exe`，首次启动自动解压缓存，无需 Electron、无需 WebView2。
- **纯净无冗余**：专注稳定的投屏、虚拟显示器、摄像头、应用启动、文件管理与系统通知同步——**无 AI 功能、无自动化脚本、无任何付费项**。
- **自适应双形态工作台**：默认 `420×880` 手机比例沉浸式竖屏窗口，拉伸或全屏时自动切换为防重叠左右双栏桌面；内置 Android 17 风格全窗口「投屏设置」与「文件管理」。

## 界面预览

| 竖屏沉浸主控台 | Android 17「投屏设置」 |
| :---: | :---: |
| <img src="assets/preview_portrait.png" alt="竖屏沉浸主控台" width="320" /> | <img src="assets/preview_settings.png" alt="Android 17 投屏设置" width="320" /> |

<p align="center">
  <img src="assets/preview_wide.png" alt="大屏防重叠双栏工作台" width="760" />
</p>

## v0.0.16 核心特性与设计升级

- **全面对齐 Android 17 Material 3 Expressive 规范**：采用全胶囊按钮（Full-Pill）、`46×26` 渐扩滑块 Switch 开关、圆角矢量勾选框、无多余标题栏叉号的 `28px` 模态弹窗，以及柔和 Tonal 容器配色与统一 6 级排版字号（`22 / 17 / 15 / 13.5 / 12.5 / 11.5`）。
- **Android 17 原生「投屏设置」与「文件管理」**：设置主/子页均采用分组圆角卡片（外置分组标题、卡片内齐整行高与极克制分隔线），移除底部冗余手势条；文件管理以整窗口形式常驻应用入口。
- **Android 17 横向胶囊电量图标 & Popover 设备菜单**：顶部栏配备 Android 17 彩色编码横向胶囊电池（充电绿 + 闪电、低电量红、分色裁切百分比）与左上角紧贴按钮展开的设备 Popover 菜单。
- **物理阻尼滑块动效与主按钮联动**：模式切换（实体主屏 / 虚拟屏 / 摄像头）底层采用独立胶囊滑块 `260ms` 平滑位移与按压微缩反馈，并联动主按钮文案淡入与垂直微位移。
- **应用管理与虚拟屏体验优化**：支持长按拖动添加「常用应用」、右键单应用自定义分辨率/DPI、虚拟屏默认 `1080×2400 / 420 DPI`（修复高分屏应用异常缩放问题）以及无线 ADB 二维码配对。

## 下载使用（Windows 64 位）

前往 [Releases](https://github.com/1hwsawf/scrcpy-desk/releases) 页面下载单一文件 `ScrcpyDesk-v0.0.16-win64.exe`，双击即可运行。

## 开源协议

MIT License
