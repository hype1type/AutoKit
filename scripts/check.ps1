# 交付前的统一检查门（AGENTS.md §5.1）。
#
# 用法：
#   ./scripts/check.ps1            # 全跑
#   ./scripts/check.ps1 -Fast      # 跳过端到端（pdf 渲染那条要十几秒）
#
# 任何一项失败，整体退出码非 0。**不要**绕过它交付。

param(
    [switch]$Fast
)

$ErrorActionPreference = 'Continue'
$root = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
Set-Location $root

$results = @()
function Step($name, $block) {
    Write-Host ""
    Write-Host "=== $name ===" -ForegroundColor Cyan
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    & $block
    $code = $LASTEXITCODE
    $sw.Stop()
    $script:results += [pscustomobject]@{
        Name   = $name
        Ok     = ($code -eq 0)
        Second = [math]::Round($sw.Elapsed.TotalSeconds, 1)
    }
    if ($code -ne 0) {
        Write-Host "失败：$name（退出码 $code）" -ForegroundColor Red
    }
}

# 规模盘点（AGENTS.md §1.2）：只报告，不判失败 —— 存量还有几个文件超限。
# 目的不是卡人，是让「超了多少」每次交付都看得见，而不是拆到一半才发现。
Write-Host ""
Write-Host "=== 规模盘点（§1.2） ===" -ForegroundColor Cyan
$limits = @(
    @{ Dir = 'ui/src/views';            Filter = '*.vue'; Max = 900 },
    @{ Dir = 'ui/src/components';       Filter = '*.vue'; Max = 600 },
    @{ Dir = 'ui/src/composables';      Filter = '*.ts';  Max = 300 },
    @{ Dir = 'ui/src/ui';               Filter = '*.ts';  Max = 400 },
    @{ Dir = 'crates/carre-core/src';   Filter = '*.rs';  Max = 800 },
    @{ Dir = 'crates/carre-tauri/src/commands'; Filter = '*.rs'; Max = 800 }
)
$over = @()
foreach ($limit in $limits) {
    Get-ChildItem -Path $limit.Dir -Filter $limit.Filter -Recurse -File -ErrorAction SilentlyContinue |
        ForEach-Object {
            # 不用 Get-Content / Measure-Object：仓库里 CRLF 与 LF 混着（§5.6），
            # 两种写法在不同换行下数出来的行数不一样。ReadAllLines 只认 \n，稳定。
            $lines = [System.IO.File]::ReadAllLines($_.FullName).Count
            if ($lines -gt $limit.Max) {
                $over += [pscustomobject]@{
                    Lines = $lines
                    Max   = $limit.Max
                    File  = $_.FullName.Substring($root.Length + 1).Replace('\', '/')
                }
            }
        }
}
if ($over.Count -eq 0) {
    Write-Host "  没有超限文件。" -ForegroundColor Green
} else {
    $over | Sort-Object Lines -Descending | ForEach-Object {
        Write-Host ("  {0,5} 行（上限 {1}）  {2}" -f $_.Lines, $_.Max, $_.File) -ForegroundColor Yellow
    }
    Write-Host "  超限要先拆再加功能（§1.2）。" -ForegroundColor Yellow
}

Step 'core 单测' { cargo test -p carre-core --quiet }
Step 'MCP 单测' { cargo test -p carre-mcp --quiet }
Step 'command 层单测' { cargo test -p carre-tauri --lib --quiet }
if (-not $Fast) {
    Step '端到端测试' { cargo test -p carre-tauri --tests --quiet }
}

# 前端没有 pnpm 在 PATH 里时走本地 node（AGENTS.md 里也写了这条）
$ui = Join-Path $root 'ui'
Step '前端单测' {
    Push-Location $ui
    # dot 报告器：默认那个会一行行刷动态界面，在日志里很难看
    node ./node_modules/vitest/vitest.mjs run --reporter=dot
    Pop-Location
}
Step '前端类型检查' {
    Push-Location $ui
    node ./node_modules/vue-tsc/bin/vue-tsc.js --noEmit
    Pop-Location
}
Step '前端构建' {
    Push-Location $ui
    node ./node_modules/vite/bin/vite.js build
    Pop-Location
}

Write-Host ""
Write-Host "===== 汇总 =====" -ForegroundColor Cyan
$results | ForEach-Object {
    $mark = if ($_.Ok) { 'OK  ' } else { 'FAIL' }
    $color = if ($_.Ok) { 'Green' } else { 'Red' }
    Write-Host ("  [{0}] {1,-16} {2,6}s" -f $mark, $_.Name, $_.Second) -ForegroundColor $color
}

$failed = @($results | Where-Object { -not $_.Ok })
if ($failed.Count -gt 0) {
    Write-Host ""
    Write-Host "$($failed.Count) 项失败，不要交付。" -ForegroundColor Red
    exit 1
}

Write-Host ""
Write-Host "全部通过。" -ForegroundColor Green
exit 0
