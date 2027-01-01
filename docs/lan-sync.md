# 局域网双端同步（Windows ↔ Android）

设置 → **双端同步**（Android 端在设置页同样可见）。两端在同一 Wi-Fi / 局域网下，把 A 端（共享端）的 `carre/data/` 内容同步到 B 端（本机）。

实现全部在 Rust 侧：`crates/carre-core/src/sync/`（快照、内置 HTTP、UDP 发现、SQLite 合并）；Tauri 命令在 `crates/carre-tauri/src/commands/sync.rs`；界面在 `ui/src/components/settings/SyncPane.vue` 与三个 `Sync*Group.vue` 子组件。

## 使用步骤

1. **A 端**：设置 → 双端同步 → 填设备名（可选）→「开始共享」。界面会显示形如 `192.168.1.8:47821` 的连接地址；Windows 端还会在同一张卡片右侧显示该地址的二维码。
2. **B 端**：设置 → 双端同步 → 安卓端点右上角「扫码添加」打开实时取景页，对准 Windows 端「本机共享」卡片里的二维码，识别成功后自动填入地址并连接预览；也可以点「扫描设备」找到 A 并点击选择，或手动填入 A 的地址后「连接并预览」。
3. 选择同步方式与资料库范围后点开始：
   - **增量同步（推荐）**：只下载大小或哈希有变化的文件；`db/autokit.db` 按表主键合并——A 的同主键行覆盖本机，本机独有行保留，**不传播删除**；无主键表跳过；非数据库文件同名覆盖，本机独有文件保留。
   - **覆盖同步**：用 A 端副本替换本机基础数据；本机独有的基础文件（含侧车文件）先移入 `data/.trash/sync-overwrite-<时间>/`，数据库不保留本机独有行。
   - **资料库范围（含 library / 不含 library）**：独立于增量 / 覆盖的选项。**不含 library** 时不下载、不替换本机 `data/library/`，覆盖同步也会显式保留本机资料库；**含 library** 时把规格图片、规格分片、标准件 / 接插件库等一并同步（覆盖同步会用共享端资料库替换本机，本机独有旧资料文件移入回收站）。不含 library 的新设备可能出现记录存在但缺规格图片 / 分片，可之后再选含 library 补同步。
4. 同步前自动调用 `backup::make(base, "同步前")`；下方「同步前备份与恢复」可随时还原，也可在双端界面里点「删除」彻底删掉选中的备份（`delete_backup`，不碰当前数据）。同步/还原失败时错误信息会带上保留的备份名。整库备份不再复制汽车标准件图片目录 `data/library/specs/images/`（约 300 MB，旧布局 `data/specs/images/` 同样跳过），规格分片与其它数据照常备份。

## 同步范围

- **开始共享时只做基础快照**：复制 `db/autokit.db`、`json/`（页面、模板、线束项目 JSON、脚本/宏等）及 `data/` 根下其他小文件（清单路径仍相对 `carre/data/`）。**不复制也不预先哈希 `data/library/`**，所以开始共享不再因几百 MB 图片变慢。
- **资料库按需同步**：`data/library/`（标准件 / 接插件库、规格分片与图片等）仅在客户端选择「含 library」时由共享端实时提供：
  - 共享端首次收到资料库清单请求时扫描目录生成清单，并用 `carre/sync/library-hash-cache.json` 按「路径 + 大小 + 修改时间」缓存哈希；之后未变化的文件不再重读，重建共享快照时保留这份缓存。
  - 资料库文件直接从共享端原始 `data/library/` 提供，不预先生成整份图片快照；共享期间清单按首次请求时生成一次，文件被改动时会因大小 / 哈希校验失败而中止同步，重新开启共享可刷新清单。
- **不会同步**：`carre/config/`（授权、界面偏好、外部程序路径、数据根配置）、日志、`backups/`、`.trash/`、`sync/`、`ai.json`、以及 `.tmp` / `.importing` / SQLite `-wal` / `-shm` / `-journal` 临时文件。
- **`.trash` 不是同步来的**：两端各自的 `data/.trash/` 都不进清单（任意层级的 `.trash` / `backups` / `sync` 目录都会被排除与校验拒绝）；覆盖同步写入本机前，会把本机独有的旧文件按原相对路径挪进本机 `data/.trash/sync-overwrite-<时间>/`（增量同步只在「目录要被文件替换」时移入 `sync-incremental-<时间>/`）。选择「不含 library」时本机 `data/library/` 下所有文件都不会被当作「本机独有」清走。Windows 与 Android 的「回收站 → 同步覆盖」都能看到这些快照：行首箭头展开可看具体文件相对路径（接口最多列前 100 份）；小于 1 KB 的大小按 B 显示、不再四舍五入成 `0 KB`；空目录快照不显示。还原只补回当前不存在的路径，同名文件跳过不覆盖；也可以彻底删除 / 清空这一栏。留在 `data/.trash/` 根部、既不是 `sync-*` 快照也不属于原理图 `schematic/` 的历史遗留条目（如 `legacy-json-*`、`storage-legacy-*`、`manual-db-restore-*`、`db-sidecars-*` 和散文件）集中在「回收站 → 历史遗留」，可展开看清单并彻底删除 / 清空；内部路径可能属于旧布局，因此不提供自动还原。
- 共享端生成快照前会先 `wal_checkpoint(TRUNCATE)` 把 WAL 并回主库。

## 协议要点

| 项 | 值 |
|---|---|
| 应用标识 | `autokit-sync` |
| 协议版本 | `3`（`PROTOCOL_VERSION`；v3 = 共享快照排除 `library/`，资料库清单与文件按需端点提供。v1 / v2 客户端会被直接拒绝，需两端同步升级） |
| TCP 端口 | 默认 `47821`，被占用时退回系统分配的端口（以界面显示地址为准） |
| UDP 发现端口 | `47823`，探针 `AUTOKIT_SYNC_DISCOVER_V1` |
| HTTP 路径 | `/autokit-sync/ping`、`/autokit-sync/manifest`、`/autokit-sync/file?i=<index>`、`/autokit-sync/library-manifest`、`/autokit-sync/library/file?i=<index>` |

- 清单包含每个文件的相对路径、大小、FNV-1a 哈希；下载后逐个核对大小与哈希，全部通过才进入备份与应用阶段。
- 路径校验拒绝绝对路径、反斜杠、盘符、`..`、重复/大小写冲突、任意层级的 `.trash` / `backups` / `sync` 受保护目录。
- 增量同步在写本机文件前比较两库 `PRAGMA user_version`，不一致直接报错且不改本机数据。
- 请求/响应为纯 `std::net` 实现，不依赖 WebView 网络栈；Android 端 `usesCleartextTraffic=false` 不影响原生 TCP / UDP。

## 常见问题

- **扫描不到设备**：路由器可能拦截 UDP 广播或两台设备不在同一网段；直接用 A 端显示的地址手动连接即可。
- **扫码添加（二维码）**：二维码内容就是 A 端的 `IP:端口` 地址（如 `192.168.31.16:47821`），由 core `sync::qr` 编码成模块矩阵、Windows 前端画成 SVG。安卓端「扫码添加」打开应用内实时扫码页：CameraX 相机预览逐帧取景，ZXing core 在 Kotlin 侧直接解二维码（纯 Java、不依赖 Google Play 服务），识别成功立即返回地址并连接预览，无需按快门。首次使用会申请相机权限；取景框内没识别出来时靠近屏幕、保持二维码完整入框，或调整距离让画面清晰对焦即可；前端再用 `parseQrAddress` 校验格式并自动连接预览。
- **Android 17 报 `Operation not permitted` / 连接超时**：Android 17（API 37）起，targetSdk 37 的应用默认被拦在局域网外（UDP 广播返回 `EPERM`，TCP 连接超时）。首次进入「双端同步」页会弹出系统授权框，请允许「附近的设备」权限；如果点过拒绝，点页面顶部提示条的「去授权」，或到 系统设置 → 应用 → 汽车工具箱 → 权限 里手动开启。更低版本 Android 不需要这个权限。
- **Windows 防火墙**：首次开启共享如弹出提示，请允许入站（当前网络为「公用」时也要勾选，或把 Wi-Fi 改成「专用网络」）。端口被占用时界面会显示实际端口，不需要手改。
- **Android 存储**：设置页的同步面板会读写应用数据目录；不需要额外授予文件管理权限。
- **同步后其他页面还是旧数据**：后端在 `sync_pull` / `restore_backup` 成功后会 `reload()` 并 `reload_connector_library()`；前端会重新拉取页面目录与项目列表。仍停留在某个编辑页时，重新进入即可看到最新内容。
- **同步失败**：本机数据在「备份前」失败（下载、校验、取消、版本不兼容）时不会被修改；应用阶段失败可用保留的备份还原。

## 测试

```powershell
cargo test -p carre-core --lib sync
cd ui; npm run typecheck; npm test
```

核心单测在 `crates/carre-core/src/sync/sync_tests.rs`：覆盖快照生成与清单校验、覆盖 / 增量文件同步、资料库开始共享不复制 / 按需同步、不含 library 覆盖保留本机资料库、含 library 覆盖替换并回收旧资料文件、清理本机独有文件进回收站、SQLite 主键合并（保留本机独有行、A 覆盖同键、不传播删除）与 schema 版本不兼容拒绝、地址解析等。二维码编码单测在 `crates/carre-core/src/sync/qr_tests.rs`（生成矩阵是合法方阵、三个角带标准定位图形、不同内容矩阵不同、空内容报错）；前端二维码地址解析用例在 `ui/tests/syncFormat.test.ts`。