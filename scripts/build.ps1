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
# 两个 PowerShell 5.1 的坑（都踩过了）：
#  1. .ps1 不带 BOM 时按 ANSI 读，中文注释会被拆坏语法 —— 本文件存成 **UTF-8 BOM**；
#  2. `$ErrorActionPreference='Stop'` 下，原生程序往 stderr 写一行（pnpm/vite 会）
#     会被当成终止错误。所以原生调用统一走下面的 Invoke-Native：合并 stderr、
#     只认退出码。
param(
    [switch]$NoBundle,
    [switch]$DebugBuild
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

Write-Host '==> 构建前端（ui/dist）' -ForegroundColor Cyan
Push-Location (Join-Path $root 'ui')
try {
    if (-not (Test-Path 'node_modules')) {
        if ((Invoke-Native pnpm install) -ne 0) { throw 'pnpm install 失败' }
    }
    if ((Invoke-Native pnpm build) -ne 0) { throw '前端构建失败' }
} finally {
    Pop-Location
}

$tauri = Join-Path $root 'ui\node_modules\.bin\tauri.cmd'
if (-not (Test-Path $tauri)) {
    throw "找不到 Tauri CLI，先在 ui/ 里跑一次 pnpm install：$tauri"
}

$tauriArgs = @('build', '--config', 'crates/carre-tauri/tauri.conf.json')
if ($DebugBuild) { $tauriArgs += '--debug' }
if ($NoBundle) { $tauriArgs += '--no-bundle' }

Write-Host "==> tauri $($tauriArgs -join ' ')" -ForegroundColor Cyan
if ((Invoke-Native $tauri @tauriArgs) -ne 0) { throw 'Tauri 构建失败' }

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
            $mb = [math]::Round($_.Length / 1MB, 2)
            Write-Host "==> 安装包: $($_.FullName) ($mb MB)" -ForegroundColor Green
        }
    } else {
        Write-Host '==> 没有找到 NSIS 产物（检查 tauri.conf.json 的 bundle.targets）' -ForegroundColor Yellow
    }
}
