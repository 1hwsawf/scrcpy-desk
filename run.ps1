# ╔══════════════════════════════════════════════════════════════╗
# ║  Scrcpy Desk · MD3 UI Preview Runner                         ║
# ║  跨平台启动/构建脚本 (Windows PowerShell)                   ║
# ╚══════════════════════════════════════════════════════════════╝
#
# 用法:
#   pwsh -File run.ps1 build [-Release] [-Mingw] [-Native]       构建
#   pwsh -File run.ps1 run <场景> [主题]                         运行
#   pwsh -File run.ps1 check                                     cargo check
#   pwsh -File run.ps1 stop                                      停止
#   pwsh -File run.ps1 status                                    状态
#   pwsh -File run.ps1 dist                                      发布包
#
# 场景: main | drawer | settings | files | wireless
# 主题: light | dark

param(
    [Parameter(Position=0)]
    [ValidateSet('build','check','run','stop','status','dist','help')]
    [string]$Command = 'run',

    [Parameter(Position=1)]
    [string]$Scene = 'main',

    [Parameter(Position=2)]
    [string]$Theme = '',

    # build 选项
    [switch]$Release,
    [switch]$Mingw,
    [switch]$Native
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$ProjectDir = Split-Path -Parent $MyInvocation.MyCommand.Path
Set-Location $ProjectDir

$PidFile = Join-Path $ProjectDir '.scrcpy-desk.pid'
$LogFile = Join-Path $ProjectDir '.scrcpy-desk.log'

# ─── 彩色输出 ──────────────────────────────────────────────────
function Write-Info    ($s) { Write-Host "• $s" -ForegroundColor Cyan }
function Write-Success ($s) { Write-Host "✓ $s" -ForegroundColor Green }
function Write-Warn    ($s) { Write-Host "⚠ $s" -ForegroundColor Yellow }
function Write-Error2  ($s) { Write-Host "✗ $s" -ForegroundColor Red }

# ─── 工具函数 ──────────────────────────────────────────────────
function Get-HostTarget {
    $result = & rustc --print host-tuple 2>$null
    if ($LASTEXITCODE -eq 0 -and $result) { return $result.Trim() }
    return $null
}

function Get-MingwTarget {
    $hasMingwLinker = Get-Command x86_64-w64-mingw32-gcc -ErrorAction SilentlyContinue
    if (-not $hasMingwLinker) { return $null }
    $installed = & rustup target list --installed 2>$null
    if ($LASTEXITCODE -eq 0 -and ($installed -match 'x86_64-pc-windows-gnu')) {
        return 'x86_64-pc-windows-gnu'
    }
    return $null
}

function Get-BinPath {
    param([string]$Target, [string]$Profile = 'debug')
    $ext = if ($Target -match 'windows') { '.exe' } else { '' }
    return (Join-Path $ProjectDir "target/$Target/$Profile/scrcpy-desk$ext")
}

function Stop-ExistingInstance {
    if (Test-Path $PidFile) {
        $pidContent = Get-Content $PidFile -Raw
        if ($pidContent) {
            $pid = [int]$pidContent.Trim()
            $proc = Get-Process -Id $pid -ErrorAction SilentlyContinue
            if ($proc) {
                Stop-Process -Id $pid -Force -ErrorAction SilentlyContinue
                Start-Sleep -Milliseconds 500
                Write-Success "已停止 PID=$pid"
            }
        }
        Remove-Item $PidFile -Force -ErrorAction SilentlyContinue
    }
}

# ─── 构建 ──────────────────────────────────────────────────────
function Invoke-Build {
    param(
        [bool]$WantRelease,
        [bool]$WantMingw,
        [bool]$WantNative
    )

    $profile = if ($WantRelease) { 'release' } else { 'debug' }
    $targets = @()
    $hostTarget = Get-HostTarget
    $mingwTarget = Get-MingwTarget

    if (-not $WantMingw -and -not $WantNative) {
        # 自动检测
        if ($hostTarget) { $targets += $hostTarget }
        if ($mingwTarget) { $targets += $mingwTarget }
    }
    if ($WantNative -and $hostTarget) { $targets += $hostTarget }
    if ($WantMingw) {
        if (-not $mingwTarget) {
            Write-Error2 'mingw toolchain 未就绪 (需要 x86_64-w64-mingw32-gcc + rustup target)'
            exit 1
        }
        $targets += $mingwTarget
    }

    if ($targets.Count -eq 0) {
        Write-Error2 '没有可用的构建 target'
        exit 1
    }

    foreach ($target in $targets) {
        Write-Info "构建: target=$target profile=$profile"
        $args = @('build', '--target', $target)
        if ($WantRelease) { $args += '--release' }
        & cargo @args
        if ($LASTEXITCODE -ne 0) {
            Write-Error2 "构建失败: target=$target"
            exit 1
        }
        $bin = Get-BinPath $target $profile
        if (Test-Path $bin) {
            $size = (Get-Item $bin).Length / 1MB
            Write-Success "✓ $bin ({0:N1} MB)" -f $size
        }
    }
}

# ─── 检查 ──────────────────────────────────────────────────────
function Invoke-Check {
    Write-Info 'cargo check (快速验证编译)'
    & cargo check
    if ($LASTEXITCODE -eq 0) {
        Write-Success '✓ 所有模块编译通过'
    } else {
        Write-Error2 '编译失败'
        exit 1
    }
}

# ─── 运行 ──────────────────────────────────────────────────────
function Invoke-Run {
    param([string]$Scene, [string]$Theme)

    Stop-ExistingInstance

    $hostTarget = Get-HostTarget
    if (-not $hostTarget) {
        Write-Error2 '无法识别本机 Rust target'
        exit 1
    }

    $bin = Get-BinPath $hostTarget 'debug'

    if (-not (Test-Path $bin)) {
        Write-Info "未找到 $bin, 先构建..."
        Invoke-Build -WantRelease:$false -WantMingw:$false -WantNative:$true
        $bin = Get-BinPath $hostTarget 'debug'
    }

    $runArgs = @('--demo')

    switch ($Scene) {
        'drawer'   { $runArgs += '--drawer' }
        'settings' { $runArgs += '--settings' }
        'files'    { $runArgs += '--files' }
        'wireless' { $runArgs += '--tab-wireless' }
        'main'     { }
        default    { Write-Warn "未知场景: $Scene, 使用 main" }
    }

    if ($Theme -eq 'light') { $runArgs += '--light' }
    elseif ($Theme -eq 'dark') { $runArgs += '--dark' }

    Write-Info "启动 Scrcpy Desk (demo 模式, 无需 adb 设备)"
    Write-Info "  Binary: $bin"
    Write-Info "  场景: $Scene"
    Write-Info "  参数: $($runArgs -join ' ')"

    # Windows 上 GUI 程序应使用 Start-Process 后台启动
    # 这样程序不会随 PowerShell 关闭而退出
    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = $bin
    $psi.Arguments = ($runArgs -join ' ')
    $psi.UseShellExecute = $false
    $psi.WorkingDirectory = $ProjectDir
    $psi.RedirectStandardOutput = $false
    $psi.RedirectStandardError = $false

    $proc = [System.Diagnostics.Process]::Start($psi)

    # 等待一下, 确认进程存活 (避免秒退假象)
    Start-Sleep -Seconds 2
    if (-not $proc.HasExited) {
        $proc.Id | Out-File $PidFile -Encoding ascii
        Write-Success "✓ Scrcpy Desk 已启动 (PID=$($proc.Id))"
        Write-Success "  停止: pwsh -File run.ps1 stop"
        Write-Success "  状态: pwsh -File run.ps1 status"
    } else {
        Write-Error2 "进程启动后立即退出了 (exit code=$($proc.ExitCode))"
        Write-Warn "如果是 GUI 秒退, 试试用 cmd.exe 直接运行看错误"
        exit 1
    }
}

# ─── 停止 ──────────────────────────────────────────────────────
function Invoke-Stop {
    Stop-ExistingInstance
}

# ─── 状态 ──────────────────────────────────────────────────────
function Invoke-Status {
    if (Test-Path $PidFile) {
        $pidContent = Get-Content $PidFile -Raw
        if ($pidContent) {
            $pid = [int]$pidContent.Trim()
            $proc = Get-Process -Id $pid -ErrorAction SilentlyContinue
            if ($proc) {
                Write-Success "✓ Scrcpy Desk 运行中 (PID=$pid)"
                if (Test-Path $LogFile) {
                    $last = Get-Content $LogFile -Tail 1
                    Write-Info "最近日志: $last"
                }
            } else {
                Write-Warn "PID 文件存在但进程 $pid 已退出"
                Remove-Item $PidFile -Force -ErrorAction SilentlyContinue
            }
        }
    } else {
        Write-Info '无运行中的实例'
    }
}

# ─── 发布包 ────────────────────────────────────────────────────
function Invoke-Dist {
    # Windows 本机构建 Windows release
    Write-Info '构建 Windows release...'
    Invoke-Build -WantRelease:$true -WantMingw:$false -WantNative:$true

    $hostTarget = Get-HostTarget
    $bin = Get-BinPath $hostTarget 'release'

    if (-not (Test-Path $bin)) {
        Write-Error2 "产物不存在: $bin"
        exit 1
    }

    $distDir = Join-Path $ProjectDir 'dist'
    $version = (Select-String -Path (Join-Path $ProjectDir 'Cargo.toml') -Pattern '^version' | Select-Object -First 1)
    $version = ($version.ToString() -replace '.*"', '') -replace '".*', ''
    $pkgName = "ScrcpyDesk-$version-windows-x64"

    $pkgDir = Join-Path $distDir $pkgName
    if (Test-Path $pkgDir) { Remove-Item $pkgDir -Recurse -Force }
    New-Item -ItemType Directory -Path $pkgDir -Force | Out-Null

    Copy-Item $bin $pkgDir
    $assetsDir = Join-Path $ProjectDir 'assets'
    if (Test-Path $assetsDir) {
        Copy-Item -Recurse $assetsDir $pkgDir
    }

    Write-Success "✓ 已生成发布目录: $pkgDir"
    Write-Info "用 PowerShell 压缩: Compress-Archive -Path '$pkgDir\*' -DestinationPath '$distDir\$pkgName.zip'"
}

# ─── 分发 ──────────────────────────────────────────────────────
switch ($Command) {
    'build'   { Invoke-Build -WantRelease:$Release.IsPresent -WantMingw:$Mingw.IsPresent -WantNative:$Native.IsPresent }
    'check'   { Invoke-Check }
    'run'     { Invoke-Run -Scene $Scene -Theme $Theme }
    'stop'    { Invoke-Stop }
    'status'  { Invoke-Status }
    'dist'    { Invoke-Dist }
    'help'    {
        Write-Host @'
Scrcpy Desk · MD3 UI Preview Runner (Windows)

用法:
  pwsh -File run.ps1 build [-Release] [-Mingw] [-Native]
  pwsh -File run.ps1 run <场景> [主题]
  pwsh -File run.ps1 check
  pwsh -File run.ps1 stop
  pwsh -File run.ps1 status
  pwsh -File run.ps1 dist

场景: main | drawer | settings | files | wireless
主题: light | dark

示例:
  pwsh -File run.ps1 run drawer light
  pwsh -File run.ps1 run settings dark
  pwsh -File run.ps1 build -Release -Mingw
'@
    }
    default { Write-Error2 "未知命令: $Command"; exit 1 }
}
