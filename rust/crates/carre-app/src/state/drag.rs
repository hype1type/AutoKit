//! `CarreApp` 里「drag」这一块（从 state.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl CarreApp {
    /// 按在自绘滚动条上：压在滑块上就开始拖，点在轨道空白处就跳过去。
    ///
    /// 之所以自己算，是因为这条「条」是我们画出来的一个 div —— gpui 并不知道
    /// 它和那个滚动容器的关系，得手动把「滑块走了多少像素」换算成「内容滚多少」。
    pub fn scroll_bar_press(
        &mut self,
        handle: gpui::ScrollHandle,
        vertical: bool,
        ev: &gpui::MouseDownEvent,
        cx: &mut Context<Self>,
    ) {
        let b = handle.bounds();
        let max = handle.max_offset();
        let offset = handle.offset();
        let (view, span, at, base) = if vertical {
            (
                f32::from(b.size.height),
                f32::from(max.height),
                f32::from(ev.position.y - b.top()),
                f32::from(offset.y),
            )
        } else {
            (
                f32::from(b.size.width),
                f32::from(max.width),
                f32::from(ev.position.x - b.left()),
                f32::from(offset.x),
            )
        };
        if span <= 1.0 || view <= 1.0 {
            return;
        }
        let thumb = (view * view / (view + span)).clamp(24.0f32.min(view), view);
        let travel = (view - thumb).max(0.0);
        let thumb_at = travel * (-base / span).clamp(0.0, 1.0);
        // 压在滑块上 = 拖；压在轨道上 = 把滑块挪到指针处（跟系统滚动条一个手感）
        if at >= thumb_at && at <= thumb_at + thumb {
            self.scroll_drag = Some(ScrollDrag {
                handle,
                vertical,
                start_pos: at,
                start_offset: base,
            });
        } else {
            let target = (at - thumb / 2.0).clamp(0.0, travel);
            let ratio = if travel > 0.0 { target / travel } else { 0.0 };
            let value = -ratio * span;
            let mut next = handle.offset();
            if vertical {
                next.y = px(value);
            } else {
                next.x = px(value);
            }
            handle.set_offset(next);
            self.scroll_drag = Some(ScrollDrag {
                handle,
                vertical,
                start_pos: at,
                start_offset: value,
            });
        }
        cx.notify();
    }

    /// 拖滚动条：指针位移 → 滑块位移 → 内容位移。
    pub(crate) fn drag_scroll(&mut self, x: f32, y: f32, cx: &mut Context<Self>) {
        let Some(drag) = self.scroll_drag.clone() else {
            return;
        };
        let b = drag.handle.bounds();
        let max = drag.handle.max_offset();
        let (view, span, now) = if drag.vertical {
            (
                f32::from(b.size.height),
                f32::from(max.height),
                y - f32::from(b.top()),
            )
        } else {
            (
                f32::from(b.size.width),
                f32::from(max.width),
                x - f32::from(b.left()),
            )
        };
        if span <= 1.0 || view <= 1.0 {
            return;
        }
        let thumb = (view * view / (view + span)).clamp(24.0f32.min(view), view);
        let travel = (view - thumb).max(1.0);
        let delta = (now - drag.start_pos) * (span / travel);
        let mut offset = drag.handle.offset();
        if drag.vertical {
            offset.y = px(drag.start_offset - delta);
        } else {
            offset.x = px(drag.start_offset - delta);
        }
        drag.handle.set_offset(offset);
        cx.notify();
    }

    /// 拖动中的鼠标移动：解析输入栏分隔条 / 目录两栏分隔条 / 图面拖动（同一时刻只会有一个在拖）。
    pub fn drag_moved(&mut self, x: f32, y: f32, window: &mut Window, cx: &mut Context<Self>) {
        // 拖自绘滚动条最优先：按在条上时下面那格输入框也可能进入了「拖选」
        // 状态，若按常规顺序先判选字，条就拖不动了。
        if self.scroll_drag.is_some() {
            self.drag_scroll(x, y, cx);
            return;
        }
        // 输入框里按着拖 = 选文字。放在最前面：它和别的拖动互斥，
        // 而「按着不动」在别的分支里会误判成分隔条 / 图面拖动。
        if let Some(target) = self.selecting_editor() {
            if !crate::platform::left_button_down() {
                // 松手事件丢了（松在窗口外）也得收尾，否则选区会一直跟着鼠标长
                if let Some(editor) = self.editor_for(target) {
                    editor.end_select();
                }
                cx.notify();
                return;
            }
            let index = self
                .editor_for(target)
                .map(|editor| editor.index_for_point(gpui::point(px(x), px(y)), window));
            if let Some(index) = index {
                if let Some(editor) = self.editor_for(target) {
                    editor.extend_select(index);
                }
                cx.notify();
            }
            return;
        }
        if self.quick.result.selecting() {
            // 速查结果框里拖选：按窗口坐标算字节位置，一直拉到指针所在处
            let index = self
                .quick
                .result
                .index_for_point(gpui::point(px(x), px(y)), window);
            self.quick.result.extend_select(index);
            cx.notify();
        } else if self.parser.drag_start.is_some() {
            self.drag_divider(x, cx);
        } else if self.catalog_tool.split_drag.is_some() {
            self.drag_catalog_split(x, cx);
        } else if self.dragging_pane().is_some() {
            // 拖出画布边界后画布收不到移动事件，靠根节点这一层续上
            self.drag_pane(x, y, cx);
        } else if self.preview_panning() {
            self.preview_drag(x, y, cx);
        }
    }

    /// 看大图的图面是否正在拖动（它不在左右两栏里，`dragging_pane` 管不到）。
    ///
    /// 注意：弹层用了 `.occlude()`（`HitboxBehavior::BlockMouse`），命中路径走到那儿
    /// 就断了 —— 指针在弹层上时这里挂的根节点监听器**收不到**任何鼠标事件。
    /// 所以预览的「松手收尾」由弹层自己负责（`preview_end_drag`），这里只是兜底。
    pub fn preview_panning(&self) -> bool {
        self.catalog_tool
            .preview
            .as_ref()
            .map(|preview| preview.is_dragging())
            .unwrap_or(false)
    }

    /// 焦点所在的那个输入框是不是正在被鼠标拖着选字。
    ///
    /// 根节点的 `on_mouse_move` 只在「有拖动在进行」时挂上（常驻会挡住面板里的
    /// 点击），这个判定就是它的挂载条件之一。
    pub fn selecting_editor(&self) -> Option<FocusTarget> {
        if self.focus == FocusTarget::None {
            return None;
        }
        self.peek_editor(self.focus)
            .filter(|editor| editor.selecting())
            .map(|_| self.focus)
    }

    /// 松开鼠标：结束拖动，并把新布局写回配置（下次启动照旧）。
    /// 没在拖时是空操作，所以监听器常驻挂在根节点上也无副作用 —— 这样
    /// 「按下后帧还没重绘就松开」的极快操作也不会把拖动状态卡住。
    pub fn drag_finished(&mut self, cx: &mut Context<Self>) {
        let mut dirty = false;
        if self.parser.drag_start.take().is_some() {
            dirty = true;
        }
        // 拖滚动条不用记盘（滚到哪不是配置）
        self.scroll_drag = None;
        if self.catalog_tool.split_drag.take().is_some() {
            let split = self.catalog_tool.split;
            self.set_status(format!(
                "两栏比例已保存：{}% : {}%",
                (split * 100.0).round() as i32,
                100 - (split * 100.0).round() as i32
            ));
            dirty = true;
        }
        if dirty {
            self.persist_ui();
        }
        // 图面的平移 / 框选：松手才落地（框选要等这一刻才知道框完了）
        self.end_pane_drag(cx);
        // 速查结果框的拖选：鼠标松在框外也在这里收尾（选区留着）
        self.quick.result.end_select();
        // 输入框里拖选同理：松手后选区留着，只是不再跟着鼠标
        if self.focus != FocusTarget::None {
            if let Some(editor) = self.editor_for(self.focus) {
                editor.end_select();
            }
        }
        if let Some(preview) = self.catalog_tool.preview.as_mut() {
            preview.end_drag();
        }
        cx.notify();
    }
}
