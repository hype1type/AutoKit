# 构建 Android APK（默认 arm64 Debug）。
#
# 用法：
#   ./scripts/android.ps1                    # arm64 Debug APK
#   ./scripts/android.ps1 -Release           # arm64 Release APK
#   ./scripts/android.ps1 -Release -Fast     # Release 快速验证（关闭 LTO / 并行代码生成）
#
# 说明：Windows 未开启“开发人员模式”时，Tauri CLI 在把 Rust .so 链接进
# gen/android/app/src/main/jniLibs 时会因没有创建符号链接的权限而失败。
# 脚本检测到该情况后改为复制 .so，并让 Gradle 跳过 rustBuild 任务直接打包。
# 开启开发人员模式或以管理员身份运行终端时，Tauri CLI 会自己完成全部步骤。

param(
    [switch]$Release,
    [switch]$Fast,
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

function Get-ApkVariant {
    param([string]$TargetName)
    switch ($TargetName) {
        'aarch64' { return 'arm64' }
        'armv7'   { return 'arm' }
        'i686'    { return 'x86' }
        'x86_64'  { return 'x86_64' }
        default   { throw "不支持的 target：$TargetName" }
    }
}

function Sign-ReleaseApk {
    param([Parameter(Mandatory = $true)][string]$ApkPath)
    $buildTools = Get-ChildItem (Join-Path $env:ANDROID_HOME 'build-tools') -Directory -ErrorAction SilentlyContinue |
        Sort-Object Name -Descending | Select-Object -First 1
    if (-not $buildTools) { throw '找不到 Android build-tools（需要 zipalign / apksigner）' }

    $keystore = if ($env:AUTOKIT_ANDROID_KEYSTORE) { $env:AUTOKIT_ANDROID_KEYSTORE } else { Join-Path $env:USERPROFILE '.android\debug.keystore' }
    if (-not (Test-Path $keystore)) {
        throw "找不到签名 keystore：$keystore（可设置 AUTOKIT_ANDROID_KEYSTORE）"
    }
    $usingDebugKey = ($keystore -like '*debug.keystore')
    $alias = if ($env:AUTOKIT_ANDROID_KEY_ALIAS) { $env:AUTOKIT_ANDROID_KEY_ALIAS } elseif ($usingDebugKey) { 'androiddebugkey' } else { throw '请设置 AUTOKIT_ANDROID_KEY_ALIAS' }
    $ksPass = if ($env:AUTOKIT_ANDROID_KS_PASS) { $env:AUTOKIT_ANDROID_KS_PASS } elseif ($usingDebugKey) { 'android' } else { throw '请设置 AUTOKIT_ANDROID_KS_PASS' }
    $keyPass = if ($env:AUTOKIT_ANDROID_KEY_PASS) { $env:AUTOKIT_ANDROID_KEY_PASS } else { $ksPass }

    $dir = Split-Path -Parent $ApkPath
    $base = [System.IO.Path]::GetFileNameWithoutExtension($ApkPath) -replace '-unsigned$', ''
    $aligned = Join-Path $dir "$base-aligned.apk"
    $signed = Join-Path $dir "$base-signed.apk"
    & (Join-Path $buildTools.FullName 'zipalign.exe') -f -p 4 $ApkPath $aligned
    if ($LASTEXITCODE -ne 0) { throw 'zipalign 失败' }
    & (Join-Path $buildTools.FullName 'apksigner.bat') sign `
        --ks $keystore --ks-key-alias $alias `
        --ks-pass "pass:$ksPass" --key-pass "pass:$keyPass" `
        --v2-signing-enabled true --v3-signing-enabled true `
        --out $signed $aligned
    $signCode = $LASTEXITCODE
    Remove-Item $aligned -Force -ErrorAction SilentlyContinue
    if ($signCode -ne 0) { throw "apksigner 签名失败（退出码 $signCode）" }
    if ($usingDebugKey) {
        Write-Host '==> Release APK 使用 Android debug keystore 签名（可安装测试；正式发布请设置 AUTOKIT_ANDROID_KEYSTORE / KEY_ALIAS / KS_PASS）' -ForegroundColor Yellow
    }
    return $signed
}

Find-Toolchain

$tauri = Join-Path $root 'ui\node_modules\.bin\tauri.cmd'
if (-not (Test-Path $tauri)) { throw "找不到 Tauri CLI：$tauri（先在 ui/ 下执行 pnpm install）" }
$apkVariant = Get-ApkVariant $Target
$apkDir = Join-Path $root "crates\carre-tauri\gen\android\app\build\outputs\apk\$apkVariant"
$config = 'crates/carre-tauri/tauri.conf.json'
$tauriArgs = @('android', 'build', '--apk', '--target', $Target, '--config', $config)
if (-not $Release) { $tauriArgs = @('android', 'build', '--debug') + $tauriArgs[2..($tauriArgs.Count - 1)] }
# Android 发布构建不需要 Windows 端崩溃行号表的调试信息；保留 Cargo.toml 的
# debug="line-tables-only" 会把 .so 从约 18 MB 撑到 120 MB+。用环境变量只覆盖本次
# Android 构建的 release profile，不影响桌面端配置。
if ($Release) {
    $env:CARGO_PROFILE_RELEASE_DEBUG = '0'
    $env:CARGO_PROFILE_RELEASE_STRIP = 'symbols'
}
if ($Fast -and -not $Release) {
    Write-Host '==> -Fast 只影响 release；当前是 Debug 构建，已忽略' -ForegroundColor Yellow
}
# 快速 release：保留优化，但关闭最耗时的 LTO、恢复并行代码生成。
# 用环境变量覆盖 profile，不需要改 Cargo.toml；正式发版不要带 -Fast。
if ($Fast -and $Release) {
    $env:CARGO_PROFILE_RELEASE_LTO = 'false'
    $env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS = '16'
    $env:CARGO_PROFILE_RELEASE_OPT_LEVEL = '2'
    Write-Host '==> Fast release：lto=false / codegen-units=16 / opt-level=2（debug=0 / strip=symbols 已默认开启）' -ForegroundColor Cyan
}

Write-Host "==> tauri $($tauriArgs -join ' ')" -ForegroundColor Cyan
$output = & $tauri @tauriArgs 2>&1
$code = $LASTEXITCODE
$output | ForEach-Object { Write-Host $_ }
if ($code -eq 0) {
    if ($Release) {
        $apk = Get-ChildItem $apkDir -Recurse -Filter '*.apk' -ErrorAction SilentlyContinue |
            Sort-Object LastWriteTime -Descending | Select-Object -First 1
        if ($apk) {
            $signed = Sign-ReleaseApk $apk.FullName
            $signedItem = Get-Item $signed
            Write-Host "APK：$($signedItem.FullName)（$([math]::Round($signedItem.Length / 1MB, 1)) MB）" -ForegroundColor Green
        } else {
            Write-Host '==> Tauri CLI 构建完成，但没有找到 APK 用于签名' -ForegroundColor Yellow
        }
    }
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
$apkVariant = Get-ApkVariant $Target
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
$jniLib = Join-Path $jniDir 'libcarre_tauri_lib.so'
if ($Release) {
    $strip = Get-ChildItem (Join-Path $env:NDK_HOME 'toolchains\llvm\prebuilt') -Recurse -Filter 'llvm-strip.exe' -ErrorAction SilentlyContinue |
        Select-Object -First 1
    if (-not $strip) { throw '找不到 NDK llvm-strip.exe，无法 strip release 动态库' }
    Copy-Item $lib $jniLib -Force
    & $strip.FullName --strip-unneeded $jniLib
    if ($LASTEXITCODE -ne 0) { throw "llvm-strip 失败（退出码 $LASTEXITCODE）" }
    Write-Host "==> 已 strip release .so：$([math]::Round((Get-Item $lib).Length / 1MB, 1)) MB -> $([math]::Round((Get-Item $jniLib).Length / 1MB, 1)) MB" -ForegroundColor Cyan
} else {
    Copy-Item $lib $jniLib -Force
}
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
    if ($Release) {
        $apk = Get-Item (Sign-ReleaseApk $apk.FullName)
    }
    Write-Host "APK：$($apk.FullName)（$([math]::Round($apk.Length / 1MB, 1)) MB）" -ForegroundColor Green
} else {
    throw "没有找到生成的 APK（输出目录：app/build/outputs/apk）"
}
