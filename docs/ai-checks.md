# AI 识别规格图 → 生成校核文件（实现方案）

> 状态：待评审 · 版本：v1 草案 · 日期：2026-11-08
> 相关代码：`commands/checks.rs`、`ui/src/api/checks.ts`、`校核prompt.md`、`docs/../AGENTS.md`

---

## 1. 目标与范围

**目标**：在 CarRe 里选中一个编号，一键读取它已挂的规格图，交给多模态模型按 `校核prompt` 的约束转成
`CheckFile` JSON，经结构校验与人工确认后落盘到 `carre/data/checks/<组键>.json`。

**形态**：carre-tauri 直连 **OpenAI 兼容**的 `chat/completions`（`base_url` + `model` + `api_key` 可配）。
不做 MCP —— MCP 只是给外部 AI 客户端的工具面，本身不解决视觉识别，且会让打包分发依赖第三方客户端。

### v1 做

- 单编号、单图（默认「规格」槽位）、单表
- 识别 → 校验 → 预览（可改）→ 确认 → 落盘
- 覆盖前自动留历史；失败可重试；错误说人话

### v1 不做（明确划出去，避免范围蔓延）

| 不做 | 原因 / 挪到 |
|---|---|
| 多图合并成一张表 | 技术条件图通常不是尺寸表；v1.1 再上 `tables[]` |
| 全库批量识别 | 成本与准确性都要先验证一批；届时用同一套命令包个循环，或写脚本 |
| 识别后直接落盘（无人确认） | 表格转置、单位、公差符号错一次就是错数据，必须有预览 |
| 本地 OCR / CV 预处理 | 与"一个 exe，不装外部组件"的选型一致，但收益不明，暂不引入 |
| 断点续跑 / 结果缓存 | v1.1 视批量需求再加 |

---

## 2. 总体链路

```
选编号(code)
  → slots(state, code)                      取该编号三槽位实际图片（含组借用）
  → 读字节 → 按长边缩到 image_max_edge → JPEG q88
  → Vision::recognize(images, prompt, note)  ureq + spawn_blocking，超时可配
  → core::check::parse_model_output(raw)    剥围栏 / 去 BOM / 结构校验 → CheckFile + warnings
  → 前端预览（可改表格、看 warnings、看是否覆盖）
  → check_ai_save(code, file)               → save_check_file（= check_import 的口径）
  → checks/<组键>.json + _history 留旧份
```

失败重试：`parse_model_output` 报错时，把**错误文本**作为一条 user 消息回灌一次
（「你的输出不是合法 JSON：<err>，请只输出一个 JSON 对象」），最多 2 次。仍失败 → 报错并保留原始输出供排查。

---

## 3. 数据契约

### 3.1 `CheckFile` 下沉到 core

现状：`CheckFile` / `CheckMeta` / `CheckColumn` 定义在 `crates/carre-tauri/src/commands/checks.rs`。
AI 也要解析同一份格式，按 AGENTS §1「换一个入口还得跑一遍 → 放 core」，**下沉到
`crates/carre-core/src/check.rs`**，command 层改为 `use carre_core::check::{CheckFile, ...}`。

### 3.2 新增一个可选字段（向后兼容）

```rust
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CheckMeta {
    // …原有字段不动…
    /// 这份文件是 AI 识别出来的：模型 / prompt 版本 / 时间 / 图片数。
    /// 手写或导入的文件没有这一段。
    #[serde(default, rename = "识别", skip_serializing_if = "Option::is_none")]
    pub ai: Option<AiTrace>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiTrace {
    pub model: String,
    #[serde(rename = "prompt版本")]
    pub prompt_version: String,
    pub at: String,
    pub images: usize,
}
```

只加可选字段、不升 `格式版本`（`schema.rs` 只管 page/template；checks 文件不在版本门禁内，
旧程序读到 `识别` 会 IgnoreUnknown 而不是崩）。**但要在 `read_file` 里保留原始文本**，
避免「旧版程序读进来再写回」时把 `识别` 字段抹掉 —— v1 不做写回，记录在案即可。

---

## 4. 新增/改动文件清单

| 文件 | 类型 | 内容 |
|---|---|---|
| `crates/carre-core/src/check.rs` | 新 ✅ | `CheckFile` 系列 + `parse_model_output()` + `CHECK_PROMPT` + `CHECK_PROMPT_VERSION` |
| `crates/carre-core/src/check_prompt.md` | 新 ✅ | 从 `校核prompt.md` **裁剪出给模型看的部分**（只保留输出要求 / 结构 / 转换规则 / 自检） |
| `crates/carre-core/src/lib.rs` | 改 ✅ | `pub mod check;` + 三个类型 re-export |
| `crates/carre-core/src/backup.rs` | 改 ✅ | `SKIP_FILES = ["ai.json"]` + 用例 |
| `crates/carre-core/src/catalog.rs` | 改 ✅ | `write_atomic` 从 `pub(crate)` 放开成 `pub`（AGENTS §4.2 要求所有 JSON 落盘都走它） |
| `crates/carre-tauri/src/ai.rs` | 新 ✅ | `AiConfig` / `Provider`、`build_payload`、`trait Vision` + `HttpVision`、`recognize_with`（带一次回灌重试）；781 行 |
| `crates/carre-tauri/src/ai/tiles.rs` | 新 ✅ | 图片预处理：超宽缩放、按总像素切片（带重叠）、片数超限整图缩小、JPEG 编码；247 行（拆出来才没让 `ai.rs` 破 800） |
| `crates/carre-tauri/src/commands/checks_ai.rs` | 新 ✅ | `check_ai_recognize` / `check_ai_save` / `check_ai_config` / `check_ai_apply_config` / `check_ai_test` |
| `crates/carre-tauri/src/commands/checks.rs` | 改 ✅ | 类型改为从 core 引入；抽出 `save_check_file()` / `verify()`；`check_delete` 改走回收站；`file_for` 统一到 `key_of` |
| `crates/carre-tauri/src/commands/mod.rs` | 改 ✅ | 注册 5 个新命令 |
| `crates/carre-tauri/Cargo.toml` | 改 ✅ | `ureq` 3（见 §5.1） |
| `crates/carre-tauri/tests/ai_checks_round_trip.rs` | 新 ✅ | 假 `Vision` 跑通「识别 → 落盘 → 读回 → 校核 → 留历史」 |
| `crates/carre-tauri/tests/command_async_guard.rs` | 改 ✅ | `MUST_BE_ASYNC` 加两条联网命令，`HEAVY_CALLS` 加 `ai::recognize(` |
| `ui/src/api/checksAi.ts` | 新 ✅ | 五个命令的 `call<T>` 封装与 DTO（同时让 `ipc_contract` 的「登记但没人调」保持绿） |
| `ui/src/ui/checkAi.ts` | 新 ✅ | 纯函数：单元格 ↔ 文字（`{min,max}` / `{value}` / `{text}` 往返）、行摊平与空格标记、空白占比、耗时摘要、覆盖前缀判定 |
| `ui/src/ui/aiConfig.ts` | 新 ✅ | 纯函数：新供应商 id、缺项清单、供应商标签、当前供应商、删条目后的 `active` 修正 |
| `ui/src/components/checks/AiCheckDialog.vue` | 新 ✅ | 编号 / 槽位 → 识别 → 预览（双击改格子、可改 meta）→ 保存；468 行 |
| `ui/src/components/settings/AiPane.vue` | 新 ✅ | 设置第 6 页：供应商列表 + 调用参数 + 测试连接；239 行 |
| `ui/src/components/settings/AiProviderCard.vue` | 新 ✅ | 一张供应商卡（拆出来是为了绕开 vue-tsc 的 `v-for` 作用域问题，见 §8.4） |
| `ui/src/views/CoverageView.vue` | 改 ✅ | 「校核文件」抽屉每行加「AI 识别」；未配置时置灰并提示去设置 |
| `ui/src/views/SettingsView.vue` | 改 ✅ | 挂 `AiPane`（`tab === 'ai'`） |
| `ui/src/ui/settingsForm.ts` | 改 ✅ | `SettingsTab` 加 `ai`，`TABS` 插在「外部程序」之后 |
| `ui/src/api/checks.ts` | 改 ✅ | `CheckOverview` 加 `sample`（组里第一个编号，AI 识别靠它取图） |
| `crates/carre-tauri/src/commands/checks.rs` | 改 ✅ | `CheckOverview` 加 `sample` 并在 `check_overview` 里填组内首个编号 |

**为什么不塞进 `checks.rs`**：它已 680 行，压 800 的线（AGENTS §1.2），新逻辑必须新文件。

---

## 5. 模型适配层 `ai.rs`

### 5.1 依赖选择

`ureq`（**阻塞**，正好放进 `spawn_blocking`，不引 tokio/reqwest）：

```toml
ureq = { version = "3", default-features = false, features = ["json", "native-tls"] }
```

- **版本是 3 不是 2**：本机 registry 里就是 3.5，且 3.x 的 API 与 2.x 不同
  （`Agent::config_builder()` + `Agent::new_with_config()`，`response.body_mut().read_to_string()`）；
- `native-tls` 走 Windows schannel，比 rustls（要带 ring/webpki-roots）少约 1 MB；
- 关掉 `http_status_as_error`：4xx/5xx 的**正文**比状态码有用得多（`ai::status_error`
  会把服务端的原话附在提示后面）；
- JSON 复用已有的 `serde_json`。

### 5.2 配置 `carre/config/ai.json`

**供应商由用户自己加**，程序不内置任何厂商（只给几条 OpenAI 兼容的空白模板，`api_key` 留空）：

```json
{
  "active": "deepseek",
  "providers": [
    {
      "id": "deepseek",
      "name": "DeepSeek",
      "base_url": "https://api.deepseek.com/v1",
      "model": "deepseek-vl2",
      "api_key": "",
      "note": "用户自己填 key"
    }
  ],
  "max_tokens": 8000,
  "timeout_sec": 120,
  "max_px": 1600000,
  "tile_overlap": 120,
  "temperature": 0,
  "system_as_user": false,
  "use_max_completion_tokens": false
}
```

- `providers[]`：可增删改，`active` 指向当前用的那条；换模型只改 `model`，换厂商加一条。
- `id` 由用户起名或程序按 `name` 生成，**落盘时校验唯一**；不允许出现 `/`、`\`。
- 文件缺失 / `active` 指向不存在的条目 → 命令返回「还没配置 AI 识别，去 设置 → AI 加一个供应商并填 key」；前端按钮置灰。
- **key 脱敏**：日志与 `check_ai_config` 返回一律 `sk-…` + 后 3 位；不进日志正文。
- **不进备份**：`backup.rs` 的 `SKIP_FILES` 已排除 `ai.json` —— 备份目录经常被整个拷给别人，
  密钥不该跟着走；还原是合并覆盖，所以本机的 key 也不会被抹掉（见 §7.3）。
- `temperature: 0`：要的是稳定复现，不是创意。
- **字段名用 snake_case**（与文件一致）。设置页拿到的是同一份形状（`AiConfigView`，
  `api_key` 已掩码）**改完可以直接传回** `check_ai_apply_config`：后端认出 `…abc`
  这种掩码就保留盘上的真 key，所以「只改模型名」不会把 key 抹掉
  （`ai::merge_secrets`，带用例）。
- 三个兼容开关默认全关，遇到厂商差异再打开（见 §5.3）。

### 5.3 请求体（OpenAI 兼容）

```json
{
  "model": "…",
  "temperature": 0,
  "max_tokens": 8000,
  "messages": [
    { "role": "system", "content": "<CHECK_PROMPT>" },
    { "role": "user", "content": [
        { "type": "text", "text": "补充说明：<用户填的，可空>" },
        { "type": "image_url", "image_url": { "url": "data:image/jpeg;base64,…" } }
    ]}
  ]
}
```

兼容性兜底（都在 `AiConfig` 里加可选开关，默认关）：
- `system_as_user`：某些实现不认 system role，把 prompt 拼进 user 文本；
- `use_max_completion_tokens`：新版 OpenAI 用 `max_completion_tokens`。

响应取 `choices[0].message.content`；若 `content` 是数组（部分实现分段返回），拼接其中的 `text`。

### 5.4 图片预处理：按**总像素**切片，不按长边缩放

实测图源：宽度约 **1200**，高度 1300 起，长表可以更长。这个尺寸决定了策略：

- **不缩宽度**。1200 宽是认出小字（0.50、≈、公差符号）的底线，缩到 1024 只会更糊；
- **按总像素切**。目标每张 ≤ `max_px`（默认 **1 600 000**，约等于 1200×1330）：
  - `宽 × 高 ≤ max_px` → 单张直接送（**常见 1200×1300 走这条**）；
  - 否则按高度切：`每片高 = max_px / 宽`，相邻两片**重叠 `tile_overlap`（默认 120px）**，
    保证跨切口的行至少在一张里是完整的；
  - 切片数 > 6 → 整体等比缩小到能放下为止，并在 warnings 里说明「图太长，已缩小，小字可能失真」；
- **宽度 > 1600** 时先等比缩到 1600 再切（超宽图同样吃 token）；
- 统一编码 JPEG q88：扫描件 PNG 动辄 3–8 MB，JPEG 约 200–500 KB；
- 不做锐化 / 二值化 / 自动裁边：实测这类处理会让细笔画断裂，模型反而认错；
- 读盘用 `image::load_from_memory`（**按文件头**，不用 `image::open` —— 扩展名不可信，
  core 的 `imaging.rs` 已经踩过）。

切片与 prompt 是一套的：多片会一起塞进**同一次请求**，prompt 里已声明
「这些是同一条表格的连续切片，相邻有重叠，请合并成一张表」（见 §6），
所以合并逻辑靠模型，不靠 Rust 拼行 —— 只有在模型没合干净时才由 §9 的「主键去重」兜底。

### 5.4.1 TLS provider：一次真实闪退的复盘（2026-11-08）

**现象**：1.10.0 首次上机，点「AI 识别」/「测试连接」，程序**直接消失**，没有任何提示。

**证据链**：`carre/logs/crash.log` 末尾

```
panicked at ureq-3.5.1/src/unversioned/transport/mod.rs:517
uri scheme is https, provider is Rustls but feature is not enabled: rustls
  17: carre_tauri_lib::ai::impl$4::ask          ai.rs:435
  18: carre_tauri_lib::ai::recognize_with       ai.rs:536
```

**根因**是两个因素叠加：

1. `Cargo.toml` 只启用了 `native-tls` 特性（为省约 1 MB 不引 rustls），但 **ureq 3 的
   默认 provider 是 `TlsProvider::Rustls`**，且文档写明「The setting is never picked up
   automatically」—— 必须自己写 `TlsConfig::builder().provider(NativeTls)`；
2. release profile 是 **`panic = "abort"`**，任何 panic 都直接终止进程。于是
   `spawn_blocking` 里那层 `JoinError → Err` 的兜底完全没用上，界面表现为闪退。

**修法**：`ai.rs` 抽出 `fn tls_config()`，`agent()` 里显式 `.tls_config(tls_config())`；
单测 `agent_uses_native_tls` 断言 provider，删掉那行会立刻红。

**验证**：临时探针用同样的 TlsConfig 请求 `https://example.com` → `200 / 577 bytes`
（验完删除）；修复前同一路径必然 panic。

**教训**：`panic = "abort"` 下**第三方库的 panic 等于崩溃**，不是错误。凡是新引入的网络 /
解析库，都要考虑「它的正常失败路径会不会 panic」；能挡住的只有「显式配置 + 单测钉住」。

### 5.4.2 「AI 解析失败」的复盘：推理模型把预算烧在思考上（2026-11-08）

**现象**：用户反馈「AI 解析失败了，效率还不如我自己复制图片给网页端 AI」。
界面上是一句「模型返回了空内容（可能被内容过滤或 max_tokens 用尽）」，重试一次还是空。

**证据链**（拿用户的真实配置和真实规格图跑的对照实验，模型 `deepseek-flash`，
图 `Q110-规格-裁剪.png` 1277×1589）：

| 请求 | 走了多久 | completion_tokens | 其中思考 | finish_reason | 正文 |
|---|---|---|---|---|---|
| 不带 `response_format` | 49.0 s | 8000（打满） | **8000** | `length` | **空字符串** |
| 带 `response_format: json_object` | 35.4 s | 5253 | 4967 | `stop` | 670 字，JSON 合法 |

也就是说：这是个**推理模型**，`max_tokens` 是「思考 + 正文」的总额；没有 JSON 约束时它
会一直想到预算耗尽，正文一个字都没轮到写。这不是解析器的 bug —— 解析器收到的就是空串。

**修法**（四条一起做，缺一条都还会复发）：

1. `AiConfig` 新增 `json_mode`（**默认开**），`build_payload` 里加
   `response_format: {"type":"json_object"}`。带来的收益不只是「不空」：思考量从 8000
   降到 4967，整次请求快 14 秒 —— 用户抱怨的「慢」也一起解决了。
2. 服务端不认这个字段时**自动去掉重发**（`ask` 里看报错里有没有 `response_format`）。
   默认开一个兼容性存疑的字段，前提就是这条自愈。
3. `max_tokens` 默认 8000 → **16000**，并且 `extract_content` 认 `finish_reason: "length"`，
   报错带「本次输出多少 token、其中思考多少」；`ask` 收到截断错误会**把预算翻倍重发一次**
   （上限 32000）。列多的表本来就会撞上限，不能一律当成「模型不行」。
4. 真解析不了时，把两版原文写到 `logs/ai-failed-<时间>.txt` 并把路径写进错误里 ——
   只给 160 字开头，事后既没法判断是模型跑偏还是解析有 bug。

**顺带承认一件事**：网页端 AI 有时候确实比程序里快。所以弹窗加了「粘贴 JSON」：
把网页端返回的整段 JSON 贴进来，走**同一套** `parse_model_output`（剥围栏 / 尾逗号 /
前后废话）+ 同一个预览 + 同一个保存。这不是退路，是并列的正路。

**教训**：兼容协议里「模型返回空」的第一嫌疑不是模型，是**预算分配**。凡是「思考 + 正文」
共用一个上限的模型，都要么给足上限，要么用结构化输出把思考压下去；并且**必须能分辨
`finish_reason`**，否则「截断」永远被当成「模型抽风」。

### 5.5 错误映射（说人话）

| 情况 | 提示 |
|---|---|
| 连接失败 / DNS | 连不上 `<host>`，检查 base_url 与网络 |
| 401 / 403 | key 无效或没有这个模型的权限 |
| 404 | base_url 少了 `/v1` 或模型名不对 |
| 429 | 触发限流，稍后再试（带 retry-after 秒数） |
| 413 / 400 体积 | 图片太大，把「图片长边」调小 |
| 超时 | 超过 N 秒没返回，可调大「超时」或减少图片 |
| `finish_reason: length` | 输出被截断（带本次 token 数）→ 自动翻倍预算重发一次；仍失败就把原文落到 `logs/ai-failed-*.txt` |
| 200 但正文为空且思考 token > 0 | 「预算都用在思考上了」—— 检查「要求 JSON 输出」是否被关掉了 |
| 200 但解析失败 | 模型输出不是合法 JSON（原文落在 `logs/ai-failed-*.txt`，可改用「粘贴 JSON」） |

---

## 6. Prompt 管理

**问题**：`校核prompt.md` 现在混了两类内容 —— 给模型的指令（一~五节）和给程序员的建议（末尾「给 Rust 端的解析建议」、开头的"可以直接复制发给…"）。后者进 prompt 只会干扰模型。

**做法**：
1. 新文件 `crates/carre-core/src/check_prompt.md` 只保留「输出要求 / JSON 结构 / 核心转换规则 / 自检清单」，
   并把结尾改成「只输出 JSON 对象，不要 ``` 围栏、不要任何解释」；
2. `pub const CHECK_PROMPT: &str = include_str!("check_prompt.md");`
3. `pub const CHECK_PROMPT_VERSION: &str = "2026-11-08.1";` —— 每次改 prompt 必须改版本号，
   落进 `meta.识别.prompt版本`，以后能回答「这份表是哪版 prompt 出的」；
4. 仓库根的 `校核prompt.md` 保留作为人读的说明文档，两者内容一致性由**同一条单测**兜底：
   断言 `check_prompt.md` 包含「kind」「转置」「null」「columns」「rows」这几个关键约束词，
   且**不含**「给 Rust 端的解析建议」「可以直接复制」这类给程序员的文字（防止有人整份拷过去）；
5. prompt 里新增了**「多张图片（同一条表格的切片）」**一节：这是 §5.4 切片策略的另一半 ——
   重叠行要靠模型合并，Rust 端只做主键去重兜底。

---

## 7. 落盘：抽 `save_check_file` 并统一口径

### 7.1 现在有两套口径（必须修）

- `file_for()` 用 `group_of()` 拼文件名；
- `check_import()` 用 `key_of()` 拼文件名。

`find_for()` 的候选顺序是 `key_of → file_for(variety) → variety`。结果是：**导入时按 `key_of` 存，
如果 `group_of(code) ≠ key_of(code)`，`file_for` 生成的那个路径永远不存在** —— 这一处是潜在的
「明明导入了却说没有」。AI 落盘必须和 `check_import` 一致，统一到 `key_of`，顺手把 `file_for` 改掉（带用例）。

### 7.2 抽取

```rust
pub fn save_check_file(
    state: &AppState,
    code: &str,
    file: CheckFile,
    overwrite: bool,
) -> Result<CheckRow, String>   // 校验 → 补 meta → 历史 → 原子写 → CheckRow
```

`check_import`（`overwrite = true`）与 `check_ai_save` 都只做「取参 → 调它」。
校验规则保持现状：`columns` 非空、含 `kind=="key"`、`rows` 非空。

拒绝覆盖时返回的错误以 `pub const OVERWRITE_FLAG = "NEED_OVERWRITE"` 开头
（`"NEED_OVERWRITE|P243 已经有校核文件了"`），前端用前缀判断就够了，不必解析文案。

**顺带**：`check_verify` 拆出一个 `pub fn verify(state, code, params)`，命令只做一次
`State` 解包 —— 否则集成测试根本调不动它（`tauri::State` 只能由框架构造）。

### 7.3 覆盖与回滚

- 目标文件已存在且 `overwrite == false` → 返回带 `NEED_OVERWRITE` 前缀的错误让前端弹
  「这一组已有校核文件，确认覆盖？」；
- 覆盖前把旧文件复制到 `data/checks/_history/<组键>-<YYYYMMDD-HHMMSS.mmm>.json`，**只留最近 5 份**；
  超出的直接删（删的是本功能自己生成的历史副本，不是用户数据）；文件名带毫秒，
  所以「同一秒连存两次」也是两份（`_history` 用字典序即时间序，`prune_history` 靠这个）；
- 写入用 `catalog::write_atomic`（AGENTS §4.2：不许 `fs::write`）；
- `check_delete` 原来是 `std::fs::remove_file`，违反红线 3（删用户文件只能进回收站）——
  **已改成挪到 `data/checks/.trash/<组键>-<时间戳>.json`**，需要时手工挪回来。
  （没有复用 `trash::list`：那个读的是「模板/页面」的固定目录，checked 文件还没做
  回收站界面，先保证「删了还在」。）

### 7.4 备份排除 `ai.json`（已实现）

`backup.rs` 原来整棵复制 `carre/config/`，`ai.json` 里的 `api_key` 会被一起备份，
而备份目录的典型用途就是**拷给别人**。已加：

```rust
const SKIP_FILES: [&str; 1] = ["ai.json"];
```

- 只在**复制**时跳过，所以备份里没有它；
- `restore()` 是「合并覆盖」而不是清空重建，所以本机已有的 `ai.json` 不会被删；
- 用例 `backup_skips_ai_key_file` 同时钉住这两件事（备份里没有 + 还原后还在）。

---

## 8. 前端交互

### 8.1 入口

「资料进度 → 校核文件」每行右侧加「AI」按钮；缺文件的组高亮该按钮。
（v1.1 再考虑在目录详情页的「校核文件」旁也加一个，复用同一个 dialog。）

### 8.2 弹窗流程（`AiCheckDialog.vue`）

1. 顶部显示：编号 / 品种 / 组键 / 该组是否已有文件；
2. 槽位单选：`标准件 / 技术条件 / 规格`（默认「规格」，没有图的槽位置灰并标「未挂图」）；
3. 可选「补充说明」输入框（例：「表格在图片下半部分，上方是示意图」）—— 实测对准确率有帮助；
4. 「识别」→ 进度（不确定时长，用 indeterminate）+「取消」（取消只丢弃结果，请求仍会跑完，界面上说明）；
5. 结果区：`meta` 摘要 + 表格预览（列 = `label`，行 = 规格）+ warnings 列表（标黄，可点定位到行）；
6. 底部：「保存到 <组键>.json」/「重新识别」/「关闭」。表格允许直接改数值与 `null` 格子
   （改动只在内存，保存时才落盘）。

### 8.3 状态与拆分（遵守 AGENTS §1.2）

- `AiCheckDialog.vue` 只持 UI 状态与草稿 `CheckFile`，**不写业务判断**；
- `ui/checkAi.ts` 放纯函数：`warningText(w)`、`draftTable(file)`（列/行/问题格）、`overwriteHint(row)`；
- 保存走 `useCheckAiSave`？**不需要** —— 只有一次 `await`，放视图里即可（AGENTS §1.5：能不提就不提）。

### 8.4 一处绕不开的写法

`v-for` 的循环变量在「组件 + 具名插槽子节点」下会让 `vue-tsc` 丢掉作用域
（`TS2304: Cannot find name 'item'`，同一段代码放进独立组件立刻正常）。
供应商卡因此拆成 `AiProviderCard.vue`：父级只做 `v-for` + 传 `provider`，
卡片内部改成「`emit('patch')` 交回父级改」，顺带避免了「两条卡片抢同一个字段」。

`AiPane` 的配置用「空配置 + `loaded` 标志」而不是 `ref<T | null>`：模板里的 `v-if`
不参与 TS 收窄，否则每个 `config.max_px` 都得写 `!`。

---

## 9. 测试矩阵

| 层 | 文件 | 用例 |
|---|---|---|
| core 纯函数 | `check.rs` 内 `#[cfg(test)]` ✅ | 剥围栏 / 前后废话 / BOM / 尾逗号 / 缺 key 列 / key 重复 / rows 空 / `min > max` / 字符串数字转数值 / 全 null 行丢弃 / 已转置的表不动（19 条） |
| core | 同上 ✅ | `CHECK_PROMPT` 含关键约束词（防两版 prompt 漂移） |
| 适配层纯函数 | `ai.rs` 内 ✅ | `mask_key` / `merge_secrets` / `active_provider` 缺项提示 / `payload` 用哪个 token 键 / `messages` 带图与回灌 / `extract_content` 两种形状 / 状态码提示 / `tile_plan` / 切片与旋转 / 极端长图缩小 |
| 适配层重试 | `ai.rs` 内 ✅ | 假 `Vision`：脏输出 → 自动回灌一次成功；两次都脏 → 报错并附原文 |
| 命令层 | `checks.rs` 内 ✅ | `file_for == key_of` 口径 / `save_check_file` 覆盖留历史且只留 5 份 / 拒绝覆盖时不留历史 / 缺主键列被拦 |
| 命令层 | `checks_ai.rs` 内 ✅ | 配置视图掩码 + `ready`；槽位名在联网前就校验 |
| 端到端 | `tests/ai_checks_round_trip.rs` ✅ | 假 `Vision` → `recognize_with` → 补留痕 → `save_check_file` → `find_for` 读回 → `verify` 判出 `ok`/`bad` → 覆盖留历史；临时 `CARRE_HOME` |
| 护栏 | `command_async_guard.rs` ✅ | 两条联网命令必须 `async`；`ai::recognize(` 出现在同步命令里 → 红 |
| IPC 契约 | `ipc_contract.rs` ✅ | 新命令必须在前端 `api/*.ts` 里有 `call<T>`（`checksAi.ts` 就是为此先落的） |
| 前端 | `ui/tests/checkAi.test.ts` ✅ | 单元格往返（含全角 `～`、`≥`/`≤`、单值范围）、空串回 `null`、空格统计与 30% 阈值、摘要文案、槽位默认值与置灰、覆盖前缀、保存文案（20 条） |
| 前端 | `ui/tests/aiConfig.test.ts` ✅ | id 不复用、缺项顺序、掩码识别、`active` 悬空、删光后清空（11 条） |
| 前端 | `ui/tests/aiCheckDialog.test.ts` ✅ | 打开即读槽位并默认「规格」/ 未配置时按钮灰并说明 / 识别后出预览 / 覆盖先问再重发 / 不确认就不重发（5 条） |

`ai.rs` 不联网测试：请求体构造抽成纯函数 `build_payload(cfg, images, prompt, note)`，直接断言 JSON 结构。

---

## 10. 里程碑与验收

| 阶段 | 内容 | 验收命令 |
|---|---|---|
| **M1** ✅ | core `check.rs` 下沉 + `parse_model_output` + prompt 裁剪 + 单测 | `cargo test -p carre-core`（189 通过） |
| **M2** ✅ | `ai.rs` + `checks_ai.rs` + `save_check_file` / `verify` 抽取 + 口径统一 + 回收站修复 + 端到端 | `cargo test -p carre-tauri`（lib 131 + 集成全绿） |
| **M3** ✅ | 前端 dialog + 设置页 + 纯函数单测 | `cd ui; node ./node_modules/vitest/vitest.mjs run`（47 文件 / 542 条）+ `vue-tsc --noEmit` + `vite build` |
| 收尾 ⬜ | `./scripts/check.ps1` 全绿；README 补一节；双仓库 build | 同左 |

每阶段独立可交付，M1 不动任何现有行为（纯搬迁 + 新函数）。

### M2 实施记录（2026-11-08）

- **ureq 用 3.x**：与 §5.1 初稿写的 2.x 不同（本机 registry 只有 3.5），API 已按 3.x 写；
- **`ai.rs` 781 行 / `ai/tiles.rs` 247 行**：图片预处理按 §1.2 拆成子模块
  （`ai.rs` 里 `mod tiles;` + `pub use`），否则一个 1000 行的 `ai.rs` 就是新债务；
- **`check_ai_save` 的 `overwrite` 是命令参数**，不由后端推断：前端弹过确认框再传 `true`；
- **`file_for` 已统一到 `key_of`**，并加了 `file_for_matches_the_key_used_by_save` 用例钉住
  （这条以前会让「导入了却查不到」）；
- **`_history` 与 `.trash` 都在 `data/checks/` 下**，`check_list` 只读顶层 `.json`，两个目录天然被跳过；
- **`check_ai_test` 带图参数为空**：`Vision::ask` 允许零张图，正好用来验「key 和模型名通不通」；
- 未做：M3 的前端（`ui/node_modules` 没装，写完了也验不了 `vue-tsc` / `vite build`）。

### M3 实施记录（2026-11-08）

- **入口取的是 `sample` 而不是品种**：`check_overview` 按组聚合，本身不带编号，
  于是加了 `sample`（组里第一条目录编号）。弹窗里编号仍可改 —— 那个编号没挂图时
  用户可以换成同组另一个有图的，不用退出去。
- **表格能改但只改「值」**：双击进单格编辑，回车 / 失焦提交，`cellFromText` 负责把
  `5.3~5.6` / `≥5` / `69` 还原成 `{min,max}` / `{min}` / `{value}`；认不出的文字留成
  `{text}` 而不是丢掉（§8.2 的「改动只在内存，保存时才落盘」）。
- **`AiProviderCard.vue` 是 vue-tsc 逼出来的**：`v-for` 里的循环变量在「组件 + 具名插槽」
  这种子节点下会丢作用域（`TS2304: Cannot find name 'item'`），同一段代码放进独立组件
  就没事。拆完 `AiPane` 也从 300 行降到 239 行，顺手更好读。
- **`AiPane` 用「空配置 + loaded 标志」而不是 `ref<AiConfigView | null>`**：
  模板里的 `v-if` 不给 TS 收窄，否则每个 `config.max_px` 都要写成 `!`。
- **AI 按钮的可用性来自后端 `ready` / `message`**：前端不自己拼「配没配齐」的规则，
  设置页和抽屉用的是同一个判断。

---

## 11. 风险与对策

| 风险 | 影响 | 对策 |
|---|---|---|
| 表格转置识别错 | 行列反了，校核全错 | prompt 强制 `kind:"key"` + 预览里主键列加粗置顶；用户肉眼一瞥就能发现 |
| **切片切口断行** | 长图被切开，某行只出现在两片里 | 重叠 120px + prompt 声明「相邻有重叠，请合并」；行主键重复由 §9 去重兜底并给 warning |
| **长图行多、输出被截断** | `max_tokens` 用尽，JSON 半截 | 解析失败即触发回灌重试；warnings 里提示「图太长，建议拆成两张挂图」 |
| `null` 太多 | 校核大面积 `unknown` | warnings 里给出「N 格无法识别」，超过 30% 时弹二次确认 |
| 成本 | 1200×1300 单图约 4–6k token；长图切片后翻倍 | 不做自动批量；界面显示本次图片数与耗时；`max_px` 调大可减少切片 |
| 数据外发 | 规格图属内部资料 | 设置里明确写「图片会发往 `<base_url 的 host>`」；默认空配置即禁用；可指向内网兼容网关 |
| 覆盖掉手工校核的文件 | 数据丢失 | 覆盖确认 + `_history` 留 5 份 |
| key 泄漏 | 安全事故 | 只存 `config/ai.json`、不进备份、日志脱敏、设置里只显示后 3 位 |
| 换厂商后输出格式漂移 | 解析全挂 | `parse_model_output` 与 prompt 版本绑定；换供应商先跑一遍 §9 的解析用例 |

---

## 12. 已确认 / 待确认

**已确认（2026-11-08）**

1. 供应商与模型名**由用户自己添加**（`providers[]` + `active`，程序不内置厂商）；
2. `ai.json` **排除在整库备份之外**（已实现，含用例）；
3. 图源尺寸：宽约 1200、高 1300 起、部分更长 → 采用**按总像素切片**（§5.4），不再按长边缩放。

**待确认**

1. `max_px` 默认 1 600 000 是否保守（能让常见 1200×1300 单张通过；若目标模型报「图太大」，
   调到 1 200 000 即可，代价是常见图要切两片）；
2. 切片上限 6 片是否够（超过就整体缩小，会牺牲小字）；
3. 是否需要在 v1 就做「同一组批量识别」（现有规划放在 v1.1）。
