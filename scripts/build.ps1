# 一键构建：前端 dist -> release exe -> NSIS 安装包。
#
# 顺序不能反：Tauri 把 ui/dist **内嵌进 exe**（编译期），所以前端必须先构建。
# 需要出安装包时用 Tauri CLI；只要 exe 的时候 -NoBundle 更快。
#
# 用法（仓库根）：
#   & .\scripts\build.ps1                  # 前端 + release + NSIS 安装包
#   & .\scripts\build.ps1 -NoBundle        # 只出 exe
#   & .\scripts\build.ps1 -DebugBuild      # debug 构建（带控制台，便于看 panic）
#
# NOTE: keep this file pure ASCII —— Windows PowerShell 5.1 会把无 BOM 的
# .ps1 当 ANSI 读，中文会被拆坏。
param(
    [switch]$NoBundle,
    [switch]$DebugBuild
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

Write-Host '==> building frontend (ui/dist)' -ForegroundColor Cyan
Push-Location (Join-Path $root 'ui')
try {
    if (-not (Test-Path 'node_modules')) { pnpm install }
    pnpm build
    if ($LASTEXITCODE -ne 0) { throw 'frontend build failed' }
} finally {
    Pop-Location
}

$tauri = Join-Path $root 'ui\node_modules\.bin\tauri.cmd'
if (-not (Test-Path $tauri)) {
    throw "tauri CLI missing, run 'pnpm install' inside ui/ first: $tauri"
}

$tauriArgs = @('build', '--config', 'crates/carre-tauri/tauri.conf.json')
if ($DebugBuild) { $tauriArgs += '--debug' }
if ($NoBundle) { $tauriArgs += '--no-bundle' }

Write-Host "==> tauri $($tauriArgs -join ' ')" -ForegroundColor Cyan
& $tauri @tauriArgs
if ($LASTEXITCODE -ne 0) { throw 'tauri build failed' }

$profile = if ($DebugBuild) { 'debug' } else { 'release' }
$exe = Join-Path $root "target\$profile\carre-tauri.exe"
if (Test-Path $exe) {
    $size = [math]::Round((Get-Item $exe).Length / 1MB, 1)
    Write-Host "==> exe: $exe ($size MB)" -ForegroundColor Green
}
if (-not $NoBundle) {
    $nsis = Join-Path $root "target\$profile\bundle\nsis"
    if (Test-Path $nsis) {
        Get-ChildItem $nsis -Filter *.exe | ForEach-Object {
            Write-Host "==> installer: $($_.FullName)" -ForegroundColor Green
        }
    }
}
