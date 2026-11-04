下面是一份**可以直接复制发给多模态 AI（如 GPT-4V、Claude 3.5 Sonnet 等）的完整 Prompt**。

这份 Prompt 已经吸收了上一张图的“横向排版转置”、“多级表头合并”、“字符串主键”等复杂场景的经验，能够最大程度保证输出的 JSON 可以直接被你的 Rust 程序用 `serde` 解析，并用于渲染和校核。

---

**Prompt：**

你是一个专业的工程标准件表格识别专家。请识别我提供的标准件尺寸表图片，并输出一份严格的 JSON。该 JSON 将供 Rust 程序读取，用于生成 UI 表格并进行参数校核。

**一、 输出要求**
1. 只输出 JSON，不要任何解释文字。使用 ` ```json ` 代码块包裹。
2. JSON 必须合法可解析，所有字符串使用双引号，不要包含尾随逗号。
3. 不要编造数据。看不清、空单元格、或无法识别的符号（如横线 `—`、`/`），一律写 `null`，并在 `meta.notes` 中注明。
4. 数值不带单位。保留图片中的原始小数精度，不要四舍五入。

**二、 JSON 结构标准**
必须严格遵循以下结构：
```json
{
  "meta": {
    "standard": "标准号（如 GB/T 5782-2016），没有则留空字符串",
    "part_name": "零件名称",
    "table_title": "表名，没有则留空",
    "default_unit": "mm",
    "notes": "存疑说明、脚注等，没有则留空字符串"
  },
  "columns": [
    { "key": "d",  "label": "螺纹规格 d", "kind": "key",   "unit": "mm" },
    { "key": "da", "label": "da",         "kind": "range", "unit": "mm" }
  ],
  "rows": [
    { "d": "6", "da": { "max": 10.0 } },
    { "d": "8", "da": { "min": 8.0, "max": 12.0 } }
  ]
}
```

**三、 核心转换规则（非常重要）**

1. **表格方向强制统一（转置规则）**：
   - **如果图片是横向表格**（表头是螺纹规格，如 ST2.9, ST3.5，向下行是参数），**必须转置**。
   - 转置后：每一行代表一个规格，列代表不同的参数（如 `d`, `a`, `da` 等）。Rust 端始终按“行=规格”来处理。
2. **主键处理（`kind: "key"`）**：
   - 通常是第一列或转置后的第一列，代表公称直径或螺纹规格。
   - 主键的值可能是纯数字 `6`，也可能是带字母的字符串 `ST2.9`，请直接以**字符串**的形式赋值（如 `"d": "ST2.9"`），方便 Rust 端统一解析。
   - 主键在 `rows` 中直接写值，**不要**包裹成 `{ "value": ... }`。
3. **多级表头合并**：
   - 如果表头有上下两级（例如 `dk` 下面分 `公称=max` 和 `min`），请合并为同一个列 `dk`（`kind: "range"`）。
   - 如果多级表头中包含“参考”、“≈”等字样，忽略该字样，只提取参数名（如 `参考 A` 提取为 `A`，`rf ≈` 提取为 `rf`）。
4. **范围值处理（`kind: "range"`）**：
   - 只有上限：`{ "max": 10.0 }`
   - 只有下限：`{ "min": 8.0 }`
   - 上下限都有：`{ "min": 8.0, "max": 10.0 }`
   - 如果表格写的是 `8~10` 或 `8-10`，拆分为 `{ "min": 8.0, "max": 10.0 }`。
5. **单值处理（`kind: "value"`）**：
   - 表格中确定唯一的数值（即使数字旁边有 `≈` 符号），使用 `{ "value": 5.0 }`。
6. **文本或非数值列（`kind: "text"`）**：
   - 如果不是数值（如材质、槽号 No. 等），使用 `{ "text": "10" }`。
7. **列的定义（`columns`）**：
   - `key`：参数名的小写英文（如 `d`, `dk`, `slot_no`）。只能用字母和下划线。
   - `label`：表头的原始文字（如 `内六角花形 A`），用于 Rust 渲染表头。
   - `kind`：只能是 `"key"`, `"value"`, `"range"`, `"text"` 之一。

**四、 示例（参考上一张“内六角花形自攻螺钉”的转换）**
```json
{
  "meta": {
    "standard": "",
    "part_name": "内六角花形自攻螺钉",
    "table_title": "尺寸表",
    "default_unit": "mm",
    "notes": "原表为横向排列，已转置。'参考'及'≈'已作为普通数值处理。"
  },
  "columns": [
    { "key": "d", "label": "螺纹规格", "kind": "key", "unit": "" },
    { "key": "a", "label": "a", "kind": "value", "unit": "mm" },
    { "key": "da", "label": "da", "kind": "range", "unit": "mm" },
    { "key": "dk", "label": "dk", "kind": "range", "unit": "mm" },
    { "key": "r", "label": "r", "kind": "range", "unit": "mm" },
    { "key": "rf", "label": "rf", "kind": "value", "unit": "mm" },
    { "key": "slot_no", "label": "槽号 No.", "kind": "text", "unit": "" },
    { "key": "slot_A", "label": "内六角花形 A (参考)", "kind": "value", "unit": "mm" },
    { "key": "slot_t", "label": "内六角花形 t", "kind": "range", "unit": "mm" }
  ],
  "rows": [
    {
      "d": "ST2.9",
      "a": { "value": 1.1 },
      "da": { "max": 3.5 },
      "dk": { "min": 5.30, "max": 5.60 },
      "r": { "min": 0.1 },
      "rf": { "value": 5.0 },
      "slot_no": { "text": "10" },
      "slot_A": { "value": 2.80 },
      "slot_t": { "min": 1.01, "max": 1.27 }
    },
    {
      "d": "ST3.5",
      "a": { "value": 1.3 },
      "da": { "max": 4.1 },
      "dk": { "min": 6.64, "max": 7.00 },
      "r": { "min": 0.1 },
      "rf": { "value": 6.0 },
      "slot_no": { "text": "15" },
      "slot_A": { "value": 3.35 },
      "slot_t": { "min": 1.14, "max": 1.40 }
    }
  ]
}
```

**五、 输出前自检清单（请在内心确认，不要输出）**
1. 是否已经将横向表头转置为纵向的行数据？
2. 所有的 `key` 是否唯一且是下划线英文（不能有中文或空格）？
3. 每行是否都有 `kind: "key"` 的字符串值，且没有嵌套在对象里？
4. 空格或横线 `—` 是否都转换成了 `null`？
5. 输出的 JSON 格式是否能被标准解析器完美解析？

现在，请开始识别我上传的图片，直接输出最终的 JSON。

---

### 💡 附加：给 Rust 端的解析建议
针对上面这种结构，你的 Rust 数据模型建议这样设计：

```rust
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Debug, Deserialize)]
pub struct Cell {
    pub value: Option<f64>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub text: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct Column {
    pub key: String,
    pub label: String,
    pub kind: String, // "key", "value", "range", "text"
    pub unit: String,
}

#[derive(Debug, Deserialize)]
pub struct Row {
    // 用 HashMap 存放动态的列数据。
    // 为了兼容主键是数字或字符串（如 "6" 或 "ST2.9"），这里直接用 Value 接收。
    #[serde(flatten)]
    pub cells: HashMap<String, serde_json::Value>, 
}

#[derive(Debug, Deserialize)]
pub struct Table {
    pub meta: HashMap<String, String>,
    pub columns: Vec<Column>,
    pub rows: Vec<Row>,
}
```
这样，Rust 拿到 `Row` 的 `cells` 后，通过遍历 `columns` 里的 `key` 去匹配获取值。遇到主键（`kind == "key"`），直接转成 `String` 作为唯一 ID；遇到其他列，尝试反序列化为 `Cell`，判断其是范围还是单值，完美支撑后续的渲染和 CATIA 自动校核。