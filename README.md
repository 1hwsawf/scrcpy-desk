# Scrcpy Desk v0.3.3 — iOS 26 Liquid Glass Edition

一款使用 **Rust 后端** + **1:1 iOS 26 液态玻璃（Liquid Glass）视觉引擎** 构建的极简 Android 投屏、虚拟显示器、摄像头与文件管理桌面工具，基于 [scrcpy v5.0.1](https://github.com/Genymobile/scrcpy)。

- **1:1 iOS 26 Liquid Glass 沉浸式界面与悬浮钛金属手机壳**：精确复刻 `405×864` 钛金属手机壳与 `ios_26_liquid_glass_1_1_simulator` 视觉及物理弹簧交互——液态极光/蔚蓝海浪/暮色紫霞/深邃暗夜四套动态墙纸、真实高斯模糊毛玻璃 Dock 坞、灵动岛实时投屏/传输进度与多路会话胶囊、四页弹簧翻页主屏、实时手机预览 `2×2` 玻璃小组件、控制中心、通知中心、Haptic Touch 长按/右键菜单与纯 Rust `tools/build_ui` 离线 Tailwind CSS v3 编译管线（零 Python 运行时、无任何外部 CDN 依赖）。
- **全部设置按 iOS 26「设置」App 风格系统分类**：顶部设备档案卡（切换设备/自定义别名/唤醒熄屏/重启 ADB），配合 4 大清晰分组——连接与模式（默认模式/无线调试与扫码配对/通知同步/实时预览）、投屏核心参数（虚拟显示器/画质与 0.1–1.0s 弱网缓冲延迟/音频与键鼠控制/摄像头采集）、窗口与外观（浅色与深色双预览卡/四套墙纸/主窗口置顶/75%–115% 外壳缩放与托盘电源行为）、路径与关于（截图目录/自定义引擎路径/清理缓存/快捷键速查/语言切换）。
- **单文件 EXE 开箱即用**：内置精简官方 `scrcpy v5.0.1` + `adb`，基于 Windows 原生 Edge WebView2 运行时，无需 Electron，支持全局快捷键（`Ctrl+K` / `Ctrl+1..4` / `Ctrl+Shift+S` / `Ctrl+/`）、快速文本注入（Push Text）与独立桌面快捷方式。

## v0.3.3 核心更新

- **1:1 复刻 iOS 26 Liquid Glass 交互与全套桌面增强**：融合 `405×864` 悬浮钛金属外壳、窗口置顶（📌）与外壳缩放滑块、全球/单窗口快捷键体系、灵动岛多会话前置胶囊与文件传输进度、负一屏 5 键真机快捷遥控条、投屏控制台 Push Text / 12 键遥控 / 3 档画质预设 / 排障引导与单应用 6 预设专属画幅弹窗。
- **纯 Rust UI 构建流水线 (`tools/build_ui`) 与 100+ 安全稳定性加固**：通过 `erkamyaman/rust-anything` 将前端组装脚本重写为纯 Rust Cargo Workspace 成员（消除 Python 依赖）；新增受保护远程根目录拦截、ADB 参数 `--` 防护、配置文件 `.json.tmp` 原子写入、预览异步竞态令牌、剪贴板自动降级与非致命异常兜底。
- **iOS 26 风格「文件 / 虚拟屏 / 无线配对」原生生态**：文件管理支持类型过滤胶囊、点击面包屑、单击选中/双击打开安装、Ctrl/Shift 多选、`F5` 目录刷新、悬停行内按钮与 Windows 资源管理器全窗口毛玻璃拖放上传；虚拟屏中心支持热刷新与独立应用参数配置；无线配对内置原生二维码扫码与 mDNS 自动发现。

## 下载使用（Windows 64 位）

前往 [Releases](https://github.com/1hwsawf/scrcpy-desk/releases) 页面下载单一文件 `ScrcpyDesk-v0.3.3-win64.exe`，双击即可运行。

## 开源协议

MIT License
