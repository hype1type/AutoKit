//! 图纸属性与修订记录（1.1 / 1.2）。
//!
//! 图纸是线束的**属性**，不是容器（`docs/harness-model.md` §1）。属性跟着线束落
//! `meta.json`，老数据没有这两个字段时按空值读，保存后补齐，不升格式版本。
//!
//! 持久化用中文字段，命令层用 camelCase：前者和 `meta.json` 其它字段一致，后者
//! 和前端 `HarnessDoc` 一致。

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// 图纸标题栏 / 图框上的属性。
///
/// 全部是**展示属性**，不参与电气校核；空串表示「没填」，渲染时回退到默认值
/// （图号取线束 `图号` 第一条，比例默认「不按比例」，单位默认 mm）。
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DrawingProps {
    /// 图号：空 = 取线束图号列表第一条。
    pub number: String,
    /// 图名：空 = 线束名称 / 线束号。
    pub title: String,
    /// 图幅：A4 / A3 / A2 / A1 等。
    pub sheet_size: String,
    /// 比例：如 `1:10`；拓扑图为 `不按比例`。
    pub scale: String,
    /// 长度单位：默认 `mm`。
    pub unit: String,
    /// 图纸版本：如 `A` / `B`。
    pub version: String,
    /// 出图日期：`YYYY-MM-DD`；空 = 生成当天。
    pub date: String,
    pub designer: String,
    pub checker: String,
    pub approver: String,
    /// 图纸状态 / 用途声明：如「设计校核图（非生产）」。
    pub status: String,
}

impl DrawingProps {
    pub(super) fn to_json(&self) -> Value {
        serde_json::json!({
            "图号": self.number,
            "图名": self.title,
            "图幅": self.sheet_size,
            "比例": self.scale,
            "单位": self.unit,
            "版本": self.version,
            "日期": self.date,
            "设计": self.designer,
            "审核": self.checker,
            "批准": self.approver,
            "状态": self.status,
        })
    }

    pub(super) fn from_json(value: Option<&Value>) -> Self {
        let Some(value) = value else {
            return Self::default();
        };
        if !value.is_object() {
            return Self::default();
        }
        Self {
            number: text(value, "图号"),
            title: text(value, "图名"),
            sheet_size: text(value, "图幅"),
            scale: text(value, "比例"),
            unit: text(value, "单位"),
            version: text(value, "版本"),
            date: text(value, "日期"),
            designer: text(value, "设计"),
            checker: text(value, "审核"),
            approver: text(value, "批准"),
            status: text(value, "状态"),
        }
    }

    /// 编辑前的清洗：去掉首尾空白，版本空着就给 `A`，图幅/单位空着给默认值。
    pub fn normalized(mut self) -> Self {
        let trim = |value: String| value.trim().to_string();
        self.number = trim(self.number);
        self.title = trim(self.title);
        self.sheet_size = trim(self.sheet_size);
        if self.sheet_size.is_empty() {
            self.sheet_size = "A3".to_string();
        }
        self.scale = trim(self.scale);
        if self.scale.is_empty() {
            self.scale = "不按比例".to_string();
        }
        self.unit = trim(self.unit);
        if self.unit.is_empty() {
            self.unit = "mm".to_string();
        }
        self.version = trim(self.version);
        if self.version.is_empty() {
            self.version = "A".to_string();
        }
        self.date = trim(self.date);
        self.designer = trim(self.designer);
        self.checker = trim(self.checker);
        self.approver = trim(self.approver);
        self.status = trim(self.status);
        self
    }
}

/// 一条修订记录：版本 + 日期 + 说明 + 编制人。
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RevisionEntry {
    pub version: String,
    pub date: String,
    pub description: String,
    pub by: String,
}

impl RevisionEntry {
    pub(super) fn to_json(&self) -> Value {
        serde_json::json!({
            "版本": self.version,
            "日期": self.date,
            "说明": self.description,
            "编制": self.by,
        })
    }

    pub(super) fn from_json(value: &Value) -> Self {
        Self {
            version: text(value, "版本"),
            date: text(value, "日期"),
            description: text(value, "说明"),
            by: text(value, "编制"),
        }
    }

    pub fn normalized(mut self) -> Self {
        self.version = self.version.trim().to_string();
        self.date = self.date.trim().to_string();
        self.description = self.description.trim().to_string();
        self.by = self.by.trim().to_string();
        self
    }

    /// 整条都空的行没有保存价值，直接丢掉（编辑框里空行经常被顺手留下来）。
    pub fn is_blank(&self) -> bool {
        self.version.is_empty()
            && self.date.is_empty()
            && self.description.is_empty()
            && self.by.is_empty()
    }
}

fn text(doc: &Value, key: &str) -> String {
    doc.get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string()
}
