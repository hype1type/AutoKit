# AutoCAD 接插件孔位定义表：模板与数据填充方案（待执行）

> 状态：方案讨论结论，暂不实施；后续按本文分阶段落地。
> 适用范围：CarRe 接插件孔位定义表 → AutoCAD 出图。
> 核心思路：**模板留在 CAD，数据归 CarRe；CarRe 生成 AutoLISP 数据文件，CAD 侧选中模板块后填充属性。**

---

## 0. 结论摘要

- Rust 可以作为 AutoCAD 孔位表的“计算与生成引擎”，但第一版不做 AutoCAD 原生插件，也不直接解析剪贴板里的 DWG/DXF 二进制。
- **推荐主路径**：CarRe 生成纯 ASCII 的 AutoLISP 数据文件（数据直接是 AutoLISP List），AutoCAD 通过固定命令加载后读取，不需要在 CAD 里解析 JSON。
- **模板归属**：用户在 CAD 里维护模板图形、字体、线宽、图层；CarRe 只保存“数据字段 → 块属性标签”的模板配置，不需要保存或读取 DWG 图形。
- **模板形态**：推荐“表头块 + 数据行块（+ 可选表尾块）”的块组合，属性挂在顶层块上；不要用外层块嵌套带属性的行块。
- **复制方式**：用户在 CAD 里复制模板组合并摆放，执行 `CARREFILL` 后选中刚复制的模板，LISP 写入数据。
- **后续增强**：`CARREEXPORT` 回读块属性、DXF 导入解析模板、AutoCAD COM 直连，均放到后续阶段。

---

## 1. 目标与边界

### 1.1 第一版目标

1. 用户在 AutoCAD 中制作并保存孔位表模板（表头、行、列、字体、线宽、图层）。
2. 用户在图纸中复制一份模板。
3. CarRe 选择接插件后生成对应数据。
4. AutoCAD 执行填充命令，选中复制的模板，自动填表头、生成/填充数据行。
5. 孔位超过单页容量时自动分页。
6. 模板里的空孔、预留孔、已用孔按约定显示。

### 1.2 暂不做

- 不直接解析 DWG 私有格式，不依赖剪贴板里的 CAD 图形二进制。
- 不把 JSON 解析器塞进 AutoLISP；CAD 侧只消费 AutoLISP 原生 List。
- 不在第一版用 AutoLISP 读写 AutoCAD 原生 `TABLE` 实体（单元格读写主要依赖 ActiveX/COM）。
- 不做 CAD ↔ CarRe 双向实时同步；第一版以 CarRe 数据为权威，CAD 只负责呈现和打印。
- 不做动态块参数驱动；需要时再评估。

---

## 2. 角色分工

| 角色 | 负责 | 不负责 |
|---|---|---|
| AutoCAD 模板 | 表格外观、图层、文字样式、线宽、行列块结构、属性标签 | 业务数据计算、分页策略 |
| CarRe core | 模板配置 schema、字段映射、分页、LISP 数据生成、数据校验 | 窗口、剪贴板、文件对话框等 IO 控制流 |
| CarRe command 层 | 写数据文件、读写模板配置、后续 COM 调用 | 长业务规则 |
| CarRe 前端 | 选择接插件、字段映射、预览、触发导出 | 在 `.vue` 里直接拼 LISP 或 `invoke` |
| AutoCAD LISP | 加载数据、选中模板、填属性、复制行块、分页插入 | 解析 JSON、理解 CarRe 业务规则 |

> 后续如果接 AutoCAD COM：按项目红线，碰 COM 的 Tauri command 必须是 `async`，且把 COM 调用放到 `spawn_blocking` 或等价后台线程中。

---

## 3. CAD 模板设计

### 3.1 推荐结构：表头块 + 数据行块

推荐把一张孔位表拆成三个顶层块（表尾可选）：

| 块 | 作用 | 属性 |
|---|---|---|
| `CARRE_TABLE_HEAD` | 表头、标题、列标题、上边框与左右边框起始段 | `CONN_MODEL`、`GENDER`、`HARNESS_CODE`、`TITLE` 等 |
| `CARRE_TABLE_ROW` | 一行数据及该行的左右边框 / 下边框 | `PIN_NO`、`TERMINAL`、`WIRE_NO`、`SIGNAL`、`WIRE_COLOR`、`SECTION`、`STATE` |
| `CARRE_TABLE_END`（可选） | 表尾说明、页脚、最终下边框 | `NOTE`、`PAGE_NO` 等 |

用户把这三个块做成一个 AutoCAD 组（`GROUP`）或固定相对位置摆放，复制时整组复制。LISP 填充时：

- 表头块只改属性，不动几何；
- 行块以原型为模板向下复制，改每一行的属性；
- 表尾块跟随最后一个行块下移（如果存在）；
- 每行块自带左右边框和底边，因此行数变化时外框不会断裂。

### 3.2 为什么不用“单个大块 + 嵌套行块属性”

AutoCAD 块定义里嵌套另一个带属性的块时，嵌套块的属性属于**外层块定义**，复制多个外层块会共享同一份属性值。把数据写进嵌套属性会出现：

- 改了第 1 张表，第 2 张表跟着变；
- 复制出来的多个模板块无法独立填不同接插件的数据。

如果确实要用单个块，只能把表头和所有行的属性都做成**顶层块自己的扁平属性**，代价是行数固定、空行会留在图上。因此第一版用“表头块 + 行块”更稳。

### 3.3 属性标签约定

第一版固定标签名，CarRe 模板配置可以只做标签映射：

| 数据字段 | 属性标签 | 说明 |
|---|---|---|
| 接插件型号 | `CONN_MODEL` | 表头 |
| 公母 | `GENDER` | 表头 |
| 线束代号 | `HARNESS_CODE` | 表头 |
| 孔号 | `PIN_NO` | 行，如 `1`、`A1` |
| 端子代号 | `TERMINAL` | 行，如 `31`、`15` |
| 线号 | `WIRE_NO` | 行 |
| 信号名 | `SIGNAL` | 行 |
| 线色 | `WIRE_COLOR` | 行 |
| 线径 / 截面 | `SECTION` | 行 |
| 孔位状态 | `STATE` | 行，`已用` / `预留` / `空` |

> 属性标签即协议的一部分，标签改名等于模板协议变更，需要同步更新 CarRe 里的模板配置。

### 3.4 几何约定

- 模板插入基点建议放在**表头左上角**；
- 数据行统一**向下**排；
- 行距由行块自身高度决定，不单独写死间距，改模板行高即可跟着变；
- 左右边框做在表头块和行块的边缘，不要依赖 LISP 另外画外框；
- 文字样式、字高、对齐方式、图层全部在 CAD 块里定义，CarRe 不覆盖这些样式；
- 如果模板放在布局（图纸空间），要注意注释比例和块比例；第一版可先限定模型空间、比例 1:1。

### 3.5 CarRe 侧模板配置

CarRe 不存模板图形，只存配置，例如：

```json
{
  "version": 1,
  "name": "接插件孔位表-完整版",
  "headBlock": "CARRE_TABLE_HEAD",
  "rowBlock": "CARRE_TABLE_ROW",
  "endBlock": "CARRE_TABLE_END",
  "maxRowsPerPage": 20,
  "rowDirection": "down",
  "fields": {
    "connModel": "CONN_MODEL",
    "gender": "GENDER",
    "harnessCode": "HARNESS_CODE",
    "pin": "PIN_NO",
    "terminal": "TERMINAL",
    "wire": "WIRE_NO",
    "signal": "SIGNAL",
    "color": "WIRE_COLOR",
    "section": "SECTION",
    "state": "STATE"
  }
}
```

如果模板只改外观、不改块名和属性标签，CarRe 不需要更新配置。

---

## 4. 数据传递与 AutoCAD 侧解析

### 4.1 推荐：CarRe 生成 AutoLISP 数据文件

CarRe 生成 `carre_data.lsp`，本质是一个 `setq` 加带引号的关联列表：

```lisp
(setq *CARRE-DATA*
  '((version . 1)
    (template . "接插件孔位表-完整版")
    (pages .
      (((title .
          (("CONN_MODEL" . "XXXX-16P")
           ("GENDER" . "母")
           ("HARNESS_CODE" . "CA")))
        (rows .
          ((("PIN_NO" . "1")
            ("TERMINAL" . "31")
            ("WIRE_NO" . "W01")
            ("SIGNAL" . "IGN+")
            ("WIRE_COLOR" . "红")
            ("SECTION" . "0.5")
            ("STATE" . "已用"))
           (("PIN_NO" . "2")
            ("TERMINAL" . "15")
            ("WIRE_NO" . "W02")
            ("SIGNAL" . "KL15")
            ("WIRE_COLOR" . "白")
            ("SECTION" . "0.5")
            ("STATE" . "已用")))))))))
```

约定：

- 外层键用符号：`version`、`template`、`pages`、`title`、`rows`；
- 行内键直接使用 CAD 属性标签字符串；
- 一页对应一个 `pages` 元素，行数由 `rows` 长度决定；
- 空孔也保留一条行记录，`STATE` 写 `空` 或 `预留`，由模板决定显示文本；
- 文件保持纯 ASCII，中文用 `\U+4E2D` 这类 AutoLISP Unicode 转义，避免 `LISPSYS` / 代码页差异导致乱码。

### 4.2 AutoCAD 侧读取方式

LISP 不需要解析文本，直接取 List：

```lisp
(setq data (cdr (assoc 'pages *CARRE-DATA*)))
(foreach page data
  (setq rows (cdr (assoc 'rows page)))
  (foreach row rows
    (setq pin    (cdr (assoc "PIN_NO" row))
          term   (cdr (assoc "TERMINAL" row))
          signal (cdr (assoc "SIGNAL" row)))
    ;; 写到对应属性 / 生成行块
  )
)
```

写属性时遍历选中块的 `ATTRIB` 子实体：

```lisp
(setq e (entnext ent))
(while (and e (/= (cdr (assoc 0 (entget e))) "SEQEND"))
  (if (= "ATTRIB" (cdr (assoc 0 (entget e))))
    (progn
      (setq d   (entget e)
            tag (cdr (assoc 2 d))
            val (cdr (assoc tag row)))
      (if val
        (entmod (subst (cons 1 val) (assoc 1 d) d)))))
  (setq e (entnext e)))
(entupd ent)
```

> 如果行块是独立插入的顶层块，对每个行块引用分别执行上面的属性遍历即可。

### 4.3 文件怎么加载

推荐两种方式，按阶段选择：

1. **数据与命令合一**：CarRe 生成完整的 `carre_fill.lsp`（包含 `*CARRE-DATA*` 和 `CARREFILL`）。用户在 CAD 里 `APPLOAD` 或拖入文件，执行 `CARREFILL`。实现最简单。
2. **固定命令 + 独立数据文件**：CAD 里长期保留一个 `carre_fill.lsp` 并已加载；CarRe 每次写固定路径的 `carre_data.lsp`；`CARREFILL` 内部先 `(load "D:/CarRe/cad/carre_data.lsp")` 再填充。用户不用反复加载命令。

注意事项：

- 路径用正斜杠：`D:/CarRe/cad/carre_data.lsp`；
- 如果 `load` 被 `SECURELOAD` 拦截，需要把数据目录加入 AutoCAD 受信任路径，或让用户每次确认；
- 文件不要带 UTF-8 BOM；中文用 Unicode 转义最稳；
- 数据量大时按 `pages` 分页，不要生成一个几万行的单文件。

### 4.4 不推荐的传递方式

- **粘贴多行 LISP 到命令行**：适合 Demo，不适合正式使用；受捕捉、命令状态、空行、编码、执行速度影响。
- **剪贴板读取 CAD 图形**：剪贴板里是 DWG/DXF 二进制、位图等多种格式，格式不稳定，不应作为正式解析入口。
- **让 AutoLISP 解析 JSON**：需要额外写解析器，收益为零；AutoLISP List 本身就是最自然的数据结构。
- **CSV / TSV**：只有需要人工在 Excel 检查数据时才额外导出；CAD 主链路不走 CSV。

---

## 5. 正向填充流程

1. 用户在 AutoCAD 中加载 `carre_fill.lsp`（只需一次）。
2. 用户复制模板组（表头块 + 行块 + 可选表尾块）到目标位置。
3. CarRe 中选择接插件，确认数据列和模板配置，点击“生成 CAD 数据”。
4. CarRe 做校验：孔号重复、空孔状态、列宽字数、每页行数、分页。
5. CarRe 写出 `carre_data.lsp`（或完整脚本）。
6. 用户在 CAD 执行 `CARREFILL`，提示选择一个表头块或模板组。
7. LISP：
   - 读取表头块属性，填入 `title`；
   - 找到原型行块，按 `rows` 数量复制；第一行可使用原型本身；
   - 多出的原型行 / 旧行删除或清空；
   - 每页复制一套表头 + 行块，按约定偏移放到右侧或下方；
   - 填完提示“已生成 N 页”。
8. 生成结果是普通 CAD 实体，用户仍可移动、炸开、打印。

### 5.1 行数变化处理

- 少于模板预留：只使用 `rows` 数量的行块，其余不生成；
- 多于单页容量：按 `maxRowsPerPage` 拆页，`CARREFILL` 自动复制表头块并继续生成；
- 原型行块被删除时给出明确错误，不静默生成空表。

---

## 6. 反向读取与模板采集（后续阶段）

### 6.1 从已填模板回读

给固定 LISP 增加 `CARREEXPORT`：

- 用户选择一个模板组 / 表头块；
- LISP 遍历表头块与附近行块的属性，导出 `carre_export.lsp` 或 CSV；
- CarRe 解析后回显到界面，用户确认后写回接插件孔位数据。

第一版不做自动双向同步；回读只作为“把 CAD 里手改的数据带回 CarRe”的辅助入口，需要明确哪边为准。

### 6.2 从样例图采集模板

用户希望“在 CAD 里画一张样例，自动变成参数化模板”时，推荐：

1. 样例保存为 DXF（或由 LISP 导出实体 JSON）；
2. Rust 用 DXF 解析库读取线、文字、图层、块；
3. 按坐标聚类横线 / 竖线，推断行高列宽；
4. UI 让用户确认表头、列含义、行块范围；
5. 保存为模板配置 + 生成模板块。

不建议第一版直接解析 DWG 私有格式，也不建议从剪贴板猜实体。原生 `TABLE` 实体的解析更复杂，第一版模板统一用普通线 + 文字 + 块。

---

## 7. Rust 侧建议落点

后续实现时建议遵守当前分层：

| 位置 | 内容 |
|---|---|
| `crates/carre-core/src/autocad/`（建议目录） | 模板配置结构、字段映射、分页、AutoLISP 数据生成、Unicode 转义、校验（纯逻辑，不 `use tauri`） |
| `crates/carre-tauri/src/commands/` | 读写模板配置、写出 `.lsp` 文件、后续 COM 命令 |
| `ui/src/api/` | 对应 command 的封装函数 |
| `ui/src/ui/` | 数据整理、预览、字段映射纯函数 |
| `ui/src/views` 或器件页签 | 接插件孔位表导出入口、模板选择、预览 |

要求：

- LISP 转义、分页、空孔处理、模板校验必须能在 core 里单测，不依赖 AutoCAD 和环境；
- `.vue` 不直接拼 LISP，也不直接 `invoke`；
- 写文件走既有存储/导出约定，不把路径硬编码进 core；
- 后续 COM 方案必须按项目规则使用 `async` 命令，且不阻塞主线程。

---

## 8. 关键坑位清单

1. **嵌套块属性共享**：外层块内嵌套行块属性会变成块定义的属性，多个模板块实例互相串值；行块必须独立插入或属性挂在顶层块。
2. **原生 TABLE 不适合纯 LISP**：单元格读写主要依赖 ActiveX/COM；第一版不要承诺“复制原生表就能填”。
3. **命令状态 / 对象捕捉**：生成几何不要依赖 `command` 和当前捕捉设置；优先 `entmake`，必要时 `_non`。
4. **中文编码**：`LISPSYS`、代码页、字体都会影响；CarRe 生成纯 ASCII + `\U+XXXX`，模板里指定中文字体文字样式。
5. **SECURELOAD / 受信任路径**：`load` 固定数据文件可能被拦，文档里要给出设置方法或让用户选择文件。
6. **模型空间 / 布局比例**：注释比例、块缩放会让插入点与字高错位；第一版限定模型空间或固定比例。
7. **文字溢出**：属性文字不会自动换行或缩字；CarRe 需要按模板列宽做长度校验或提前换行。
8. **模板改名**：用户重命名块或属性标签后，CarRe 的模板配置要同步；`CARREFILL` 应明确提示缺少块 / 缺少属性，不要静默跳过。
9. **旧行清理**：重复填充时，必须清理或复用旧行块，避免越填越长。
10. **分页位置**：多页自动复制模板时要约定偏移方向和边距，避免叠在一起。

---

## 9. 执行阶段建议

### 阶段 1：core 数据与生成器

- 定义模板配置与孔位数据 schema；
- 实现字段映射、分页、LISP 数据生成、Unicode 转义；
- 单测覆盖：中文转义、空孔、超页、属性缺失、重复孔号。

### 阶段 2：CAD 侧最小闭环

- 做一套示例模板块（表头 + 行块）；
- 实现固定 `CARREFILL`（只加载数据 + 填属性 + 复制行）；
- CarRe 输出 `carre_data.lsp`；
- 实机验证：6 孔 / 32 孔 / 超出单页 / 空孔 / 中文。

### 阶段 3：模板配置与回读

- CarRe 模板配置界面与模板列表；
- `CARREEXPORT` 回读块属性；
- 需要时再做 DXF 模板采集。

### 阶段 4：可选 COM 直连

- `AutoCAD.Application` COM 获取当前文档；
- 选中块 / 直接插入块 / 填属性 / 处理原生 TABLE；
- 遵守 async COM 红线，处理 AutoCAD 未启动、版本 ProgID、STA 线程等问题。

---

## 10. 开工前需要确认的问题

1. 目标 AutoCAD 版本和语言（中文版 / 英文版 / 是否多个版本）。
2. 模板主要放在模型空间还是布局空间，比例是否固定 1:1。
3. 单页最多多少行、列固定还是需要多套模板。
4. 是否必须支持 AutoCAD 原生 `TABLE`；如果不必须，第一版统一用块。
5. 模板配置是全局共享还是跟项目走。
6. 多页时自动向右还是向下排版，偏移量多少。
7. 回读 CAD 修改是否属于第一版需求，还是先只做 CarRe → CAD 单向。

---

## 11. 一句话路线

> **CAD 里做表头块 + 行块模板并复制；CarRe 生成 AutoLISP 数据文件；`CARREFILL` 选中模板后按属性标签填表头、复制行块、自动分页；需要回读时再用 `CARREEXPORT` / DXF，不解析剪贴板二进制，不在 CAD 里解析 JSON。**