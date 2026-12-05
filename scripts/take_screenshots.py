#!/usr/bin/env python3
"""
Scrcpy Desk · MD3 UI 批量截图脚本
在 Xvfb 虚拟显示上逐个场景+主题启动 app, 等待渲染后用 ImageMagick import 截图
"""
import subprocess
import time
import os
import signal
import sys

OUT_DIR = "/workspace/dist/screenshots/md3"
BIN = "/workspace/target/x86_64-unknown-linux-gnu/debug/scrcpy-desk"
DISPLAY = ":100"
RENDER_WAIT = 8  # 秒, 等窗口渲染完成

os.makedirs(OUT_DIR, exist_ok=True)

SCENES = {
    "main":     ["--demo"],
    "drawer":   ["--demo", "--drawer"],
    "settings": ["--demo", "--settings"],
    "files":    ["--demo", "--files"],
    "wireless": ["--demo", "--tab-wireless"],
}
THEMES = ["light", "dark"]

def kill_residual():
    """杀掉残留的 scrcpy-desk 进程"""
    try:
        subprocess.run(["pkill", "-9", "-f", "scrcpy-desk"], 
                      capture_output=True, timeout=5)
    except Exception:
        pass
    time.sleep(0.5)

def take_screenshot(scene_name, theme_name, app_args):
    fname = f"{scene_name}_{theme_name}.png"
    fpath = os.path.join(OUT_DIR, fname)
    
    # 启动 app
    env = os.environ.copy()
    env["DISPLAY"] = DISPLAY
    
    proc = subprocess.Popen(
        [BIN] + app_args,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        env=env,
    )
    
    # 等待渲染
    time.sleep(RENDER_WAIT)
    
    # 检查是否还活着
    if proc.poll() is not None:
        print(f"  ✗ 进程已退出 (code={proc.returncode})")
        return False
    
    # 截图
    try:
        result = subprocess.run(
            ["import", "-window", "root", fpath],
            capture_output=True, timeout=15, env=env,
        )
        if result.returncode != 0:
            print(f"  ✗ import 失败: {result.stderr.decode().strip()}")
            proc.terminate()
            proc.wait(timeout=3)
            return False
        
        size = os.path.getsize(fpath)
        print(f"  ✓ {fname} ({size:,} bytes)")
    except Exception as e:
        print(f"  ✗ 截图异常: {e}")
        proc.terminate()
        proc.wait(timeout=3)
        return False
    
    # 杀 app
    try:
        proc.terminate()
        proc.wait(timeout=3)
    except subprocess.TimeoutExpired:
        proc.kill()
        proc.wait(timeout=2)
    
    return True

def main():
    print(f"📸 Scrcpy Desk MD3 UI 截图")
    print(f"  DISPLAY={DISPLAY}")
    print(f"  BIN={BIN}")
    print(f"  OUT={OUT_DIR}")
    print(f"  组合: {len(SCENES)} 场景 × {len(THEMES)} 主题 = {len(SCENES)*len(THEMES)} 张")
    print()
    
    if not os.path.exists(BIN):
        print(f"✗ binary 不存在: {BIN}")
        sys.exit(1)
    
    results = []
    for scene in SCENES:
        for theme in THEMES:
            kill_residual()
            theme_arg = f"--{theme}"
            args = SCENES[scene] + [theme_arg]
            print(f"▶ {scene:10s} + {theme:5s}  →  ", end="", flush=True)
            ok = take_screenshot(scene, theme, args)
            results.append((scene, theme, ok))
            time.sleep(1)
    
    # 汇总
    print("\n📊 汇总:")
    ok_count = sum(1 for _, _, ok in results if ok)
    fail_count = len(results) - ok_count
    for scene, theme, ok in results:
        mark = "✓" if ok else "✗"
        print(f"  {mark} {scene}_{theme}.png")
    print(f"\n共 {ok_count}/{len(results)} 成功, {fail_count} 失败")
    
    # 清理
    kill_residual()
    
    return 0 if fail_count == 0 else 1

if __name__ == "__main__":
    sys.exit(main())
