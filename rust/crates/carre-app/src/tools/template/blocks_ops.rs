//! `CarreApp` 里「blocks_ops」这一块（从 template.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl CarreApp {
    pub fn template_add_block(&mut self, kind: BlockKind, cx: &mut Context<Self>) {
        if self.template_tool.locked() {
            self.set_status(template::LOCKED_MESSAGE);
            cx.notify();
            return;
        }

        self.template_sync();
        let key = {
            let Some(template) = self.template_tool.current.as_mut() else {
                return;
            };
            let index = template.add_block(kind);
            template.blocks[index].key.clone()
        };
        if let Some(template) = self.template_tool.current.as_ref() {
            self.template_tool.problems = template.validate();
        }
        self.set_status(format!("加了「{key}」 · 点这一行改显示名"));
        cx.notify();
    }

    pub fn template_move_block(&mut self, index: usize, delta: isize, cx: &mut Context<Self>) {
        if self.template_tool.locked() {
            return;
        }

        self.template_sync();
        let Some(template) = self.template_tool.current.as_mut() else {
            return;
        };
        let len = template.blocks.len();
        if len == 0 {
            return;
        }
        let target = (index as isize + delta).clamp(0, (len - 1) as isize) as usize;
        template.move_block(index, target);
        cx.notify();
    }

    pub fn template_remove_block(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.template_tool.locked() {
            self.set_status(template::LOCKED_MESSAGE);
            cx.notify();
            return;
        }

        self.template_sync();
        let Some(template) = self.template_tool.current.as_mut() else {
            return;
        };
        let removed = template.remove_block(index);
        let problems = template.validate();
        self.template_tool.problems = problems;
        if let Some(block) = removed {
            self.set_status(format!(
                "删掉了「{}」 · 已经录进条目的数据没删，体检里能查到",
                block.title()
            ));
        }
        cx.notify();
    }

    pub fn template_open_block(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.template_tool.locked() {
            self.set_status("这个模板随工具页锁定：字段只能看，要改就另存为副本再改");
            cx.notify();
            return;
        }

        let Some(block) = self
            .template_tool
            .current
            .as_ref()
            .and_then(|t| t.blocks.get(index))
        else {
            return;
        };
        self.template_tool.block = Some(BlockDialog {
            index,
            label: Editor::new(false, &block.label),
            key: Editor::new(false, &block.key),
            unit: Editor::new(false, &block.unit),
            hint: Editor::new(false, &block.hint),
            kind: block.kind.clone(),
            required: block.required,
            width: block.width,
            align: block.align,
            size: block.size,
            bold: block.bold,
        });
        self.focus = FocusTarget::BlockLabel;
        self.set_status("改块：键定下就别改（旧键的数据会变成孤儿）");
        cx.notify();
    }

    pub fn template_cancel_block(&mut self, cx: &mut Context<Self>) {
        self.template_tool.block = None;
        self.focus = FocusTarget::None;
        cx.notify();
    }

    /// 弹窗里点类型：只在弹窗状态上改，点「确定」才落到模板。
    pub fn template_block_kind(&mut self, kind: BlockKind, cx: &mut Context<Self>) {
        if let Some(dialog) = self.template_tool.block.as_mut() {
            dialog.kind = kind;
        }
        cx.notify();
    }

    pub fn template_block_flags(&mut self, required: bool, full: bool, cx: &mut Context<Self>) {
        if let Some(dialog) = self.template_tool.block.as_mut() {
            dialog.required = required;
            dialog.width = if full {
                BlockWidth::Full
            } else {
                BlockWidth::Half
            };
        }
        cx.notify();
    }

    /// 弹窗里改排版三项（对齐 / 字号 / 加粗）。只改弹窗状态，点「确定」才落到模板。
    pub fn template_block_layout(
        &mut self,
        align: Option<Align>,
        size: Option<FontScale>,
        bold: Option<bool>,
        cx: &mut Context<Self>,
    ) {
        if let Some(dialog) = self.template_tool.block.as_mut() {
            if let Some(align) = align {
                dialog.align = align;
            }
            if let Some(size) = size {
                dialog.size = size;
            }
            if let Some(bold) = bold {
                dialog.bold = bold;
            }
        }
        cx.notify();
    }

    pub fn template_confirm_block(&mut self, cx: &mut Context<Self>) {
        if self.template_tool.locked() {
            self.set_status(template::LOCKED_MESSAGE);
            cx.notify();
            return;
        }

        let Some(dialog) = self.template_tool.block.take() else {
            return;
        };
        let label = dialog.label.text.trim().to_string();
        let key = dialog.key.text.trim().to_string();
        let unit = dialog.unit.text.trim().to_string();
        let hint = dialog.hint.text.trim().to_string();

        if let Err(err) = BlockDef::check_key(&key) {
            self.set_status(format!("键「{key}」不行：{err}"));
            self.template_tool.block = Some(dialog);
            cx.notify();
            return;
        }
        let duplicate = self
            .template_tool
            .current
            .as_ref()
            .map(|t| {
                t.blocks
                    .iter()
                    .enumerate()
                    .any(|(i, b)| i != dialog.index && b.key == key)
            })
            .unwrap_or(false);
        if duplicate {
            self.set_status(format!("已经有块叫「{key}」了，换个键"));
            self.template_tool.block = Some(dialog);
            cx.notify();
            return;
        }

        let old_key = self
            .template_tool
            .current
            .as_ref()
            .and_then(|t| t.blocks.get(dialog.index))
            .map(|b| b.key.clone())
            .unwrap_or_default();

        let problems = {
            let Some(template) = self.template_tool.current.as_mut() else {
                return;
            };
            if let Some(block) = template.blocks.get_mut(dialog.index) {
                block.label = label.clone();
                block.key = key.clone();
                block.unit = unit;
                block.hint = hint;
                block.kind = dialog.kind.clone();
                block.required = dialog.required;
                block.width = dialog.width;
                block.align = dialog.align;
                block.size = dialog.size;
                block.bold = dialog.bold;
            }
            template.validate()
        };
        self.template_tool.problems = problems;
        self.focus = FocusTarget::None;

        if !old_key.is_empty() && old_key != key {
            self.set_status(format!(
                "键从「{old_key}」改成「{key}」：旧键的值还在条目里，想找回就改回旧键"
            ));
        } else {
            self.set_status(format!(
                "「{}」改好了（记得保存）",
                if label.is_empty() { &key } else { &label }
            ));
        }
        cx.notify();
    }
}
