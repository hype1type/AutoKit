//! `CarreApp` 里「templates_ops」这一块（从 template.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl CarreApp {
    pub(crate) fn template_reload_list(&mut self) {
        self.template_tool.list = template::list_templates();
        self.template_tool.loaded = true;
    }

    /// 首次进模板页：扫目录，顺手打开第一个能读的模板。
    pub fn template_ensure_loaded(&mut self) {
        if self.template_tool.loaded {
            return;
        }
        self.template_reload_list();
        if self.template_tool.current.is_none() {
            if let Some(first) = self
                .template_tool
                .list
                .iter()
                .find(|m| m.error.is_none())
                .map(|m| m.name.clone())
            {
                self.template_open_quiet(&first);
            }
        }
    }

    /// 每次从侧栏点进「数据模板」都重读一遍磁盘。
    ///
    /// 以前只在第一次进来时读一次，之后再进来看到的还是内存里的旧内容 ——
    /// 工具页新建 / 删页都会动模板文件（锁定、加块、挪进回收），得手动点「重读」。
    ///
    /// 两条规矩：
    /// 1. 列表永远重扫（文件增减要立刻反映出来）；
    /// 2. 当前模板**有未保存改动就不覆盖**（不能把人正在改的东西冲掉），
    ///    否则从盘上重读一次，顺便把 `saved` 快照刷新成磁盘版本。
    pub fn template_reenter(&mut self, cx: &mut Context<Self>) {
        self.template_reload_list();
        let dirty = self.template_tool.is_dirty();
        let current = {
            let origin = self.template_tool.origin.trim().to_string();
            if origin.is_empty() {
                self.template_tool
                    .current
                    .as_ref()
                    .map(|template| template.name.trim().to_string())
                    .filter(|name| !name.is_empty())
            } else {
                Some(origin)
            }
        };
        let exists = |name: &str, list: &[TemplateMeta]| list.iter().any(|meta| meta.name == name);

        if dirty {
            self.set_status("模板列表已重扫（当前模板有未保存的改动，没覆盖）");
        } else if let Some(name) = current.filter(|name| exists(name, &self.template_tool.list)) {
            self.template_open_quiet(&name);
            self.set_status(format!("已从磁盘重读「{name}」"));
        } else if let Some(first) = self
            .template_tool
            .list
            .iter()
            .find(|meta| meta.error.is_none())
            .map(|meta| meta.name.clone())
        {
            self.template_open_quiet(&first);
            self.set_status(format!("已打开「{first}」（从磁盘重读）"));
        } else {
            self.template_tool.current = None;
            self.template_tool.saved = None;
            self.set_status("还没有模板");
        }
        cx.notify();
    }

    /// 手动刷新（外面用别的工具改了文件、或者想重读一遍）。
    pub fn template_refresh(&mut self, cx: &mut Context<Self>) {
        self.template_reload_list();
        let count = self.template_tool.list.len();
        self.set_status(format!("重扫了一遍：{count} 个模板"));
        cx.notify();
    }

    /// 打开模板。报错就只更新状态栏，不动当前编辑内容（避免越点越空）。
    pub fn template_open(&mut self, name: &str, cx: &mut Context<Self>) {
        self.template_open_quiet(name);
        cx.notify();
    }

    pub(crate) fn template_open_quiet(&mut self, name: &str) {
        match template::load_template(name) {
            Ok(t) => {
                self.template_tool.origin = name.to_string();
                self.template_tool.problems = t.validate();
                self.template_tool.block = None;
                self.template_tool.column = None;
                self.template_tool.confirm_delete = false;
                self.template_tool.name = Editor::new(false, &t.name);
                self.template_tool.note = Editor::new(false, &t.note);
                let key_column = t
                    .table
                    .as_ref()
                    .map(|table| table.key_column.as_str())
                    .unwrap_or("");
                self.template_tool.key_column = Editor::new(false, key_column);
                let (def_width, row_h) = t
                    .table
                    .as_ref()
                    .map(|table| (table.default_col_width, table.row_height))
                    .unwrap_or((0.0, 0.0));
                self.template_tool.default_col_width = Editor::new(
                    false,
                    &if def_width > 0.0 {
                        format!("{:.0}", def_width)
                    } else {
                        String::new()
                    },
                );
                self.template_tool.row_height = Editor::new(
                    false,
                    &if row_h > 0.0 {
                        format!("{:.0}", row_h)
                    } else {
                        String::new()
                    },
                );
                // 锁定的模板连名字和说明都不该让人改 —— 存不下去的输入框
                // 只会让人以为「改了」，出门一看还是原样。
                if t.locked {
                    self.template_tool.name.readonly = true;
                    self.template_tool.note.readonly = true;
                    self.template_tool.key_column.readonly = true;
                    self.template_tool.default_col_width.readonly = true;
                    self.template_tool.row_height.readonly = true;
                }
                self.template_tool.saved = Some(t.clone());
                self.template_tool.current = Some(t);
                self.focus = FocusTarget::None;
                if self.template_tool.locked() {
                    self.set_status(format!(
                        "打开「{name}」 · 随工具页锁定，只能看；要改就「另存为副本」"
                    ));
                } else {
                    self.set_status(format!("打开「{name}」 · 改完点「保存」才写文件"));
                }
            }
            Err(err) => self.set_status(format!("打不开模板「{name}」：{err}")),
        }
    }

    /// 把常驻输入框写回内存里的模板。
    pub(crate) fn template_sync(&mut self) {
        let name = self.template_tool.name.text.trim().to_string();
        let note = self.template_tool.note.text.trim().to_string();
        let key_column = self.template_tool.key_column.text.trim().to_string();
        let default_col_width = self
            .template_tool
            .default_col_width
            .text
            .trim()
            .parse::<f32>()
            .unwrap_or(0.0)
            .max(0.0);
        let row_height = self
            .template_tool
            .row_height
            .text
            .trim()
            .parse::<f32>()
            .unwrap_or(0.0)
            .max(0.0);
        let Some(template) = self.template_tool.current.as_mut() else {
            return;
        };
        template.name = name;
        template.note = note;
        if let Some(table) = template.table.as_mut() {
            if !table.open_columns {
                table.key_column = key_column;
            }
            table.default_col_width = default_col_width;
            table.row_height = row_height;
        }
    }

    /// 表按哪一列对行：点 chip 直接定，空串 = 不固定（建条目时再选）。
    ///
    /// 手打输入框还在（键名长、列多时打字更快），两条路写的是同一个字段，
    /// 所以点完 chip 要把输入框也同步过去，不然下一次 sync 又会被旧文字盖掉。
    pub fn template_set_key_column(&mut self, key: &str, cx: &mut Context<Self>) {
        if self.template_tool.locked() {
            self.set_status(template::LOCKED_MESSAGE);
            cx.notify();
            return;
        }
        let key = key.trim().to_string();
        self.template_tool.key_column = Editor::new(false, &key);
        if let Some(template) = self.template_tool.current.as_mut() {
            if let Some(table) = template.table.as_mut() {
                // 只认真在这张表里的列，别把点错的键写进去
                table.key_column = if key.is_empty() || table.has_column(&key) {
                    key.clone()
                } else {
                    table.key_column.clone()
                };
            }
        }
        self.set_status(if key.is_empty() {
            "行键不固定：新建条目时再挑一列（不挑就按第一列）".to_string()
        } else {
            format!("这张表的行键是「{key}」")
        });
        cx.notify();
    }

    /// 新建：名字自动起（重名会互相覆盖文件），起点决定骨架。
    pub fn template_new(&mut self, starter: Starter, cx: &mut Context<Self>) {
        let base = match starter {
            Starter::Blank => "新模板",
            Starter::Clause => "标准条文",
            Starter::Part => "零件数据",
        };
        let mut n = 1;
        let name = loop {
            let candidate = if n == 1 {
                base.to_string()
            } else {
                format!("{base}{n}")
            };
            if !self.template_tool.list.iter().any(|m| m.name == candidate) {
                break candidate;
            }
            n += 1;
        };
        let template = Template::from_starter(&name, starter);
        match template::save_template(&template) {
            Ok(_) => {
                self.template_reload_list();
                self.template_open_quiet(&name);
                self.template_tool.starter_open = false;
                self.set_status(format!(
                    "建好「{name}」：右边加块定字段，录数据的页面再选它"
                ));
            }
            Err(err) => self.set_status(format!("新建失败：{err}")),
        }
        cx.notify();
    }

    pub fn template_save(&mut self, cx: &mut Context<Self>) {
        if self.template_tool.locked() {
            self.set_status(template::LOCKED_MESSAGE);
            cx.notify();
            return;
        }

        self.template_sync();
        let Some(template) = self.template_tool.current.clone() else {
            self.set_status("没有打开的模板");
            cx.notify();
            return;
        };
        self.template_tool.problems = template.validate();
        if let Some(err) = template.first_error() {
            self.set_status(format!("没存：{err}"));
            cx.notify();
            return;
        }
        let origin = self.template_tool.origin.clone();
        let result = if origin.is_empty() || origin == template.name {
            template::save_template(&template)
        } else {
            // 名字变了就是改名：连着文件一起改，页面里的引用才不会指向空
            template::rename_template(&origin, &template.name)
        };
        match result {
            Ok(path) => {
                let stem = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or_default()
                    .to_string();
                let moved = !origin.is_empty() && origin != stem;
                self.template_tool.origin = stem.clone();
                self.template_tool.saved = self.template_tool.current.clone();
                self.template_reload_list();
                if moved {
                    let used = carre_core::page::pages_using_template(&origin);
                    if used.is_empty() {
                        self.set_status(format!("已改名并保存：{origin} → {stem}"));
                    } else {
                        self.set_status(format!(
                            "已改名成「{stem}」，但 {} 个页面还指着旧名「{origin}」，去页面里换一下",
                            used.len()
                        ));
                    }
                } else {
                    self.set_status(format!("已保存「{stem}」（carre/data/templates）"));
                }
            }
            Err(err) => self.set_status(format!("保存失败：{err}")),
        }
        cx.notify();
    }

    /// 另存为副本：试手改坏了也能退回原来那份。
    pub fn template_duplicate(&mut self, cx: &mut Context<Self>) {
        self.template_sync();
        let Some(mut template) = self.template_tool.current.clone() else {
            return;
        };
        let base = format!("{} 副本", template.name.trim());
        let mut n = 1;
        let name = loop {
            let candidate = if n == 1 {
                base.clone()
            } else {
                format!("{base}{n}")
            };
            if !self.template_tool.list.iter().any(|m| m.name == candidate) {
                break candidate;
            }
            n += 1;
        };
        template.name = name.clone();
        // 副本是「拿来当起点」的，必须能改 —— 锁定只属于原来那个工具页
        template.locked = false;
        match template::save_template(&template) {
            Ok(_) => {
                self.template_reload_list();
                self.template_open_quiet(&name);
                self.set_status(format!("另存为「{name}」"));
            }
            Err(err) => self.set_status(format!("另存失败：{err}")),
        }
        cx.notify();
    }

    /// 用当前模板建一个数据页，建完直接切过去（省得再去侧栏找）。
    pub fn template_make_page(&mut self, cx: &mut Context<Self>) {
        let Some(template) = self.template_tool.current.as_ref().map(|t| t.name.clone()) else {
            return;
        };
        if template.trim().is_empty() {
            self.set_status("先给模板起个名字，再拿它建页");
            cx.notify();
            return;
        }
        let existing: Vec<String> = carre_core::page::list_pages()
            .into_iter()
            .map(|meta| meta.name)
            .collect();
        let base = template.clone();
        let mut n = 1;
        let name = loop {
            let candidate = if n == 1 {
                base.clone()
            } else {
                format!("{base}{n}")
            };
            if !existing.contains(&candidate) {
                break candidate;
            }
            n += 1;
        };
        self.page_create(&name, &template, cx);
        self.switch_tool(&format!("{PAGE_PREFIX}{name}"), cx);
    }

    pub fn template_delete(&mut self, cx: &mut Context<Self>) {
        if self.template_tool.locked() {
            self.set_status("这个模板随工具页锁定，删模板请到那一页里「删除这一页」");
            cx.notify();
            return;
        }

        let origin = self.template_tool.origin.clone();
        if origin.is_empty() {
            return;
        }
        match template::delete_template(&origin) {
            Ok(_) => {
                self.template_tool.current = None;
                self.template_tool.origin.clear();
                self.template_tool.confirm_delete = false;
                self.template_tool.saved = None;
                self.template_tool.problems.clear();
                self.template_tool.name = Editor::new(false, "");
                self.template_tool.note = Editor::new(false, "");
                self.template_tool.key_column = Editor::new(false, "");
                self.template_reload_list();
                // 顺手打开下一个，免得右边空着
                if let Some(next) = self
                    .template_tool
                    .list
                    .iter()
                    .find(|m| m.error.is_none())
                    .map(|m| m.name.clone())
                {
                    self.template_open_quiet(&next);
                }
                self.set_status(format!(
                    "已删除「{origin}」（挪进 templates/.trash，可手动找回）"
                ));
            }
            Err(err) => self.set_status(format!("删除失败：{err}")),
        }
        cx.notify();
    }
}
