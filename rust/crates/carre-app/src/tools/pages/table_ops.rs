//! `CarreApp` 里「table_ops」这一块（从 pages.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl CarreApp {
    /// 点中表里的一行：高亮它（再点一次取消）。
    pub fn page_table_pick_row(&mut self, row: usize, cx: &mut Context<Self>) {
        if self.page_tool.table_row == Some(row) && self.page_tool.table_col.is_none() {
            self.page_tool.table_row = None;
        } else {
            self.page_tool.table_row = Some(row);
            // 点「行」是只看这一行，纵向高亮收掉
            self.page_tool.table_col = None;
            self.set_status(format!("第 {} 行", row + 1));
        }
        cx.notify();
    }

    /// 点中一个格子：整行 + 整列一起高亮（十字），再点同一格取消。
    pub fn page_table_pick_cell(&mut self, row: usize, col: usize, cx: &mut Context<Self>) {
        if self.page_tool.table_row == Some(row) && self.page_tool.table_col == Some(col) {
            self.page_tool.table_row = None;
            self.page_tool.table_col = None;
            self.set_status("取消高亮");
        } else {
            self.page_tool.table_row = Some(row);
            self.page_tool.table_col = Some(col);
            self.set_status(format!("第 {} 行 · 第 {} 列", row + 1, col + 1));
        }
        cx.notify();
    }

    /// 这一条的表列宽是否「自适应」（每列按内容算宽，忽略列宽设置）。
    pub fn page_table_set_auto_width(&mut self, on: bool, cx: &mut Context<Self>) {
        let Some(draft) = self.page_tool.draft.as_mut() else {
            return;
        };
        draft.table_auto_width = on;
        self.set_status(if on {
            "这一条：列宽自适应（按内容）· 保存后生效"
        } else {
            "这一条：列宽跟随设置 · 保存后生效"
        });
        cx.notify();
    }

    /// 这条表按哪一列对行 —— 模板里没定死行键时，新建条目就在这里挑。
    ///
    /// 只影响「怎么看这条数据」（对行、找重复、看哪一列是键），不改列定义。
    pub fn page_table_set_key(&mut self, key: &str, cx: &mut Context<Self>) {
        let Some(def) = self
            .page_tool
            .template
            .as_ref()
            .and_then(|template| template.table.as_ref())
        else {
            return;
        };
        if def.key_fixed() {
            self.set_status("模板把行键定死了，这一条改不了（要换就换模板）");
            cx.notify();
            return;
        }
        let Some(draft) = self.page_tool.draft.as_mut() else {
            return;
        };
        // 空 = 回到「按第一列」，点了别的列就是这一条的键。
        // 判断用的是**这一条自己的列**（列不固定时可能一列都不来自模板）。
        let wanted = key.trim();
        let key = if !wanted.is_empty()
            && draft
                .table_cols
                .iter()
                .any(|editor| editor.text.trim() == wanted)
        {
            wanted.to_string()
        } else {
            String::new()
        };
        draft.key_column = key.clone();
        self.set_status(if key.is_empty() {
            "行键清空了：先按第一列对行".to_string()
        } else {
            format!("这一条按「{key}」对行（保存后记进条目）")
        });
        cx.notify();
    }

    /// 这一条的表是否整栏（覆盖模板默认）。只在编辑态改草稿，保存后才落盘。
    pub fn page_table_set_full_width(&mut self, on: bool, cx: &mut Context<Self>) {
        let Some(draft) = self.page_tool.draft.as_mut() else {
            return;
        };
        draft.table_full_width = Some(on);
        self.set_status(if on {
            "这一条的表：整栏（独占一行）· 保存后生效"
        } else {
            "这一条的表：非整栏（和别的块并排）· 保存后生效"
        });
        cx.notify();
    }

    /// 这一条的表列宽（像素）。0 = 回到模板默认。
    pub fn page_table_set_col_width(&mut self, value: &str, cx: &mut Context<Self>) {
        let value = value.trim();
        let parsed = if value.is_empty() {
            0.0
        } else {
            value.parse::<f32>().unwrap_or(-1.0)
        };
        if parsed < 0.0 {
            self.set_status("列宽得是一个数字（像素），留空或 0 = 用模板默认");
            cx.notify();
            return;
        }
        let Some(draft) = self.page_tool.draft.as_mut() else {
            return;
        };
        draft.table_col_width = parsed;
        self.set_status(if parsed <= 0.0 {
            "这一条的列宽回到模板默认 · 保存后生效".to_string()
        } else {
            format!("这一条的列宽设为 {parsed} px · 保存后生效")
        });
        cx.notify();
    }

    /// 这一条的表行高（像素）。0 = 回到模板默认。
    pub fn page_table_set_row_height(&mut self, value: &str, cx: &mut Context<Self>) {
        let value = value.trim();
        let parsed = if value.is_empty() {
            0.0
        } else {
            value.parse::<f32>().unwrap_or(-1.0)
        };
        if parsed < 0.0 {
            self.set_status("行高得是一个数字（像素），留空或 0 = 用模板默认");
            cx.notify();
            return;
        }
        let Some(draft) = self.page_tool.draft.as_mut() else {
            return;
        };
        draft.table_row_height = parsed;
        self.set_status(if parsed <= 0.0 {
            "这一条的行高回到模板默认 · 保存后生效".to_string()
        } else {
            format!("这一条的行高设为 {parsed} px · 保存后生效")
        });
        cx.notify();
    }

    /// 这一条的表内容对齐（覆盖模板默认）。只改草稿，保存后才落盘。
    pub fn page_table_set_align(
        &mut self,
        align: carre_core::template::TableAlign,
        cx: &mut Context<Self>,
    ) {
        let Some(draft) = self.page_tool.draft.as_mut() else {
            return;
        };
        draft.table_align = Some(align);
        self.set_status(format!(
            "这一条的表内容对齐：{} · 保存后生效",
            align.as_str()
        ));
        cx.notify();
    }

    pub fn page_table_add_row(&mut self, cx: &mut Context<Self>) {
        let Some(draft) = self.page_tool.draft.as_mut() else {
            return;
        };
        let width = draft.table_cols.len();
        if width == 0 {
            self.set_status("还没有列：先点表头那行的「＋ 列」定一列");
            cx.notify();
            return;
        }
        draft
            .table
            .push((0..width).map(|_| table_cell_editor("")).collect());
        self.set_status("加了一行");
        cx.notify();
    }

    /// 加一列：列在「列不固定」的表里是这一条自己的，只影响这一条。
    pub fn page_table_add_column(&mut self, cx: &mut Context<Self>) {
        if !self.table_columns_editable() {
            self.set_status("这一页的列是模板定好的（模板里改成「列不固定」才能每条自己加）");
            cx.notify();
            return;
        }
        let Some(draft) = self.page_tool.draft.as_mut() else {
            return;
        };
        let index = draft.table_cols.len();
        draft.table_cols.push(table_col_editor(""));
        for row in draft.table.iter_mut() {
            row.push(table_cell_editor(""));
        }
        self.focus = FocusTarget::TableColName(index);
        self.set_status("加了一列：给这一列起个名（表头就是列名），保存后生效");
        cx.notify();
    }

    /// 删一列：连这一列的数据一起删（其他列的值原样留着）。
    pub fn page_table_remove_column(&mut self, index: usize, cx: &mut Context<Self>) {
        if !self.table_columns_editable() {
            self.set_status("这一页的列是模板定好的（要减列去模板里改）");
            cx.notify();
            return;
        }
        let Some(draft) = self.page_tool.draft.as_mut() else {
            return;
        };
        if index >= draft.table_cols.len() {
            return;
        }
        let name = draft.table_cols[index].text.trim().to_string();
        draft.table_cols.remove(index);
        for row in draft.table.iter_mut() {
            if index < row.len() {
                row.remove(index);
            }
        }
        // 行键正好是这列时清掉，不然会指着一个不存在的列
        if draft.key_column.trim() == name {
            draft.key_column.clear();
        }
        // 焦点可能正停在被删的那一格上
        self.focus = FocusTarget::None;
        self.set_status(format!("删了「{name}」这一列（保存后才写进文件）"));
        cx.notify();
    }

    /// 这一条能不能改列：模板存在、有表、而且开了「列不固定」。
    pub(crate) fn table_columns_editable(&self) -> bool {
        self.page_tool
            .template
            .as_ref()
            .and_then(|template| template.table.as_ref())
            .map(|def| def.columns_open())
            .unwrap_or(false)
    }

    pub fn page_table_remove_row(&mut self, row: usize, cx: &mut Context<Self>) {
        if let Some(draft) = self.page_tool.draft.as_mut() {
            if row < draft.table.len() {
                draft.table.remove(row);
            }
        }
        self.set_status("删了一行（保存后才写进文件）");
        cx.notify();
    }
}
