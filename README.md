# Scrcpy Desk v0.2.2

一款使用 **纯 Rust** 构建的极简、系统级 Liquid Glass 沉浸式 Android 投屏、虚拟显示器、摄像头与文件极客桌面工具，基于 [scrcpy v5.0.1](https://github.com/Genymobile/scrcpy)。

- **单文件 EXE 开箱即用**：精简剔除无关脚本/文档后将官方 `scrcpy v5.0.1` + `adb` 合并进单一 `ScrcpyDesk-v0.2.2-win64.exe`，首次启动自动解压并校验完整性，无需 Electron、无需 WebView2。
- **纯净无冗余**：专注稳定的投屏、虚拟显示器、摄像头、应用启动、文件极客与系统通知同步——**无 AI 功能、无自动化脚本、无任何付费项**。
- **1:1 对齐 iOS 26 Liquid Glass 纯 Rust 交互台**：默认 `420×880` 手机比例 4 页阻尼主屏，拉伸或全屏时自动切换为霜化玻璃左右双栏桌面；内置交互式灵动岛、控制中心、锁屏封面、`Ctrl+K` Spotlight、多任务应用切换器与原生阻尼动效「投屏设置」及桌面级「文件极客」。

## 界面预览

| 竖屏沉浸主控台 | 「投屏设置」 |
| :---: | :---: |
| <img src="assets/preview_portrait.png" alt="竖屏沉浸主控台" width="320" /> | <img src="assets/preview_settings.png" alt="投屏设置" width="320" /> |

<p align="center">
  <img src="assets/preview_wide.png" alt="大屏防重叠双栏工作台" width="760" />
</p>

## v0.2.2 更新亮点（详参 [AUDIT_v0.2.2_DIFFS_AND_OPTIMIZATIONS.md](AUDIT_v0.2.2_DIFFS_AND_OPTIMIZATIONS.md) 与 [CHANGELOG.md](CHANGELOG.md)）

- **Liquid Glass 图形与谐振弹簧引擎**：新增 4 子步弹簧物理引擎 (`Gentle / Snappy / Bouncy / Stiff`)、双程 $O(N)$ 可分离霜化背景模糊、`wp-aurora / ocean / sunset / night` 四套动态合成壁纸、$n=4.75$ 连续超椭圆图标裁切及 `Default / Dark / Tinted / Clear` 4 种图标外观，全端支持「降低透明度」「夜览护眼」「原彩显示」与亮度调整。
- **全功能纯 Rust 系统级壳层**：实装 54px 状态栏、4 态交互灵动岛、控制中心（双竖向亮度/音量滑动条即时下发手机调节 + 二级详控窗）、锁屏 Cover Sheet（3 种时钟字体 + 4 个实时组件 + 通知堆叠）、`Ctrl+K` 全局 Spotlight、`Ctrl+L` 锁屏、`Ctrl+/` 快捷键弹窗与多任务 3D 切换台。
- **工作台 4 页主屏、文件极客与设置升级**：竖屏新增 Today 负一屏（含 5 键无线遥控及文本推送）、`ios_jiggle_mode` 编辑模式与 App 资源库折叠文件夹；「文件极客」新增 `最近 / 浏览 / 收藏` 3 标签切换、5 类格式筛选、`.dotfile` 隐藏开关、网格 `•••` / APK 直装按钮与快捷复制路径；「投屏设置」升级 `29×29` 实色超椭圆分类、多关键词搜索、`09:41` 浅深预览、4 壁纸选择、`关于本机与诊断` 及 iOS 危险确认重置窗。
- **系统底层性能与安全全面加固**：`AppConfig` 增加 `.json.bak` 损坏备份与 `.tmp` 原子落盘；`adb` 远程命令补全 `--` 防注入、Strict 地址合法校验、`is_black_screen_rgba` 4× 提速与版本化原子缩略图；Windows 使用 Win32 `ShellExecuteW` 打开文件，修复 ConPTY 析构锁死；图标缓存每帧限流解码与 GPU 显存封顶；系统托盘支持双击显示及「全部停止投屏 / 立即截屏」。

## 下载使用（Windows 64 位）

前往 [Releases](https://github.com/1hwsawf/scrcpy-desk/releases) 页面下载单一文件 `ScrcpyDesk-v0.2.2-win64.exe`，双击即可运行。

## 开源协议

MIT License
