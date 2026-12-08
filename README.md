# Scrcpy Desk v0.3.4 — iOS 26 Liquid Glass Edition

一款使用 **Rust 后端** + **1:1 iOS 26 液态玻璃（Liquid Glass）视觉引擎** 构建的极简 Android 投屏、虚拟显示器、摄像头与文件管理桌面工具，基于 [scrcpy v5.0.1](https://github.com/Genymobile/scrcpy)。

- **1:1 iOS 26 Liquid Glass 沉浸式界面与悬浮钛金属手机壳**：精确复刻 `405×864` 钛金属手机壳与 `ios_26_liquid_glass_1_1_simulator` 视觉及物理弹簧交互——液态极光/蔚蓝海浪/暮色紫霞/深邃暗夜四套动态墙纸、真实高斯模糊毛玻璃 Dock 坞、灵动岛实时投屏/传输进度与多路会话胶囊、四页弹簧翻页主屏、实时手机预览 `2×2` 玻璃小组件、控制中心、通知中心、Haptic Touch 长按/右键菜单与纯 Rust `tools/build_ui` 离线 Tailwind CSS v3 编译管线（零 Python 运行时、无任何外部 CDN 依赖）。
- **全部设置按 iOS 26「设置」App 风格系统分类**：顶部设备档案卡（切换设备/自定义别名/唤醒熄屏/重启 ADB），配合 4 大清晰分组——连接与模式（默认模式/无线调试与扫码配对/通知同步/实时预览）、投屏核心参数（虚拟显示器/画质与 0.1–1.0s 弱网缓冲延迟/音频与键鼠控制/摄像头采集）、窗口与外观（浅色与深色双预览卡/四套墙纸/主窗口置顶/75%–115% 外壳缩放与托盘电源行为）、路径与关于（截图目录/自定义引擎路径/清理缓存/快捷键速查/语言切换）。
- **单文件 EXE 开箱即用**：内置精简官方 `scrcpy v5.0.1` + `adb`，基于 Windows 原生 Edge WebView2 运行时，无需 Electron，支持全局快捷键（`Ctrl+K` / `Ctrl+1..4` / `Ctrl+Shift+S` / `Ctrl+/`）、快速文本注入（Push Text）与独立桌面快捷方式。

## v0.3.4 核心更新

- **对照 `ios.html` 完成 56 项 1:1 视觉与物理交互对齐**：补全 `.ios26-nav-pill`、`.ios26-seg-track`/`.ios26-seg-btn`、`.ios26-floating-tabbar` 与 `.ios-list-card` 高光，收窄顶部拖拽区并校准窗口控制胶囊；新增 **Clear Glass（透明玻璃图标）** 模式、主屏/Dock 真实 Android 未读角标、App Switcher 真实虚拟屏/自定义卡与长按移除、控制中心媒体硬件键联动、通知中心相机快捷启动、4 子步 RK4 物理弹簧引擎、4 层交互互斥与统一 `Esc` 栈，锁屏与负一屏全面接入真实设备状态。
- **56 项全栈工程与安全优化（见 `AUDIT_v0.3.4_DIFFS_AND_OPTIMIZATIONS.md`）**：
  - 后端：加固 `rename_remote_path` 与 `escape_adb_input_text` 大括号转义、优化符号链接分类与通知 `HH:MM` 本地时间格式；修复 mDNS 扫码竞态、`SendText` 乐观成功提示、物理音频 340ms 非阻塞重启与统一 `capture_dir` 解析；支持英文模式窗口标题与相机自定义标题，拦截最小化/超界窗口位置与 PowerShell Toast 换行注入。
  - 前端：消除预览图像断连残留与 `preview_ready` 冗余重绘；修复文件管理器 `DOC` 正则死分支、深层左滑返回、网格复选框与操作菜单、面包屑右滚、`Ctrl+A` 可见项限定及剪贴板安全降级。

## 下载使用（Windows 64 位）

前往 [Releases](https://github.com/1hwsawf/scrcpy-desk/releases) 页面下载单一文件 `ScrcpyDesk-v0.3.4-win64.exe`，双击即可运行。

## 开源协议

MIT License
