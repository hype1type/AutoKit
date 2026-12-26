# 构建 Android APK（默认 arm64 Debug）。
#
# 用法：
#   ./scripts/android.ps1            # arm64 Debug APK
#   ./scripts/android.ps1 -Release   # arm64 Release APK
#
# 说明：Windows 未开启“开发人员模式”时，Tauri CLI 在把 Rust .so 链接进
# gen/android/app/src/main/jniLibs 时会因没有创建符号链接的权限而失败。
# 脚本检测到该情况后改为复制 .so，并让 Gradle 跳过 rustBuild 任务直接打包。
# 开启开发人员模式或以管理员身份运行终端时，Tauri CLI 会自己完成全部步骤。

param(
    [switch]$Release,
    [string]$Target = 'aarch64'
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
Set-Location $root

function Find-Toolchain {
    if (-not $env:ANDROID_HOME) {
        foreach ($candidate in @('D:\Android\Sdk', "$env:LOCALAPPDATA\Android\Sdk")) {
            if (Test-Path $candidate) { $env:ANDROID_HOME = $candidate; break }
        }
    }
    if (-not $env:ANDROID_HOME) { throw '找不到 Android SDK：请设置 ANDROID_HOME' }
    $env:ANDROID_SDK_ROOT = $env:ANDROID_HOME
    if (-not $env:NDK_HOME) {
        $ndk = Get-ChildItem (Join-Path $env:ANDROID_HOME 'ndk') -Directory -ErrorAction SilentlyContinue |
            Sort-Object Name -Descending | Select-Object -First 1
        if ($ndk) { $env:NDK_HOME = $ndk.FullName }
    }
    if (-not $env:JAVA_HOME) {
        $jdk = Get-ChildItem 'C:\Program Files\Eclipse Adoptium' -Directory -Filter 'jdk-17*' -ErrorAction SilentlyContinue |
            Select-Object -First 1
        if ($jdk) { $env:JAVA_HOME = $jdk.FullName }
    }
    if (-not $env:JAVA_HOME) { throw '找不到 JDK 17：请设置 JAVA_HOME' }
    $env:PATH = "$env:JAVA_HOME\bin;$env:ANDROID_HOME\platform-tools;$env:ANDROID_HOME\cmdline-tools\latest\bin;$env:PATH"
}

Find-Toolchain

$tauri = Join-Path $root 'ui\node_modules\.bin\tauri.cmd'
if (-not (Test-Path $tauri)) { throw "找不到 Tauri CLI：$tauri（先在 ui/ 下执行 pnpm install）" }
$config = 'crates/carre-tauri/tauri.conf.json'
$tauriArgs = @('android', 'build', '--apk', '--target', $Target, '--config', $config)
if (-not $Release) { $tauriArgs = @('android', 'build', '--debug') + $tauriArgs[2..($tauriArgs.Count - 1)] }

Write-Host "==> tauri $($tauriArgs -join ' ')" -ForegroundColor Cyan
$output = & $tauri @tauriArgs 2>&1
$code = $LASTEXITCODE
$output | ForEach-Object { Write-Host $_ }
if ($code -eq 0) {
    Write-Host 'Android APK 构建完成（Tauri CLI）' -ForegroundColor Green
    exit 0
}

$joined = ($output | Out-String)
if ($joined -notmatch 'symbolic link|符号链接') {
    throw "Android 构建失败（退出码 $code），且不是符号链接权限问题"
}

Write-Host '==> 当前 Windows 无符号链接权限，改用复制 .so + Gradle 打包' -ForegroundColor Yellow
$profileName = if ($Release) { 'release' } else { 'debug' }
$archCap = switch ($Target) {
    'aarch64' { 'Arm64' }
    'armv7'   { 'Arm' }
    'i686'    { 'X86' }
    'x86_64'  { 'X86_64' }
    default   { throw "不支持的 target：$Target" }
}
$abi = switch ($Target) {
    'aarch64' { 'arm64-v8a' }
    'armv7'   { 'armeabi-v7a' }
    'i686'    { 'x86' }
    'x86_64'  { 'x86_64' }
}
$apkVariant = switch ($Target) {
    'aarch64' { 'arm64' }
    'armv7'   { 'arm' }
    'i686'    { 'x86' }
    'x86_64'  { 'x86_64' }
}
$rustTarget = switch ($Target) {
    'aarch64' { 'aarch64-linux-android' }
    'armv7'   { 'armv7-linux-androideabi' }
    'i686'    { 'i686-linux-android' }
    'x86_64'  { 'x86_64-linux-android' }
    default   { throw "不支持的 target：$Target" }
}
$lib = Join-Path $root "target\$rustTarget\$profileName\libcarre_tauri_lib.so"
if (-not (Test-Path $lib)) { throw "Rust 动态库不存在：$lib（tauri 构建阶段失败）" }
$jniDir = Join-Path $root "crates\carre-tauri\gen\android\app\src\main\jniLibs\$abi"
New-Item -ItemType Directory -Force -Path $jniDir | Out-Null
Copy-Item $lib (Join-Path $jniDir 'libcarre_tauri_lib.so') -Force
Write-Host "==> 已复制 .so 到 jniLibs/$abi" -ForegroundColor Cyan

$gradleDir = Join-Path $root 'crates\carre-tauri\gen\android'
# 清掉旧 APK：zipflinger 增量重写时曾把上一次的 .so 留在文件空洞里，体积会翻倍。
Remove-Item (Join-Path $gradleDir "app\build\outputs\apk\$apkVariant") -Recurse -Force -ErrorAction SilentlyContinue
Push-Location $gradleDir
try {
    $task = "assemble$archCap$($profileName.Substring(0,1).ToUpper() + $profileName.Substring(1))"
    $skip = "rustBuild$archCap$($profileName.Substring(0,1).ToUpper() + $profileName.Substring(1))"
    & .\gradlew.bat $task -x $skip --console=plain
    if ($LASTEXITCODE -ne 0) { throw "Gradle 打包失败（退出码 $LASTEXITCODE）" }
} finally {
    Pop-Location
}
$apk = Get-ChildItem (Join-Path $gradleDir "app\build\outputs\apk\$apkVariant") -Recurse -Filter '*.apk' -ErrorAction SilentlyContinue |
    Sort-Object LastWriteTime -Descending | Select-Object -First 1
if ($apk) {
    Write-Host "APK：$($apk.FullName)（$([math]::Round($apk.Length / 1MB, 1)) MB）" -ForegroundColor Green
} else {
    throw "没有找到生成的 APK（输出目录：app/build/outputs/apk）"
}
