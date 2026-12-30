# 一键构建：前端 dist -> release exe -> NSIS 安装包。
#
# 顺序不能反：Tauri 把 ui/dist **内嵌进 exe**（编译期），所以前端必须先构建。
# 需要出安装包时用 Tauri CLI；只要 exe 的时候 -NoBundle 更快。
#
# 用法（仓库根）：
#   & .\scripts\build.ps1                  # 前端 + release + NSIS 安装包
#   & .\scripts\build.ps1 -NoBundle        # 只出 exe
#   & .\scripts\build.ps1 -Fast            # release 快速验证（关闭 LTO、自动跳过 NSIS）
#   & .\scripts\build.ps1 -DebugBuild      # debug 构建（带控制台，便于看 panic）
#
# 两个 PowerShell 5.1 的坑（都踩过了）：
#  1. .ps1 不带 BOM 时按 ANSI 读，中文注释会被拆坏语法 —— 本文件存成 **UTF-8 BOM**；
#  2. `$ErrorActionPreference='Stop'` 下，原生程序往 stderr 写一行（pnpm/vite 会）
#     会被当成终止错误。所以原生调用统一走下面的 Invoke-Native：合并 stderr、
#     只认退出码。
param(
    [switch]$NoBundle,
    [switch]$DebugBuild,
    [switch]$Fast
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

# 跑一次原生命令：输出照旧打屏，但只按退出码判成败。
function Invoke-Native {
    param(
        [Parameter(Mandatory = $true)][string]$Exe,
        [Parameter(ValueFromRemainingArguments = $true)][string[]]$Arguments
    )
    $previous = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        & $Exe @Arguments 2>&1 | ForEach-Object { "$_" } | Write-Host
        return $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $previous
    }
}

# pnpm 不一定在全局 PATH 上（换过 Node 版本、只装了 corepack 的机器很常见）。
# 依次找：PATH 上的 pnpm -> corepack 里的 pnpm -> 直接说清楚缺什么。
$pnpmPrefix = @()
if (-not (Get-Command pnpm -ErrorAction SilentlyContinue)) {
    if (Get-Command corepack -ErrorAction SilentlyContinue) {
        $pnpmPrefix = @('corepack', 'pnpm')
        Write-Host '==> PATH 上没有 pnpm，改用 corepack pnpm' -ForegroundColor Yellow
    } else {
        throw '找不到 pnpm：请先装 Node 20+（自带 corepack）或执行 npm i -g pnpm'
    }
}

function Invoke-Pnpm {
    param([Parameter(ValueFromRemainingArguments = $true)][string[]]$Arguments)
    if ($pnpmPrefix.Count -eq 0) {
        return (Invoke-Native pnpm @Arguments)
    }
    return (Invoke-Native $pnpmPrefix[0] @($pnpmPrefix[1..($pnpmPrefix.Count - 1)]) @Arguments)
}

Write-Host '==> 构建前端（ui/dist）' -ForegroundColor Cyan
Push-Location (Join-Path $root 'ui')
try {
    if (-not (Test-Path 'node_modules')) {
        if ((Invoke-Pnpm install) -ne 0) { throw 'pnpm install 失败' }
    }
    if ((Invoke-Pnpm build) -ne 0) { throw '前端构建失败' }
} finally {
    Pop-Location
}

$tauri = Join-Path $root 'ui\node_modules\.bin\tauri.cmd'
if (-not (Test-Path $tauri)) {
    throw "找不到 Tauri CLI，先在 ui/ 里跑一次 pnpm install：$tauri"
}

# 先构建独立 MCP 程序（默认只读，可在设置页开启受控写入；Windows 端通过 stdio 启动它）。
# Tauri 的 externalBin 需要带目标三元组后缀的 sidecar 文件，放在 crates/carre-tauri/binaries/。
Write-Host '==> 构建 autokit-mcp（MCP stdio 程序，默认只读）' -ForegroundColor Cyan
$mcpArgs = @('build', '-p', 'carre-mcp', '--bin', 'autokit-mcp')
if (-not $DebugBuild) { $mcpArgs += '--release' }
if ((Invoke-Native cargo @mcpArgs) -ne 0) { throw 'autokit-mcp 构建失败' }
$profile = if ($DebugBuild) { 'debug' } else { 'release' }
$hostLine = (& rustc -vV 2>$null | Where-Object { $_ -like 'host:*' } | Select-Object -First 1)
if (-not $hostLine) { throw '无法通过 rustc -vV 解析目标三元组' }
$hostTriple = ($hostLine -replace '^host:\s*', '').Trim()
$mcpExe = Join-Path $root "target\$profile\autokit-mcp.exe"
if (-not (Test-Path $mcpExe)) { throw "找不到 autokit-mcp.exe：$mcpExe" }
$sidecarDir = Join-Path $root 'crates\carre-tauri\binaries'
New-Item -ItemType Directory -Force -Path $sidecarDir | Out-Null
$sidecar = Join-Path $sidecarDir "autokit-mcp-$hostTriple.exe"
Copy-Item $mcpExe $sidecar -Force
Write-Host "==> MCP sidecar: $sidecar" -ForegroundColor DarkGray

$tauriArgs = @('build', '--config', 'crates/carre-tauri/tauri.conf.json', '--config', 'crates/carre-tauri/tauri.windows.conf.json')
# `--debug` 时 Tauri 不会自动启用 custom-protocol，产出的 exe 会去连 devUrl
# （本项目没配 devUrl）—— 窗口能开、后端能连，界面就是一片白，且不报错。
# 所以 debug 必须显式带上这个 feature，把 ui/dist 打进 exe。
if ($DebugBuild) { $tauriArgs += '--debug'; $tauriArgs += '--features'; $tauriArgs += 'custom-protocol' }
if ($NoBundle -or $Fast) { $tauriArgs += '--no-bundle' }
if ($Fast -and $DebugBuild) {
    Write-Host '==> -Fast 只影响 release；DebugBuild 本身已经跳过 LTO' -ForegroundColor Yellow
}
# 快速 release：保留优化，但关闭最耗时的 LTO、恢复并行代码生成、去掉行号表。
# 用环境变量覆盖 profile，不需要改 Cargo.toml；正式发版不要带 -Fast。
if ($Fast -and -not $DebugBuild) {
    $env:CARGO_PROFILE_RELEASE_LTO = 'false'
    $env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS = '16'
    $env:CARGO_PROFILE_RELEASE_OPT_LEVEL = '2'
    $env:CARGO_PROFILE_RELEASE_DEBUG = '0'
    Write-Host '==> Fast release：lto=false / codegen-units=16 / opt-level=2 / debug=0 / 跳过 NSIS' -ForegroundColor Cyan
}

Write-Host "==> tauri $($tauriArgs -join ' ')" -ForegroundColor Cyan
if ((Invoke-Native $tauri @tauriArgs) -ne 0) { throw 'Tauri 构建失败' }

$exe = Join-Path $root "target\$profile\AutoKit.exe"
if (Test-Path $exe) {
    $size = [math]::Round((Get-Item $exe).Length / 1MB, 1)
    Write-Host "==> exe: $exe ($size MB)" -ForegroundColor Green
}
if (-not ($NoBundle -or $Fast)) {
    $nsis = Join-Path $root "target\$profile\bundle\nsis"
    if (Test-Path $nsis) {
        Get-ChildItem $nsis -Filter *.exe | ForEach-Object {
            $mb = [math]::Round($_.Length / 1MB, 2)
            Write-Host "==> 安装包: $($_.FullName) ($mb MB)" -ForegroundColor Green
        }
    } else {
        Write-Host '==> 没有找到 NSIS 产物（检查 tauri.conf.json 的 bundle.targets）' -ForegroundColor Yellow
    }
}
