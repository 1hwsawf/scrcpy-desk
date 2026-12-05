#!/usr/bin/env bash
# ╔══════════════════════════════════════════════════════════════╗
# ║  Scrcpy Desk · MD3 UI Preview Runner                         ║
# ║  跨平台启动/构建脚本 (Linux / macOS)                         ║
# ╚══════════════════════════════════════════════════════════════╝
#
# 用法:
#   ./run.sh build [--release] [--mingw] [--native]     # 构建
#   ./run.sh run  [场景] [主题]                         # 运行 (自动构建)
#   ./run.sh check                                      # cargo check 快速验证
#   ./run.sh stop                                       # 停止上次启动的实例
#   ./run.sh status                                     # 查看运行状态
#   ./run.sh dist                                       # 构建 Windows 发布包
#
# 场景 (SCENE):
#   main          默认主屏 (设备列表 + 底部栏)
#   drawer        展开应用启动器抽屉
#   settings      设置页
#   files         文件管理器页
#   wireless      无线配网页
#
# 主题 (THEME):
#   light         强制浅色
#   dark          强制深色
#
# 示例:
#   ./run.sh run drawer light    # 应用抽屉 + 浅色主题
#   ./run.sh run settings dark   # 设置页 + 深色主题
#   ./run.sh build --release     # Linux native release
#   ./run.sh build --mingw       # 交叉编译 Windows exe
#
set -uo pipefail

PROJECT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$PROJECT_DIR" || exit 1

PID_FILE="$PROJECT_DIR/.scrcpy-desk.pid"
LOG_FILE="$PROJECT_DIR/.scrcpy-desk.log"

# ─── 颜色输出 ─────────────────────────────────────────────────
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
CYAN='\033[0;36m'
NC='\033[0m'

info()    { printf "${CYAN}•${NC} %s\n" "$*"; }
success() { printf "${GREEN}✓${NC} %s\n" "$*"; }
warn()    { printf "${YELLOW}⚠${NC} %s\n" "$*"; }
error()   { printf "${RED}✗${NC} %s\n" "$*"; }

# ─── 工具函数 ─────────────────────────────────────────────────
detect_platform() {
    case "$(uname -s)" in
        Linux) echo "linux" ;;
        Darwin) echo "macos" ;;
        *) echo "unknown" ;;
    esac
}

detect_target_triple() {
    if command -v x86_64-w64-mingw32-gcc >/dev/null 2>&1 \
        && rustup target list --installed 2>/dev/null | grep -q "x86_64-pc-windows-gnu"; then
        echo "x86_64-pc-windows-gnu"
    fi
}

bin_path_for() {
    local target="$1"
    local profile="${2:-debug}"
    local ext=""
    [[ "$target" == *"windows"* ]] && ext=".exe"
    echo "$PROJECT_DIR/target/$target/$profile/scrcpy-desk$ext"
}

# ─── 构建 ──────────────────────────────────────────────────────
cmd_build() {
    local release=0
    local want_mingw=0
    local want_native=0

    for arg in "$@"; do
        case "$arg" in
            --release) release=1 ;;
            --mingw)   want_mingw=1 ;;
            --native)  want_native=1 ;;
            *)         warn "未知参数: $arg" ;;
        esac
    done

    local profile="debug"
    [[ $release -eq 1 ]] && profile="release"

    local -a targets=()
    local native_triple
    native_triple="$(rustc --print host-tuple 2>/dev/null || echo '')"

    if [[ $want_mingw -eq 0 && $want_native -eq 0 ]]; then
        # 自动: Linux 上默认 native + mingw (如果 mingw 可用)
        [[ -n "$native_triple" ]] && targets+=("$native_triple")
        local mingw_triple
        mingw_triple="$(detect_target_triple)"
        [[ -n "$mingw_triple" ]] && targets+=("$mingw_triple")
    fi

    if [[ $want_native -eq 1 ]]; then
        [[ -n "$native_triple" ]] && targets+=("$native_triple")
    fi

    if [[ $want_mingw -eq 1 ]]; then
        local mingw_triple
        mingw_triple="$(detect_target_triple)"
        if [[ -z "$mingw_triple" ]]; then
            error "mingw toolchain 未就绪"
            warn "安装: apt install mingw-w64 && rustup target add x86_64-pc-windows-gnu"
            exit 1
        fi
        targets+=("$mingw_triple")
    fi

    if [[ ${#targets[@]} -eq 0 ]]; then
        error "没有可用的构建 target"
        exit 1
    fi

    for target in "${targets[@]}"; do
        info "构建: target=$target profile=$profile"
        local cmd=(cargo build --target "$target")
        [[ $release -eq 1 ]] && cmd+=(--release)
        if "${cmd[@]}" 2>&1; then
            local bin
            bin="$(bin_path_for "$target" "$profile")"
            if [[ -f "$bin" ]]; then
                local size
                size="$(du -h "$bin" | cut -f1)"
                success "✓ $bin ($size)"
            else
                warn "构建完成但未找到产物 $bin"
            fi
        else
            error "构建失败: target=$target"
            exit 1
        fi
    done
}

# ─── 检查 ──────────────────────────────────────────────────────
cmd_check() {
    info "cargo check (快速验证编译)"
    cargo check 2>&1 && success "✓ 所有模块编译通过" || { error "编译失败"; exit 1; }
}

# ─── 停止 ──────────────────────────────────────────────────────
cmd_stop() {
    if [[ -f "$PID_FILE" ]]; then
        local pid
        pid="$(cat "$PID_FILE")"
        if kill -0 "$pid" 2>/dev/null; then
            kill "$pid" 2>/dev/null || true
            sleep 0.5
            if kill -0 "$pid" 2>/dev/null; then
                warn "进程 $pid 未响应 SIGTERM, 发送 SIGKILL"
                kill -9 "$pid" 2>/dev/null || true
            fi
            success "✓ 已停止 PID=$pid"
        else
            warn "PID 文件存在但进程 $pid 已不存在"
        fi
        rm -f "$PID_FILE"
    else
        info "无运行中的实例 (PID 文件不存在)"
    fi
}

# ─── 状态 ──────────────────────────────────────────────────────
cmd_status() {
    if [[ -f "$PID_FILE" ]]; then
        local pid
        pid="$(cat "$PID_FILE")"
        if kill -0 "$pid" 2>/dev/null; then
            success "✓ Scrcpy Desk 运行中 (PID=$pid)"
            if [[ -f "$LOG_FILE" ]]; then
                local last_line
                last_line="$(tail -1 "$LOG_FILE")"
                info "最近日志: $last_line"
            fi
        else
            warn "PID 文件存在但进程 $pid 已退出"
            rm -f "$PID_FILE"
        fi
    else
        info "无运行中的实例"
    fi
}

# ─── 运行 ──────────────────────────────────────────────────────
cmd_run() {
    # 解析场景和主题
    local scene="main"
    local theme_args=()
    local demo=1  # 默认 demo 模式 (不需要设备连接也能预览 UI)

    for arg in "$@"; do
        case "$arg" in
            --) break ;;
            drawer)      scene="drawer" ;;
            settings|prefs) scene="settings" ;;
            files)       scene="files" ;;
            wireless)    scene="wireless" ;;
            main)        scene="main" ;;
            light)       theme_args+=(--light) ;;
            dark)        theme_args+=(--dark) ;;
            --demo)      demo=1 ;;
            --no-demo)   demo=0 ;;
            *) warn "忽略未知参数: $arg" ;;
        esac
    done

    # 停止之前可能残留的实例
    cmd_stop 2>/dev/null || true

    # 确定 target
    local native_triple
    native_triple="$(rustc --print host-tuple 2>/dev/null || echo '')"
    local target="$native_triple"
    local profile="debug"

    local bin
    bin="$(bin_path_for "$target" "$profile")"

    # 如果 binary 不存在, 先构建
    if [[ ! -f "$bin" ]]; then
        info "未找到 $bin, 先构建..."
        cmd_build --native
        bin="$(bin_path_for "$target" "$profile")"
        if [[ ! -f "$bin" ]]; then
            error "构建后仍未找到 binary: $bin"
            exit 1
        fi
    fi

    # 组装启动参数
    local -a run_args=()
    [[ $demo -eq 1 ]] && run_args+=(--demo)

    case "$scene" in
        drawer)        run_args+=(--drawer) ;;
        settings)      run_args+=(--settings) ;;
        files)         run_args+=(--files) ;;
        wireless)      run_args+=(--tab-wireless) ;;
        main)          : ;;  # 默认
    esac

    run_args+=("${theme_args[@]}")

    info "启动 Scrcpy Desk..."
    info "  Binary: $bin"
    info "  场景: $scene"
    info "  参数: ${run_args[*]}"
    [[ $demo -eq 1 ]] && info "  模式: DEMO (无需 adb 设备)"

    # 后台运行, 记录 PID 和日志
    nohup "$bin" "${run_args[@]}" >"$LOG_FILE" 2>&1 &
    local pid=$!
    echo "$pid" > "$PID_FILE"

    # 等待一小段时间, 确认进程存活 (避免秒退假象)
    sleep 2

    if kill -0 "$pid" 2>/dev/null; then
        success "✓ Scrcpy Desk 已启动 (PID=$pid)"
        success "  停止: $0 stop"
        success "  状态: $0 status"
    else
        error "进程启动后立即退出了 (PID=$pid)"
        warn "最近日志:"
        if [[ -f "$LOG_FILE" ]]; then
            tail -20 "$LOG_FILE" | sed 's/^/    /'
        fi
        rm -f "$PID_FILE"
        exit 1
    fi
}

# ─── 发布包 ─────────────────────────────────────────────────────
cmd_dist() {
    info "构建 Windows release..."
    cmd_build --release --mingw

    local mingw_triple
    mingw_triple="$(detect_target_triple)"
    if [[ -z "$mingw_triple" ]]; then
        error "mingw target 不可用"
        exit 1
    fi

    local bin
    bin="$(bin_path_for "$mingw_triple" "release")"
    if [[ ! -f "$bin" ]]; then
        error "产物不存在: $bin"
        exit 1
    fi

    local dist_dir="$PROJECT_DIR/dist"
    local pkg_name="ScrcpyDesk-$(cat "$PROJECT_DIR/Cargo.toml" | grep -E '^version' | head -1 | sed 's/.*"\(.*\)".*/\1/')-windows-x64"
    rm -rf "$dist_dir/$pkg_name"
    mkdir -p "$dist_dir/$pkg_name"

    cp "$bin" "$dist_dir/$pkg_name/"
    cp -r "$PROJECT_DIR/assets" "$dist_dir/$pkg_name/" 2>/dev/null || true

    cd "$dist_dir" && zip -r "${pkg_name}.zip" "$pkg_name" -q 2>/dev/null || \
    tar czf "${pkg_name}.tar.gz" "$pkg_name" 2>/dev/null || true

    success "✓ 发布包已生成: $dist_dir/${pkg_name}.zip"
    ls -lh "$dist_dir/"
}

# ─── 帮助 ──────────────────────────────────────────────────────
usage() {
    cat <<EOF
Scrcpy Desk · MD3 UI Preview Runner

用法:
  $0 build [--release] [--mingw] [--native]   构建 (默认 native + mingw)
  $0 check                                     cargo check 快速验证
  $0 run <场景> [主题]                         运行 GUI 预览
  $0 stop                                      停止运行中的实例
  $0 status                                    查看运行状态
  $0 dist                                      生成 Windows 发布包

场景:
  main / drawer / settings / files / wireless

主题:
  light / dark

示例:
  $0 run drawer light        # 应用抽屉 + 浅色主题
  $0 run settings dark       # 设置页 + 深色主题
  $0 build --mingw           # 交叉编译 Windows exe
  $0 dist                    # 生成发布 zip
EOF
}

# ─── 主分发 ──────────────────────────────────────────────────
main() {
    local cmd="${1:-run}"
    shift 2>/dev/null || true

    case "$cmd" in
        build)   cmd_build "$@" ;;
        check)   cmd_check ;;
        run)     cmd_run "$@" ;;
        stop)    cmd_stop ;;
        status)  cmd_status ;;
        dist)    cmd_dist ;;
        help|-h|--help) usage ;;
        *)       error "未知命令: $cmd"; usage; exit 1 ;;
    esac
}

main "$@"
