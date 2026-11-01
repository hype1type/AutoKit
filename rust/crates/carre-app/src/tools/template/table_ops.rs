//! `CarreApp` 里「table_ops」这一块（从 template.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl CarreApp {
    pub fn template_toggle_table(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.template_tool.locked() {
            self.set_status(template::LOCKED_MESSAGE);
            cx.notify();
            return;
        }

        self.template_sync();
        let mut message = String::new();
        let mut new_key_column: Option<String> = None;
        {
            let Some(template) = self.template_tool.current.as_mut() else {
                return;
            };
            if on && template.table.is_none() {
                template.table = Some(TableDef {
                    key: "尺寸".to_string(),
                    key_column: "规格代号".to_string(),
                    open_columns: false,
                    columns: vec![ColumnDef::new("规格代号")],
                    default_col_width: 0.0,
                    row_height: 0.0,
                    ..TableDef::default()
                });
                new_key_column = Some("规格代号".to_string());
                message = "加了表：列定义在这里定一次，所有条目共用".to_string();
            } else if !on && template.table.is_some() {
                template.table = None;
                new_key_column = Some(String::new());
                message = "去掉了表 · 条目里已经录的行数据没删，重新勾上还在".to_string();
            }
        }
        if let Some(key) = new_key_column {
            self.template_tool.key_column = Editor::new(false, &key);
        }
        if !message.is_empty() {
            self.set_status(message);
        }
        let problems = self
            .template_tool
            .current
            .as_ref()
            .map(|t| t.validate())
            .unwrap_or_default();
        self.template_tool.problems = problems;
        cx.notify();
    }

    /// 切「列由条目自定」。
    ///
    /// 打开后模板只声明「这一页要一张表」：列多少、列叫什么由每条数据自己定，
    /// 这里留着的列退化成「新建条目时先预填这几列」。行键一并放开到条目里挑 ——
    /// 各条的列都可能不同，模板定死一个列名只会对不上。
    pub fn template_toggle_open_columns(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.template_tool.locked() {
            self.set_status(template::LOCKED_MESSAGE);
            cx.notify();
            return;
        }

        self.template_sync();
        {
            let Some(template) = self.template_tool.current.as_mut() else {
                return;
            };
            let Some(table) = template.table.as_mut() else {
                return;
            };
            table.open_columns = on;
            if on {
                table.key_column.clear();
            }
        }
        if on {
            // 输入框里那行字也得清：不然下一次 sync 又把它写回去
            self.template_tool.key_column = Editor::new(false, "");
        }
        self.set_status(if on {
            "列不固定：每条数据自己定列，上面留着的列只是新建条目时的初始列"
        } else {
            "列固定：改这里的列会改到这一页所有条目"
        });
        let problems = self
            .template_tool
            .current
            .as_ref()
            .map(|t| t.validate())
            .unwrap_or_default();
        self.template_tool.problems = problems;
        cx.notify();
    }

    /// 显示表格线开关：关掉就是「无线表格」，格子之间不分隔。
    pub fn template_toggle_grid(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.template_tool.locked() {
            self.set_status(template::LOCKED_MESSAGE);
            cx.notify();
            return;
        }
        self.template_sync();
        if let Some(template) = self.template_tool.current.as_mut() {
            if let Some(table) = template.table.as_mut() {
                table.show_grid = on;
            }
        }
        self.set_status(if on {
            "显示表格线：格子之间画分隔线"
        } else {
            "不显示表格线：只有内容，没有格子边框"
        });
        cx.notify();
    }

    /// 表格内容对齐：左 / 中 / 右。
    pub fn template_set_align(
        &mut self,
        align: carre_core::template::TableAlign,
        cx: &mut Context<Self>,
    ) {
        if self.template_tool.locked() {
            self.set_status(template::LOCKED_MESSAGE);
            cx.notify();
            return;
        }
        self.template_sync();
        if let Some(template) = self.template_tool.current.as_mut() {
            if let Some(table) = template.table.as_mut() {
                table.align = align;
            }
        }
        self.set_status(format!("表格内容对齐：{}", align.as_str()));
        cx.notify();
    }

    /// 整栏开关：整栏 = 表格独占一行；非整栏（默认）= 和别的半栏块并排。
    pub fn template_toggle_full_width(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.template_tool.locked() {
            self.set_status(template::LOCKED_MESSAGE);
            cx.notify();
            return;
        }
        self.template_sync();
        if let Some(template) = self.template_tool.current.as_mut() {
            if let Some(table) = template.table.as_mut() {
                table.full_width = on;
            }
        }
        self.set_status(if on {
            "整栏：表格独占一行"
        } else {
            "非整栏：表格和别的半栏块并排"
        });
        cx.notify();
    }

    pub fn template_add_column(&mut self, cx: &mut Context<Self>) {
        if self.template_tool.locked() {
            self.set_status(template::LOCKED_MESSAGE);
            cx.notify();
            return;
        }

        self.template_sync();
        let Some(template) = self.template_tool.current.as_mut() else {
            return;
        };
        let Some(table) = template.table.as_mut() else {
            return;
        };
        let mut n = table.columns.len() + 1;
        let key = loop {
            let candidate = format!("列{n}");
            if !table.columns.iter().any(|c| c.key == candidate) {
                break candidate;
            }
            n += 1;
        };
        table.columns.push(ColumnDef::new(&key));
        let problems = template.validate();
        self.template_tool.problems = problems;
        self.set_status(format!("加了列「{key}」 · 点这一行改键与表头"));
        cx.notify();
    }

    pub fn template_move_column(&mut self, index: usize, delta: isize, cx: &mut Context<Self>) {
        self.template_sync();
        let Some(table) = self
            .template_tool
            .current
            .as_mut()
            .and_then(|t| t.table.as_mut())
        else {
            return;
        };
        let len = table.columns.len();
        if len == 0 {
            return;
        }
        let target = (index as isize + delta).clamp(0, (len - 1) as isize) as usize;
        if index != target {
            let column = table.columns.remove(index);
            table.columns.insert(target, column);
        }
        cx.notify();
    }

    pub fn template_remove_column(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.template_tool.locked() {
            self.set_status(template::LOCKED_MESSAGE);
            cx.notify();
            return;
        }

        self.template_sync();
        let removed = {
            let Some(table) = self
                .template_tool
                .current
                .as_mut()
                .and_then(|t| t.table.as_mut())
            else {
                return;
            };
            if index < table.columns.len() {
                Some(table.columns.remove(index).key)
            } else {
                None
            }
        };
        if let Some(key) = removed {
            self.set_status(format!("删掉了列「{key}」 · 条目里这一列的值还在文件里"));
        }
        let problems = self
            .template_tool
            .current
            .as_ref()
            .map(|t| t.validate())
            .unwrap_or_default();
        self.template_tool.problems = problems;
        cx.notify();
    }

    pub fn template_open_column(&mut self, index: usize, cx: &mut Context<Self>) {
        self.template_tool.col_pick = Some(index);
        let Some(column) = self
            .template_tool
            .current
            .as_ref()
            .and_then(|t| t.table.as_ref())
            .and_then(|t| t.columns.get(index))
        else {
            return;
        };
        let width_text = if column.width > 0.0 {
            column.width.to_string()
        } else {
            String::new()
        };
        self.template_tool.column = Some(ColumnDialog {
            index,
            key: Editor::new(false, &column.key),
            header: Editor::new(false, &column.header.join(" ")),
            unit: Editor::new(false, &column.unit),
            width: Editor::new(false, &width_text),
        });
        self.focus = FocusTarget::ColumnKey;
        cx.notify();
    }

    pub fn template_cancel_column(&mut self, cx: &mut Context<Self>) {
        self.template_tool.column = None;
        self.focus = FocusTarget::None;
        cx.notify();
    }

    pub fn template_confirm_column(&mut self, cx: &mut Context<Self>) {
        let Some(dialog) = self.template_tool.column.take() else {
            return;
        };
        let key = dialog.key.text.trim().to_string();
        if let Err(err) = BlockDef::check_key(&key) {
            self.set_status(format!("列键「{key}」不行：{err}"));
            self.template_tool.column = Some(dialog);
            cx.notify();
            return;
        }
        let header: Vec<String> = dialog
            .header
            .text
            .split_whitespace()
            .map(str::to_string)
            .collect();
        let width = dialog.width.text.trim().parse::<f32>().unwrap_or(0.0);

        let problems = {
            let Some(table) = self
                .template_tool
                .current
                .as_mut()
                .and_then(|t| t.table.as_mut())
            else {
                return;
            };
            let duplicated = table
                .columns
                .iter()
                .enumerate()
                .any(|(i, c)| i != dialog.index && c.key == key);
            if duplicated {
                self.set_status(format!("已经有列叫「{key}」了"));
                self.template_tool.column = Some(dialog);
                return;
            }
            if let Some(column) = table.columns.get_mut(dialog.index) {
                column.key = key.clone();
                column.header = header;
                column.unit = dialog.unit.text.trim().to_string();
                column.width = width;
            }
            self.template_tool
                .current
                .as_ref()
                .map(|t| t.validate())
                .unwrap_or_default()
        };
        self.template_tool.problems = problems;
        self.focus = FocusTarget::None;
        self.set_status(format!("列「{key}」改好了（记得保存）"));
        cx.notify();
    }
}
