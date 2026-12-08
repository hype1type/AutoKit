# 跑本工作区构建出来的 CarRe（不装安装包、不动 D:\CarRe 里的旧 exe）。
#
# 为什么需要这个脚本：
#   本目录是一个 git worktree，源码与 D:\CarRe 共享，但**数据目录不跟着走**。
#   程序启动时会从 exe 所在目录向上找「含 carre/data/standard_parts.json 的目录」，
#   找不到就退回 exe 目录 —— 结果是一个空库（设置、目录、数据页全没有）。
#   所以这里显式给 CARRE_HOME。
#
# 用法（仓库根）：
#   & .\scripts\run.ps1                    # 跑 target\debug
#   & .\scripts\run.ps1 -Release           # 跑 target\release
#   & .\scripts\run.ps1 -Home "E:\CarRe"   # 换一份数据
#
# 注意：本文件必须存成 UTF-8 BOM，否则 PowerShell 5.1 按 ANSI 读会把中文注释拆坏。

param(
    [switch]$Release,
    # 数据根：内含 carre\data\standard_parts.json 的那一层
    # 参数名不能叫 Home：$HOME 是 PowerShell 的自动只读变量（用户目录），
    # 绑定参数时会直接报「无法覆盖变量 Home」。命令行仍可用 -Home（靠别名）。
    [Alias('Home')]
    [string]$DataHome = 'D:\CarRe'
)

$ErrorActionPreference = 'Stop'

$root = Split-Path -Parent $PSScriptRoot
if ($Release) {
    $exe = Join-Path $root 'target\release\carre-tauri.exe'
} else {
    $exe = Join-Path $root 'target\debug\carre-tauri.exe'
}

if (-not (Test-Path $exe)) {
    Write-Host "找不到 $exe" -ForegroundColor Red
    Write-Host "先构建：cargo build -p carre-tauri --offline" -ForegroundColor Yellow
    exit 1
}

$marker = Join-Path $DataHome 'carre\data\standard_parts.json'
if (-not (Test-Path $marker)) {
    Write-Host "数据目录不对：$DataHome 下没有 carre\data\standard_parts.json" -ForegroundColor Red
    Write-Host "用 -Home 指定真正含 carre\ 的那一层（默认 D:\CarRe）" -ForegroundColor Yellow
    exit 1
}

$built = (Get-Item $exe).LastWriteTime
Write-Host "exe    : $exe" -ForegroundColor DarkGray
Write-Host "构建于 : $built" -ForegroundColor DarkGray
Write-Host "数据   : $DataHome\carre" -ForegroundColor DarkGray

$env:CARRE_HOME = $DataHome
# 工作目录也放在数据根，脚本 / 主题里写相对路径时才不会跑到 target 下面
Push-Location $DataHome
try {
    # 不加 -Wait：CarRe 是 GUI，脚本立刻退出即可
    Start-Process -FilePath $exe -WorkingDirectory $DataHome
} finally {
    Pop-Location
}
