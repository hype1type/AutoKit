//! `CarreApp` 里「sections」这一块（从 settings.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

/// 「打开某个目录」按钮：三个按钮只差一个路径，写三遍就成了复制粘贴。
///
/// 路径用函数指针传（`paths::data_dir` 这种），点的时候才解析 —— 早取晚取
/// 结果一样，但签名里看得出「打开的是哪种目录」。
fn open_dir_button(
    id: &'static str,
    label: &'static str,
    dir: fn() -> std::path::PathBuf,
    cx: &mut Context<CarreApp>,
) -> impl gpui::IntoElement {
    widgets::button(id, label).on_click(cx.listener(move |this, _, _, cx| {
        let dir = dir();
        let ok = crate::platform::open_dir(&dir);
        this.set_status(if ok {
            format!("已打开 {}", dir.display())
        } else {
            format!("打不开 {}", dir.display())
        });
        cx.notify();
    }))
}

impl CarreApp {
    pub(crate) fn section_split(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let split = self.catalog_tool.split;
        let left_pct = (split * 100.0).round() as i32;
        let right_pct = 100 - left_pct;

        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(widgets::section_title("标准件目录 · 两栏比例"))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(step_button("split-dec", "－5%", cx, |this, cx| {
                        this.nudge_catalog_split(-SPLIT_STEP, cx)
                    }))
                    .child(
                        div()
                            .w(px(150.))
                            .flex_none()
                            .text_size(px(12.))
                            .font_weight(FontWeight::BOLD)
                            .font_family(theme::FONT_MONO)
                            .child(format!("{}% : {}%", left_pct, right_pct)),
                    )
                    .child(step_button("split-inc", "＋5%", cx, |this, cx| {
                        this.nudge_catalog_split(SPLIT_STEP, cx)
                    }))
                    .child(widgets::tool_sep())
                    .child(
                        widgets::button("split-half", "对半")
                            .on_click(cx.listener(|this, _, _, cx| this.apply_split(0.5, cx))),
                    )
                    .child(
                        widgets::button("split-legacy", "原版 1:2")
                            .on_click(cx.listener(|this, _, _, cx| this.apply_split(0.34, cx))),
                    )
                    .child(
                        widgets::button("split-default", "默认").on_click(cx.listener(
                            |this, _, _, cx| {
                                this.apply_split(carre_core::storage::SPLIT_DEFAULT, cx)
                            },
                        )),
                    ),
            )
            .child(self.split_preview())
            .child(widgets::hint(
                "也可以直接拖目录里两栏中间的分隔条：拖动即时生效，松手就记下来。",
            ))
    }

    /// 标准件目录左栏里「选型夹」占的高度。
    pub(crate) fn section_pick(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let ratio = self.catalog_tool.pick_ratio;
        let pct = (ratio * 100.0).round() as i32;
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(widgets::section_title("标准件目录 · 选型夹高度"))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(step_button("pick-dec", "－5%", cx, |this, cx| {
                        this.nudge_pick_ratio(-PICK_STEP, cx)
                    }))
                    .child(
                        div()
                            .w(px(96.))
                            .flex_none()
                            .text_size(px(12.))
                            .font_weight(FontWeight::BOLD)
                            .font_family(theme::FONT_MONO)
                            .child(format!("占左栏 {pct}%"))
                    )
                    .child(step_button("pick-inc", "＋5%", cx, |this, cx| {
                        this.nudge_pick_ratio(PICK_STEP, cx)
                    }))
                    .child(widgets::tool_sep())
                    .child(
                        widgets::button("pick-small", "矮").on_click(cx.listener(
                            |this, _, _, cx| this.apply_pick_ratio(0.16, cx),
                        )),
                    )
                    .child(
                        widgets::button("pick-mid", "中").on_click(cx.listener(
                            |this, _, _, cx| this.apply_pick_ratio(
                                carre_core::storage::PICK_RATIO_DEFAULT,
                                cx,
                            ),
                        )),
                    )
                    .child(
                        widgets::button("pick-tall", "高").on_click(cx.listener(
                            |this, _, _, cx| this.apply_pick_ratio(0.45, cx),
                        )),
                    ),
            )
            .child(widgets::hint(
                "选型夹装在标准件目录左栏的最下面；矮一点能多看几行编号，高一点能一次看全规格/T/F 三格。",
            ))
    }

    /// 比例预览条：左蓝右灰，宽度就是真实占比。
    pub(crate) fn split_preview(&self) -> gpui::Div {
        const TRACK: f32 = 420.0;
        let split = self.catalog_tool.split;
        let left = (TRACK * split).round().clamp(1.0, TRACK - 1.0);
        let seg = |width: Option<f32>, bg: gpui::Hsla, fg: gpui::Hsla, label: &'static str| {
            let mut cell = div()
                .h_full()
                .overflow_hidden()
                .flex()
                .items_center()
                .justify_center()
                .bg(bg)
                .text_size(px(10.))
                .text_color(fg)
                .whitespace_nowrap();
            cell = match width {
                Some(w) => cell.w(px(w)).flex_none(),
                None => cell.flex_1(),
            };
            cell.child(label)
        };
        div()
            .w(px(TRACK))
            .h(px(20.))
            .flex()
            .rounded_sm()
            .overflow_hidden()
            .border_1()
            .border_color(theme::c(theme::BORDER))
            .child(seg(
                Some(left),
                theme::accent_fill(),
                theme::fixed(theme::TEXT_ON_ACCENT),
                "标准件图片",
            ))
            .child(seg(
                None,
                theme::c(theme::ACCENT_SOFT),
                theme::c(theme::MUTED),
                "技术条件 / 规格",
            ))
    }

    pub(crate) fn section_input(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let visible = self.input_pane_visible;
        let width = self.parser.input_width.round() as i32;
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(widgets::section_title("标准件解析 · 输入栏"))
            .child(
                widgets::checkbox(
                    "settings-input-visible",
                    "显示输入栏（Ctrl+I 切换）",
                    visible,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.input_pane_visible = !this.input_pane_visible;
                    this.persist_ui();
                    cx.notify();
                })),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .w(px(64.))
                            .flex_none()
                            .text_size(px(12.))
                            .text_color(theme::c(theme::MUTED))
                            .child("输入栏宽"),
                    )
                    .child(step_button("input-dec", "－20", cx, |this, cx| {
                        this.nudge_input_width(-WIDTH_STEP, cx)
                    }))
                    .child(
                        div()
                            .w(px(80.))
                            .flex_none()
                            .text_size(px(12.))
                            .font_family(theme::FONT_MONO)
                            .child(format!("{} px", width)),
                    )
                    .child(step_button("input-inc", "＋20", cx, |this, cx| {
                        this.nudge_input_width(WIDTH_STEP, cx)
                    }))
                    .child(widgets::button("input-reset", "复位").on_click(cx.listener(
                        |this, _, _, cx| {
                            this.parser.input_width = carre_core::storage::INPUT_WIDTH_DEFAULT;
                            this.persist_ui();
                            cx.notify();
                        },
                    )))
                    .child(widgets::hint("也可以拖结果区与输入栏之间的分隔条")),
            )
    }

    /// 维护：清理「没人用的图片」。
    ///
    /// 删页 / 删条目之后图片文件还在磁盘上（数据是数据、磁盘是磁盘），越攒越多。
    /// 这里给一个入口扫一遍：列出没人引用的图，可以一张一张删，也可以全选删。
    pub(crate) fn section_maintenance(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(widgets::section_title("维护"))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        widgets::button("settings-orphans", "检查未使用的图片…")
                            .on_click(cx.listener(|this, _, _, cx| this.orphan_open(cx))),
                    )
                    .child(widgets::hint(
                        "删页 / 删条目后留在 pages/media 下的图；删＝挪进 media/.trash",
                    )),
            )
            // 日志一直在写，但要能「拿到手」才有用：出问题时不用教用户
            // 去哪个目录翻文件，点一下复制，粘过来就是完整上下文。
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(open_dir_button(
                        "settings-open-data",
                        "打开数据目录",
                        carre_core::paths::data_dir,
                        cx,
                    ))
                    .child(open_dir_button(
                        "settings-open-config",
                        "打开配置目录",
                        carre_core::paths::config_dir,
                        cx,
                    ))
                    .child(open_dir_button(
                        "settings-open-logs",
                        "打开日志目录",
                        carre_core::paths::logs_dir,
                        cx,
                    ))
                    .child(
                        widgets::button("settings-copy-log", "复制最近日志").on_click(cx.listener(
                            |this, _, _, cx| {
                                let text = crate::log::tail(200);
                                if text.is_empty() {
                                    this.set_status("还没有日志");
                                } else {
                                    this.copy_text(&text, cx);
                                    this.set_status("最近 200 行日志已复制到剪贴板");
                                }
                                cx.notify();
                            },
                        )),
                    ),
            )
            .child(widgets::hint(
                "程序不报错但行为不对时：先「复制最近日志」，里面能看到刚才做了什么",
            ))
            // 换机器 / 重装系统之前必须点一下：图是实体文件，
            // 手工拷目录极容易漏掉 points、分组、旋转角度这些边角状态。
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        widgets::button("settings-backup", "备份整库…")
                            .on_click(cx.listener(|this, _, _, cx| this.backup_library(cx))),
                    )
                    .child(widgets::button("settings-restore", "从备份还原…").on_click(
                        cx.listener(|this, _, window, cx| this.restore_library(window, cx)),
                    ))
                    .child(widgets::hint(
                        if let Some(latest) =
                            carre_core::backup::list(carre_core::paths::base_dir()).first()
                        {
                            // 界面上直接给一行「上次备份是什么时候」，
                            // 否则用户永远不知道自己到底有没有备过
                            format!("上次：{}（{}）", latest.name, latest.summary())
                        } else {
                            "还没有备份".to_string()
                        },
                    )),
            )
            .child(widgets::hint(
                "备份包含 carre/data 整棵（规格分片、图片、页面、模板）+ carre/config 整棵\
                 （界面设置、录入标记、历史库、注册码）；还原前会先自动备份当前库（还原前-…），\
                 选错了还能退回来",
            ))
    }

    /// 备份整库：几百个文件，扔到后台线程，界面不冻。
    pub(crate) fn backup_library(&mut self, cx: &mut Context<Self>) {
        let Some(window) = crate::tick::window(cx) else {
            return;
        };
        let weak = cx.entity().downgrade();
        self.set_status("正在备份整库…（图片多时要几秒）");
        cx.notify();
        cx.spawn(async move |_this, cx| {
            let base = carre_core::paths::base_dir().to_path_buf();
            let result = cx
                .background_executor()
                .spawn({
                    let base = base.clone();
                    async move { carre_core::backup::make(&base, "库") }
                })
                .await;
            let _ = crate::tick::run(window, &weak, cx, move |app, cx| {
                match result {
                    Ok(info) => {
                        crate::log_info!("整库备份：{} · {}", info.name, info.summary());
                        app.set_status(format!("已备份：{}（{}）", info.name, info.summary()));
                    }
                    Err(err) => {
                        crate::log_error!("整库备份失败：{err}");
                        app.set_status(format!("备份失败：{err}"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// 从备份还原。选目录 → 确认 → 后台覆盖 → 重读全部内存状态。
    pub(crate) fn restore_library(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let base = carre_core::paths::base_dir();
        let root = carre_core::backup::backup_root(base);
        if carre_core::backup::list(base).is_empty() {
            window.activate_window();
            self.set_status("还没有任何备份，先点「备份整库」");
            cx.notify();
            return;
        }

        let Some(dir) = rfd::FileDialog::new()
            .set_title("选择要还原的备份目录")
            .set_directory(&root)
            .pick_folder()
        else {
            window.activate_window();
            return;
        };
        window.activate_window();

        // 选到 backups/ 根目录本身、或者随便一个目录：直接拒绝，
        // 别把不相干的东西往 data 里拷。
        if !dir.join("data").is_dir() && !dir.join("config").is_dir() {
            self.set_status("这个目录不像备份：里面没有 data/ 也没有 config/");
            cx.notify();
            return;
        }

        let answer = rfd::MessageDialog::new()
            .set_title("还原整库")
            .set_description(format!(
                "会用这份备份覆盖当前数据：\n{}\n\n\
                 当前库会先自动备份成「还原前-…」，选错了还能退回来。",
                dir.display()
            ))
            .set_buttons(rfd::MessageButtons::YesNo)
            .set_level(rfd::MessageLevel::Warning)
            .show();
        window.activate_window();
        if answer != rfd::MessageDialogResult::Yes {
            self.set_status("已取消还原");
            cx.notify();
            return;
        }

        let Some(handle) = crate::tick::window(cx) else {
            return;
        };
        let weak = cx.entity().downgrade();
        self.set_status("正在还原…");
        cx.notify();
        cx.spawn(async move |_this, cx| {
            let base = carre_core::paths::base_dir().to_path_buf();
            let result = cx
                .background_executor()
                .spawn({
                    let dir = dir.clone();
                    let base = base.clone();
                    async move { carre_core::backup::restore(&dir, &base) }
                })
                .await;
            let _ = crate::tick::run(handle, &weak, cx, move |app, cx| {
                match result {
                    Ok((count, safety)) => {
                        // 先重读再报状态：状态栏那句话说的是新数据
                        app.reload_after_restore(cx);
                        crate::log_info!(
                            "整库还原：{count} 个文件，还原前的库在 {}",
                            safety.display()
                        );
                        app.set_status(format!(
                            "已还原 {count} 个文件（还原前的库在 {}）",
                            safety.display()
                        ));
                    }
                    Err(err) => {
                        crate::log_error!("整库还原失败：{err}");
                        app.set_status(format!("还原失败：{err}"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn section_window(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let topmost = self.topmost;
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(widgets::section_title("窗口"))
            .child(
                widgets::checkbox("settings-topmost", "窗口置顶（Ctrl+T）", topmost)
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_topmost(cx))),
            )
            .child(
                widgets::checkbox("settings-dark", "深色主题（看图更省眼）", self.dark)
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_dark(cx))),
            )
            .child(
                widgets::checkbox(
                    "settings-follow-system",
                    "跟随系统深浅色（切换会覆盖上面的手动选择）",
                    self.follow_system_theme,
                )
                .on_click(cx.listener(|this, _, _, cx| this.toggle_follow_system_theme(cx))),
            )
            .child(widgets::hint(
                "置顶之后窗口一直浮在别的程序上面，适合一边看图一边录入。",
            ))
    }

    /// 行为：不需要用户盯着的那些「自动干什么」。
    pub(crate) fn section_behavior(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(widgets::section_title("剪贴板"))
            .child(
                widgets::checkbox("settings-clip", "复制编号即查", self.clipboard_watch)
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_clipboard_watch(cx))),
            )
            .child(widgets::hint(
                "相当于早期的桌面悬浮球：开着时每 0.7 秒看一眼剪贴板，\
                 复制到标准件编号就自动跳到目录选中它。",
            ))
    }
}
