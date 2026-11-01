# Set one field under `ui` in carre/config/config.json, then print the result.
#
# Why a helper: the agent cannot click reliably in the WebView (DPI offsets), but
# the app restores `ui.active_tool` at startup -- so writing this file is the
# dependable way to open a specific tool page for a smoke screenshot.
#
# IMPORTANT: must write UTF-8 **without BOM**. core's `read_json` uses
# serde_json::from_str, and a leading BOM makes the whole config fall back to
# defaults (measured: window geometry and active_tool silently ignored).
#
# Usage:
#   & D:\CarRe\tools\set-ui.ps1 -Key active_tool -Value coverage
#   & D:\CarRe\tools\set-ui.ps1 -Key catalog_split -Value 0.4
#   & D:\CarRe\tools\set-ui.ps1 -Show
param(
    [string]$Key = "",
    [string]$Value = "",
    [switch]$Show
)

$path = "D:\CarRe\carre\config\config.json"
$text = [System.IO.File]::ReadAllText($path, [System.Text.Encoding]::UTF8)
$cfg = $text | ConvertFrom-Json

if ($Show -or -not $Key) {
    $cfg.ui | ConvertTo-Json -Depth 5
    return
}

$numeric = @('catalog_split', 'pick_ratio', 'parser_input_width')
if ($numeric -contains $Key) {
    $cfg.ui.$Key = [double]$Value
} elseif ($Value -eq 'true' -or $Value -eq 'false') {
    $cfg.ui.$Key = [bool]::Parse($Value)
} else {
    $cfg.ui.$Key = $Value
}

$json = $cfg | ConvertTo-Json -Depth 8
[System.IO.File]::WriteAllText($path, $json, (New-Object System.Text.UTF8Encoding($false)))
"set ui.$Key = $($cfg.ui.$Key)"
