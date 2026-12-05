# Scrcpy Desk v0.1.6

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

## v0.1.6 重点更新与交互修复

- **新增「弱网缓冲延迟」功能（0.1s – 3.0s，默认关闭）**：在「投屏设置 → 画质与帧率」中新增独立开关，开启后支持 `0.1s – 3.0s`（`100ms – 3000ms`）步进滑块与 `0.2s / 0.5s / 1.0s / 2.0s / 3.0s` 一键预设，自动同步下发 `--video-buffer` 与 `--audio-buffer` 抗抖动缓冲，大幅提升弱网/高丢包环境下的观看流畅度。
- **底部抽屉 1:1 物理跟手拉动**：扩大底部把手热区至 `28px`，彻底修复此前单帧位移阈值导致拉不动的问题；支持实时跟手滑动、速度惯性与位置阈值吸附、抓手光标与拖拽高亮反馈。
- **Material Design 3 开关与滑块深度修复**：重构 `studio_toggle` 为标准 M3 Switch（修复关闭态圆柄过大撞边问题，新增悬停/按压光晕与弹性形变、160ms 平滑过渡）；统一 `studio_slider` 命中与绘制坐标消除滑块跳动与首帧延迟，新增悬停光晕与步进吸附。
- **应用列表长按拖拽固定体验优化**：拖动图标时在顶部展示常驻 M3 投放条（滚动到列表底部也能顺利拖入），新增长按进度圆环反馈与防误触点击保护。

## 下载使用（Windows 64 位）

前往 [Releases](https://github.com/1hwsawf/scrcpy-desk/releases) 页面下载单一文件 `ScrcpyDesk-v0.1.6-win64.exe`，双击即可运行。

## 开源协议

MIT License
