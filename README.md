# Scrcpy Desk v0.1.9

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

## v0.1.9 动效、浅色磨砂视觉与桌面文件管理器全面重构

- **设置页物理弹簧阻尼转场与按压微交互**：参考 iOS / Android 15+ 原生设置页升级 GPU 合成层 `Push / Pop` 景深转场（`cubic-bezier(0.22, 1, 0.36, 1)`，280ms），支持 120Hz/240Hz 高刷屏丝滑渲染；新增卡片 120ms `:active` `scale(0.98)` 按压回弹、150ms 细腻悬停描边与 30ms 交错入场（Stagger）。
- **浅色主题（Light Theme）系统级磨砂玻璃升级（深色模式保持原有质感）**：全面弃用发灰浅紫色系，采用冷灰微光渐变画布（`#EEF2F6 → #E2E8F0`）+ 科技蓝（`#2563EB`）；虚拟桌面卡片升级为半透明白霜玻璃 + 内描边高光 + 径向图标微光 + 浅灰分辨率微胶囊徽章；顶部设备栏升级为悬浮玻璃胶囊并修复电池对齐与对比度；底部抽屉与分段控制器采用高密度白霜玻璃与深炭黑加粗选中态；「全部关闭 / 停止投屏」升级为低饱和珊瑚红磨砂按钮。
- **「文件极客」桌面级交互与高密度列表重构**：重构为标准桌面文件管理逻辑（单击选中、双击打开/安装、`Ctrl+Click` 跳选、`Shift+Click` 连选、左键空白处拖拽矩形框选、`↑/↓/Enter/Backspace/F2/Delete/Ctrl+F/Ctrl+A/Esc` 全快捷键）；行内按钮收敛为悬停/选中时显现（APK `安装` / `下载` / `···` 与行首复选框）；顶部改为可点击面包屑导航 + 返回上级按钮，支持全窗口毛玻璃拖拽上传提示；紧凑 48px 行高与 `32×32px` 圆角图标 + 等宽元数据对齐，底部状态栏与多选批量浮条平滑分离。

## 下载使用（Windows 64 位）

前往 [Releases](https://github.com/1hwsawf/scrcpy-desk/releases) 页面下载单一文件 `ScrcpyDesk-v0.1.9-win64.exe`，双击即可运行。

## 开源协议

MIT License
