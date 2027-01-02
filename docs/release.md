# 发布流程（构建产物 + 更新说明）

推送到 `master` 只会自动构建双端并把产物上传到该次 Actions 的 Artifacts，**不会创建 Release**。  
正式发版只需要推送一个 `v*` 标签，`.github/workflows/build.yml` 会在双端构建成功后自动创建/更新 GitHub Release。

## 1. 统一版本号

以下三处版本号必须一致（不一致时 Release job 会直接失败并列出差异）：

- `Cargo.toml` 的 `[workspace.package] version`
- `crates/carre-tauri/tauri.conf.json` 的 `version`
- `ui/package.json` 的 `version`

## 2. 补更新说明页记录

设置 → 更新说明的内容来自 `ui/src/ui/releaseNotesData.json`（随安装包内置，无需联网）。每次升版本号时同步在数组最前面补一条记录，字段为：

- `version`、`date`、`title`、`summary`、`modules`
- `sections`：按 `feat`（新功能）、`opt`（优化）、`fix`（修复）分组的 `items`

`ui/tests/releaseNotes.test.ts` 会校验最新记录的版本号与 `ui/package.json` 一致，并检查数据顺序与字段完整性；补完再跑单测，避免升了版本却漏写更新说明。

## 3. 写更新说明并打标签

用附注标签（`-a`）写更新说明，`--cleanup=verbatim` 用来保留 Markdown 标题前的 `#`（Git 默认会把它当注释删掉）：

```powershell
git tag -a v1.30.28 --cleanup=verbatim -m "## 更新说明
- 线束页支持双指缩放
- 修复电源页放弃修改后未恢复原值的问题

## 修复
- 修复某个已知问题"
git push origin v1.30.28
```

说明可以只写要点；如果只是轻量标签（没写说明），工作流会自动用「上一个 `v*` 标签..当前标签」的提交标题生成更新说明。首个版本没有上一个标签时，最多列出最近 20 条提交。

## 4. Release 页面会自动包含

- **更新说明**：附注标签正文（没有正文时自动生成）+ 上一个版本以来的提交记录
- **下载列表**：
  - `AutoKit_<版本>_windows_x64_setup.exe` — Windows 安装版（NSIS）
  - `AutoKit_<版本>_windows_x64_portable.exe` — Windows 免安装版
  - `AutoKit_<版本>_android_arm64.apk` — Android 签名版 APK（arm64）
- **构建信息**：标签、提交短哈希、对比链接

如果已有同名 Release，重新运行该标签的 workflow 会更新说明并覆盖上传同名资产（`gh release upload --clobber`）。

## 注意

- 只推 `master` 不会发 Release；需要发 Release 时再推 `v*` 标签。
- 删除或移动已发布标签不会自动删除 GitHub Release，需要在 Releases 页面手动处理。
- 打 Android APK / 发 Release 前必须过 `docs/android-ui-checklist.md` 的实机清单（下拉不出现原生黑底白字、浮层层级正确、线束清单各页签可滚到底、双端文件访问与顶部悬浮条不遮挡）；凡涉及安卓双端改动，按 `AGENTS.md` §5.8 同时检查 Windows 与 Android 两端；自动守卫在 `ui/tests/appSelect.test.ts` 与 `ui/tests/androidUiGuard.test.ts`。
- Android 发布构建通过环境变量 `CARGO_PROFILE_RELEASE_DEBUG=0`、`CARGO_PROFILE_RELEASE_STRIP=symbols` 关闭调试符号（CI 与 `scripts/android.ps1 -Release` 已内置）；直接手动执行 `tauri android build --apk` 时也要带上这两个变量，否则 `Cargo.toml` 中面向 Windows 崩溃定位的 `debug = "line-tables-only"` 会让原生库膨胀到约 128 MB。CI 会在签名前校验原生库体积，超过 60 MB 直接报错。