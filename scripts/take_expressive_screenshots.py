#!/usr/bin/env python3
"""
Scrcpy Desk · MD3 Expressive · 三套预设 × 两主题 × 两核心场景 = 12 张对比图
"""
import subprocess, time, os, sys

OUT = "/workspace/dist/screenshots/expressive"
BIN = "/workspace/target/x86_64-unknown-linux-gnu/debug/scrcpy-desk"
DISP = ":100"
os.makedirs(OUT, exist_ok=True)

PRESETS = ["bold", "calm", "warm"]
SCENES = {"main": ["--demo"], "settings": ["--demo", "--settings"]}
THEMES = {"light": ["--light"], "dark": ["--dark"]}

def kill_residual():
    try: subprocess.run(["pkill", "-9", "-f", "scrcpy-desk"], capture_output=True, timeout=3)
    except: pass
    time.sleep(0.7)

def run_and_screenshot(preset, scene_name, scene_args, theme_name, theme_args):
    fname = f"{preset}_{scene_name}_{theme_name}.png"
    fpath = os.path.join(OUT, fname)
    
    kill_residual()
    env = os.environ.copy(); env["DISPLAY"] = DISP
    args = [BIN, "--preset", preset] + scene_args + theme_args
    proc = subprocess.Popen(args, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, env=env)
    time.sleep(8)
    
    if proc.poll() is not None:
        print(f"  ✗ {fname}: 进程退出 code={proc.returncode}")
        return False
    
    try:
        subprocess.run(["import", "-window", "root", fpath], capture_output=True, timeout=15, env=env, check=True)
        size = os.path.getsize(fpath)
        print(f"  ✓ {fname} ({size:,} bytes)")
    except Exception as e:
        print(f"  ✗ {fname}: {e}")
        proc.terminate()
        proc.wait(timeout=3)
        return False
    
    try:
        proc.terminate(); proc.wait(timeout=3)
    except:
        proc.kill(); proc.wait(timeout=2)
    return True

print(f"📸 MD3 Expressive 三套方向对比图")
print(f"  Presets: {PRESETS}")
print(f"  Scenes:  {list(SCENES.keys())}")
print(f"  Themes:  {list(THEMES.keys())}")
print()

results = []
for preset in PRESETS:
    for scene_name, scene_args in SCENES.items():
        for theme_name, theme_args in THEMES.items():
            print(f"▶ {preset:5s} / {scene_name:8s} / {theme_name:5s}  ", end="", flush=True)
            ok = run_and_screenshot(preset, scene_name, scene_args, theme_name, theme_args)
            results.append((preset, scene_name, theme_name, ok))
            time.sleep(0.5)

kill_residual()

print(f"\n📊 总计 {sum(1 for *_,ok in results if ok)}/{len(results)} 成功")
print(f"📁 输出目录: {OUT}")
