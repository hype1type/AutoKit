//! `CarreApp` 上属于「pane」这一块的方法（从 catalog.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆四千行。

use super::*;

impl CarreApp {
    /// 两栏之间的分隔条：按住左右拖，改「标准件图片 / 规格」的宽度比例。
    /// 视觉上是一条 5px 细线，命中区做到 15px 宽（外面套一层透明容器），
    /// 否则鼠标要精确压在细线上才抓得住。
    pub(crate) fn catalog_split_divider(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let dragging = self.catalog_tool.split_drag.is_some();
        div()
            .w(px(15.))
            .flex_none()
            .flex()
            .justify_center()
            .cursor(gpui::CursorStyle::ResizeLeftRight)
            .child(
                div()
                    .w(px(5.))
                    .h_full()
                    .rounded_sm()
                    .bg(theme::c(if dragging {
                        theme::ACCENT
                    } else {
                        theme::BORDER
                    }))
                    .hover(|s| s.bg(theme::c(theme::ACCENT))),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                    let total = f32::from(this.catalog_tool.left.bounds.get().size.width)
                        + f32::from(this.catalog_tool.right.bounds.get().size.width);
                    this.catalog_tool.split_drag = Some((
                        f32::from(ev.position.x),
                        this.catalog_tool.split,
                        total.max(1.0),
                    ));
                    cx.notify();
                }),
            )
    }

    /// 拖两栏分隔条：左栏占比 = 起始占比 + 横向位移 / 两栏总宽。
    pub fn drag_catalog_split(&mut self, x: f32, cx: &mut Context<Self>) {
        let Some((start_x, start_split, total)) = self.catalog_tool.split_drag else {
            return;
        };
        if total <= 1.0 {
            return;
        }
        let split = start_split + (x - start_x) / total;
        self.catalog_tool.split = split.clamp(
            carre_core::storage::SPLIT_MIN,
            carre_core::storage::SPLIT_MAX,
        );
        cx.notify();
    }

    /// 裁剪框（画到画布上）＋框左上角的组号徽章（叠在画布上，可点）。
    ///
    /// 只画**属于当前这张图**的框：技术条件图和规格图是两张不同的扫描件，
    /// 坐标只在各自那张上有意义。以前只有一份坐标列表，切栏之后技术条件的框
    /// 就直接盖在规格图上了（生成时也按规格图裁，于是两张图全错）。
    ///
    /// 只读访问 `self`：徽章的坐标要按上一帧的图面几何换算，
    /// 不能和外面 `pane_mut` 的可变借用同时存在。
    pub(crate) fn crop_marks(
        &self,
        index: usize,
        cx: &mut Context<Self>,
    ) -> (Vec<crate::image_view::CropMark>, Vec<gpui::AnyElement>) {
        let mut marks: Vec<crate::image_view::CropMark> = Vec::new();
        let mut badges: Vec<gpui::AnyElement> = Vec::new();
        let Some(crops) = self.catalog_tool.crop.as_ref() else {
            return (marks, badges);
        };
        let pane = if index == 0 {
            &self.catalog_tool.left
        } else {
            &self.catalog_tool.right
        };
        let Some(src) = pane
            .path
            .as_ref()
            .and_then(|path| crops.sources.iter().position(|item| &item.path == path))
        else {
            return (marks, badges);
        };
        let on_image = crops.marks_on(src);
        for (_, rect) in &on_image {
            marks.push(crate::image_view::CropMark {
                x: rect.x,
                y: rect.y,
                w: rect.w,
                h: rect.h,
                color: theme::crop_color(rect.group),
            });
        }
        if let Some((start, end)) = pane.crop_drag {
            marks.push(crate::image_view::CropMark {
                x: start.0.min(end.0),
                y: start.1.min(end.1),
                w: (start.0 - end.0).abs(),
                h: (start.1 - end.1).abs(),
                color: theme::ACCENT,
            });
        }
        // 徽章位置 = 图像原点换算到画布左上角
        let bounds = pane.bounds.get();
        let origin = pane.image_origin();
        let scale = pane.scale();
        let (ox, oy) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
        for (n, (i, rect)) in on_image.iter().enumerate() {
            let left = origin.x - ox + rect.x * scale;
            let top = origin.y - oy + rect.y * scale;
            let color: gpui::Hsla = gpui::rgb(theme::crop_color(rect.group)).into();
            let i = *i;
            badges.push(
                div()
                    .id(SharedString::from(format!("crop-badge-{index}-{i}")))
                    .absolute()
                    .left(px(left))
                    .top(px(top))
                    .h(px(16.))
                    .px(px(4.))
                    .flex()
                    .items_center()
                    .rounded_sm()
                    .bg(color)
                    .text_size(px(10.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(gpui::rgb(theme::TEXT_ON_ACCENT))
                    .cursor_pointer()
                    // 编号用**本图序号**：切到另一张图时不会从 3 开始。
                    .child(format!("{}·{}", rect.group, n + 1))
                    // 左键点徽章：组号循环（1 → 2 → … → 1，不用重画）
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| this.crop_cycle_group(i, cx)),
                    )
                    // 右键删掉这一块
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, _, _, cx| this.crop_delete_rect(i, cx)),
                    )
                    .into_any_element(),
            );
        }
        (marks, badges)
    }

    pub(crate) fn pane_view(
        &mut self,
        index: usize,
        label: &str,
        trailing: Option<gpui::Div>,
        width: Option<f32>,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let active = self.catalog_tool.active_pane == index;
        let has_image = self.catalog_tool.pane_mut(index).has_image();
        // 裁剪模式下**两栏都能框**：技术条件在右栏、标准件在左栏，各框各的
        let cropping = self.catalog_tool.crop.is_some() && has_image;
        let panning = if index == 0 {
            self.catalog_tool.left.pan_drag.is_some()
        } else {
            self.catalog_tool.right.pan_drag.is_some()
        };
        // 纹理按「屏幕上实际占多少像素」重建：大图不再让 GPU 每帧做 6~8 倍缩小，
        // 平移时的细线闪动与掉帧都是这么来的。
        let view_w = f32::from(self.catalog_tool.pane_mut(index).bounds.get().size.width);
        let dpi = self.ui_scale;
        self.catalog_tool
            .pane_mut(index)
            .ensure_display_texture(view_w, dpi);
        // 裁剪框（图像坐标 → 画布上直接画），以及框左上角的组号徽章。
        // 必须在拿 `&mut pane` 之前算好：徽章要用只读的几何信息，
        // 一边可变借用 pane、一边查 crop 状态是借不出来的。
        let (marks, badges) = self.crop_marks(index, cx);
        let pane = self.catalog_tool.pane_mut(index);
        let note = pane.note.clone();
        let readout = {
            let (w, h) = pane.natural();
            if pane.has_image() {
                let pos = match pane.pinned.or(pane.cursor) {
                    Some((x, y)) => format!("x {:.0} · y {:.0}", x, y),
                    None => "移入图面看坐标".to_string(),
                };
                format!(
                    "{} × {} · {:.0}% · {}",
                    w as u32,
                    h as u32,
                    pane.scale() * 100.0,
                    pos
                )
            } else {
                "尚无图片".to_string()
            }
        };
        let element = pane.element(SharedString::from(format!("image-{}", index)), marks);

        // 每栏只留标题：看图按钮集中到上面那一行（窄窗口下分开摆会被挤掉）。
        let toolbar = pane_header(label, active, trailing);
        let canvas_area = self.pane_canvas(
            PaneCanvas {
                index,
                element,
                badges,
                has_image,
                active,
                cropping,
                panning,
            },
            cx,
        );
        let status_line = pane_status_line(readout, note, has_image);

        let mut root = div().flex().flex_col().min_w_0().min_h_0().gap_1();
        // 有固定宽度就跟窗口走（比例是记下来的那个）；没有就吃掉剩下的空间。
        root = match width {
            Some(w) => root.w(px(w)).flex_none(),
            None => root.flex_1(),
        };
        root.child(toolbar).child(canvas_area).child(status_line)
    }

    /// 画布本体：图片元素 + 裁剪框徽章 + 三种鼠标交互（点选 / 拖动 / 滚轮）。
    pub(crate) fn pane_canvas(&mut self, canvas: PaneCanvas, cx: &mut Context<Self>) -> gpui::Div {
        let PaneCanvas {
            index,
            element,
            badges,
            has_image,
            active,
            cropping,
            panning,
        } = canvas;
        let canvas = div()
            .relative()
            .flex_1()
            .min_h_0()
            .border_1()
            .border_color(theme::c(if active { theme::ACCENT } else { theme::BORDER }))
            .rounded_sm()
            .overflow_hidden()
            .bg(theme::c(theme::TOOLBAR_BG))
            .cursor(if panning {
                gpui::CursorStyle::ClosedHand
            } else if cropping {
                gpui::CursorStyle::Crosshair
            } else {
                gpui::CursorStyle::OpenHand
            })
            .child(element)
            .children(badges)
            .children((!has_image).then(|| {
                // 空槽位给一块正经的占位说明：原来只有脚下那行小字，
                // 用户第一眼看到的是「一大片空白」。
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_1()
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(theme::c(theme::MUTED))
                            .child("这个槽位还没有图片"),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme::c(theme::HINT_TEXT))
                            .child("点上面「文件…」选一张，或复制图片后按 Ctrl+V"),
                    )
            }));
        self.pane_interactions(canvas, index, cx)
    }

    /// 画布上的三种鼠标交互：点选 / 拖动（平移或框裁剪）/ 滚轮缩放。
    pub(crate) fn pane_interactions(
        &mut self,
        target: gpui::Div,
        index: usize,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        target
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                    this.catalog_tool.active_pane = index;
                    let cropping = this.catalog_tool.crop.is_some();
                    let pane = this.catalog_tool.pane_mut(index);
                    pane.set_cursor_from_screen(ev.position);
                    if cropping {
                        // 裁剪模式下拖 = 框区域（滚轮仍可上下移动，见 on_scroll_wheel）
                        pane.begin_crop(ev.position);
                    } else if pane.has_image() {
                        // 按住拖 = 移动图片；几乎没动就松开 = 钉住十字（老行为）
                        pane.begin_pan(ev.position);
                    }
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(move |this, ev: &MouseMoveEvent, _, cx| {
                // 只有坐标真的变了才重绘：鼠标在图上挪 1px 也整窗重排的话，
                // 滚图时会跟滚轮事件抢帧，看起来就是「卡」。
                let changed = {
                    let pane = this.catalog_tool.pane_mut(index);
                    if !pane.has_image() {
                        return;
                    }
                    // 拖动中的优先级最高：只跟拖动，不刷坐标读数
                    if pane.crop_drag.is_some() {
                        let moved = pane.drag_crop(ev.position);
                        if moved {
                            cx.notify();
                        }
                        return;
                    }
                    if pane.pan_drag.is_some() {
                        let moved = pane.drag_pan(ev.position);
                        if moved {
                            cx.notify();
                        }
                        return;
                    }
                    let before = pane.cursor;
                    pane.set_cursor_from_screen(ev.position);
                    pane.cursor != before
                };
                if changed {
                    cx.notify();
                }
            }))
            .on_scroll_wheel(cx.listener(move |this, ev: &ScrollWheelEvent, _, cx| {
                this.catalog_tool.active_pane = index;
                let needs_anim = {
                    let pane = this.catalog_tool.pane_mut(index);
                    if !pane.has_image() {
                        return;
                    }
                    pane.wheel(ev.delta, ev.modifiers)
                };
                if needs_anim {
                    // 滚动不直接跳到位，交给缓动循环一帧帧追（见 `kick_pan_anim`）
                    this.kick_pan_anim(cx);
                } else {
                    cx.notify();
                }
            }))
    }

    /// 启动平移缓动：同一时刻只跑一个循环，负责把两栏的 `pan` 追到 `pan_goal`。
    pub(crate) fn kick_pan_anim(&mut self, cx: &mut Context<Self>) {
        if self.catalog_tool.pan_animating {
            cx.notify();
            return;
        }
        self.catalog_tool.pan_animating = true;
        let Some(window) = crate::tick::window(cx) else {
            self.catalog_tool.pan_animating = false;
            return;
        };
        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(10))
                .await;
            let tick = crate::tick::run(window, &this, cx, |app, cx| {
                let mut moving = false;
                for index in 0..2 {
                    if app.catalog_tool.pane_mut(index).tick_pan(0.010) {
                        moving = true;
                    }
                }
                if !moving {
                    app.catalog_tool.pan_animating = false;
                }
                cx.notify();
                moving
            });
            match tick {
                crate::tick::Tick::Done(true) | crate::tick::Tick::Busy => {}
                crate::tick::Tick::Done(false) | crate::tick::Tick::Gone => break,
            }
        })
        .detach();
    }

    // ------------------------------------------------------------------
    // 挂图
    // ------------------------------------------------------------------
    /// 作用于**当前栏**的三个看图动作（共享工具行调用）。
    pub(crate) fn active_pane(&self) -> usize {
        self.catalog_tool.active_pane
    }

    pub fn catalog_fit(&mut self) {
        let index = self.active_pane();
        self.catalog_tool.pane_mut(index).fit();
    }

    /// 旋转当前栏 90°：**角度会记到 `carre/data/image_rotation.json`**，
    /// 下次打开同一张图还是这个方向（手册扫描件常常是躺着的）。
    pub fn catalog_rotate(&mut self) {
        let index = self.active_pane();
        let (path, rotation) = {
            let pane = self.catalog_tool.pane_mut(index);
            if !pane.has_image() {
                return;
            }
            pane.rotate();
            (pane.path.clone(), pane.rotation)
        };
        // 转完之后，这张图上已经画好的框（图像坐标）就和画面错位了：
        // 与其留一堆歪框，不如清掉重画 —— 只清这一张图的。
        if let (Some(path), Some(crop)) = (path.as_ref(), self.catalog_tool.crop.as_mut()) {
            if let Some(src) = crop.sources.iter().position(|item| &item.path == path) {
                crop.rects.retain(|rect| rect.src != src);
            }
        }
        if let Some(path) = path {
            let text = match carre_core::specs::set_rotation(&path, rotation) {
                Ok(()) if rotation == 0 => "已转回正放（角度已记录）".to_string(),
                Ok(()) => format!("旋转 {rotation}°（已记录：下次打开还是这个角度）"),
                Err(err) => format!("旋转 {rotation}°，但角度没记下来：{err}"),
            };
            self.set_status(text);
        }
    }

    /// 移除当前栏挂的那张图：先弹确认，确认后**挪进回收站**（不永久删除）。
    ///
    /// 挂图是「单向」的时候（只能挂不能撤）挂错了很麻烦：再挂一次覆盖，旧文件
    /// 还留在 `images/<编号>/` 里变孤儿。这里把撤回补齐；而撤回本身也不该是
    /// 「一键就没」的动作，所以先问一句。
    pub fn remove_slot_image(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some((code, slot)) = self.target_slot(index, cx) else {
            return;
        };
        if self
            .specs
            .get(&code)
            .and_then(|part| carre_core::specs::part_image_decl(part, &slot))
            .is_none()
        {
            self.set_status(format!("{code} 的「{slot}」本来就没挂图"));
            cx.notify();
            return;
        }
        self.catalog_tool.confirm_remove = Some((code, slot));
        self.set_status("确认要移除吗？（图片会移入回收站，不会永久删除）");
        cx.notify();
    }

    /// 确认移除：摘掉声明 + 把图片挪进 `carre/data/specs/.trash/`。
    pub fn confirm_remove(&mut self, cx: &mut Context<Self>) {
        let Some((code, slot)) = self.catalog_tool.confirm_remove.take() else {
            return;
        };
        let index = if slot == SLOT_PART { 0 } else { 1 };
        let hist = carre_core::history::begin(&code, &slot);
        match carre_core::specs::detach_image(&code, &slot) {
            Ok(Some(path)) => {
                carre_core::history::end(&code, &slot, "移除", "", hist);
                self.reload_specs();
                self.catalog_tool.pane_mut(index).image = None;
                self.rebuild_row_items();
                self.catalog_tool.coverage_cache = None;
                self.set_status(format!(
                    "已移除 {code} 的「{slot}」图，文件在回收站：{}",
                    path.file_name()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_default()
                ));
            }
            Ok(None) => {
                carre_core::history::end(&code, &slot, "移除", "", hist);
                self.reload_specs();
                self.catalog_tool.pane_mut(index).image = None;
                self.rebuild_row_items();
                self.catalog_tool.coverage_cache = None;
                self.set_status(format!(
                    "已移除 {code} 的「{slot}」图（图片文件不在标准位置，只清了记录）"
                ));
            }
            Err(err) => {
                carre_core::history::end(&code, &slot, "移除", "", hist);
                self.set_status(format!("移除失败：{err}"))
            }
        }
        // 重新选一次，让右栏按「还有哪个槽位有图」自动切过去
        if let Some(active) = self.catalog_tool.active_code.clone() {
            self.catalog_select(&active, cx);
        }
        cx.notify();
    }

    pub fn cancel_remove(&mut self, cx: &mut Context<Self>) {
        self.catalog_tool.confirm_remove = None;
        self.set_status("已取消移除");
        cx.notify();
    }

    /// 在资源管理器里打开这个编号的图片目录（看看都挂了些什么、手动整理）。
    pub fn open_image_folder(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some((code, _slot)) = self.target_slot(index, cx) else {
            return;
        };
        let dir = carre_core::specs::image_dir_of(&code);
        let dir = if dir.is_dir() {
            dir
        } else {
            carre_core::paths::images_dir()
        };
        let opened = std::process::Command::new("explorer")
            .arg(&dir)
            .spawn()
            .map(|_| true)
            .unwrap_or(false);
        self.set_status(if opened {
            format!("已打开 {}", dir.display())
        } else {
            format!("打不开 {}（可以在资源管理器里自己进）", dir.display())
        });
        cx.notify();
    }

    // ------------------------------------------------------------------
    // 裁剪：框区域 → 按组号合并 → 指派给技术条件 / 规格
    // ------------------------------------------------------------------
    /// 正在拖动的那一栏（平移或框选）。
    pub fn dragging_pane(&self) -> Option<usize> {
        for index in 0..2 {
            let pane = if index == 0 {
                &self.catalog_tool.left
            } else {
                &self.catalog_tool.right
            };
            if pane.pan_drag.is_some() || pane.crop_drag.is_some() {
                return Some(index);
            }
        }
        None
    }

    /// 拖动中的鼠标移动（根节点在拖出画布后仍能收到移动事件）。
    pub fn drag_pane(&mut self, x: f32, y: f32, cx: &mut Context<Self>) {
        let Some(index) = self.dragging_pane() else {
            return;
        };
        // 左键已经松了（松在窗口外之类，up 没收到尾）：按正常松手收尾。
        // 否则这次拖动会一直挂着，图跟着鼠标跑。
        if !crate::platform::left_button_down() {
            self.end_pane_drag(cx);
            return;
        }
        let position = gpui::point(px(x), px(y));
        let moved = {
            let pane = self.catalog_tool.pane_mut(index);
            if pane.crop_drag.is_some() {
                pane.drag_crop(position)
            } else {
                pane.drag_pan(position)
            }
        };
        if moved {
            cx.notify();
        }
    }

    /// 松开鼠标：结束平移（没怎么动就当成「点一下」→ 钉住十字），或收下刚框出的区域。
    pub fn end_pane_drag(&mut self, cx: &mut Context<Self>) {
        let Some(index) = self.dragging_pane() else {
            return;
        };
        let code = self.catalog_tool.active_code.clone().unwrap_or_default();
        let slot = if index == 0 {
            SLOT_PART.to_string()
        } else {
            self.catalog_tool.right_slot.clone()
        };
        // 先把 pane 的借用收干净，再回到 self 上调方法（push_crop_rect 要 &mut self）
        let (rect, path, rotate, pinned) = {
            let pane = self.catalog_tool.pane_mut(index);
            if pane.crop_drag.is_some() {
                (pane.end_crop(), pane.path.clone(), pane.rotation, None)
            } else {
                let click = pane.end_pan();
                let pinned = if click && pane.has_image() {
                    Some(pane.toggle_pin())
                } else {
                    None
                };
                (None, pane.path.clone(), pane.rotation, pinned)
            }
        };
        if let Some(rect) = rect {
            if let Some(path) = path {
                let label = if code.is_empty() {
                    slot.clone()
                } else {
                    format!("{code} · {slot}")
                };
                self.push_crop_rect(
                    rect,
                    CropSource {
                        path,
                        label,
                        slot,
                        pane: index,
                        rotate,
                    },
                    cx,
                );
            }
        } else if let Some(pinned) = pinned {
            self.set_status(if pinned {
                "已钉住十字（按住拖动 = 移动图片）"
            } else {
                "已松开十字"
            });
            cx.notify();
        } else {
            cx.notify();
        }
    }

    /// 打开「PDF 取图」窗口：手册翻到这个编号的页次，在上面框图直接挂上。
    ///
    /// 为什么单开窗口：手册是 A4 竖版扫描件，塞进目录那两栏（各 500 px 宽）
    /// 要缩到 40% 以下才放得下，小字根本看不清，更别说对着一根细线拖框。
    /// 窗口里挂完图，这里（目录）会自动重读，不用手动刷新。
    pub fn open_pdf_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(code) = self.catalog_tool.active_code.clone() else {
            self.set_status("先在左边选一个编号，再从 PDF 取图");
            cx.notify();
            return;
        };
        let entry = self.catalog.get(&code).cloned();
        let (page_no, name) = match entry {
            Some(entry) => (entry.page, entry.name.clone()),
            None => (0, code.clone()),
        };

        // 手册一般就一份：上次打开的那份还在就直接用，省一步选文件
        let mut prefs = carre_core::pdf::PdfPrefs::load();
        let path = match prefs.last_existing() {
            Some(path) => path,
            None => {
                let Some(picked) = rfd::FileDialog::new()
                    .set_title("选一份标准手册 PDF（只需要选一次，之后会记住）")
                    .add_filter("PDF", &["pdf"])
                    .pick_file()
                else {
                    return;
                };
                prefs.remember(&picked);
                let _ = prefs.save();
                picked
            }
        };

        // 窗口摆在屏幕中间，比主窗口大一圈：手册页要整个看得见
        let display = window.display(cx).map(|display| display.bounds());
        let (w, h) = display
            .map(|bounds| {
                (
                    (f32::from(bounds.size.width) * 0.74).min(1320.0),
                    (f32::from(bounds.size.height) * 0.88).min(1020.0),
                )
            })
            .unwrap_or((1200.0, 900.0));
        let origin = display
            .map(|bounds| {
                let left = f32::from(bounds.origin.x) + (f32::from(bounds.size.width) - w) / 2.0;
                let top = f32::from(bounds.origin.y) + (f32::from(bounds.size.height) - h) / 2.0;
                (left.max(0.0), top.max(0.0))
            })
            .unwrap_or((120.0, 80.0));

        let main = cx.entity().downgrade();
        let title = format!("PDF 取图 · {code}");
        let window_code = code.clone();
        let options = gpui::WindowOptions {
            window_bounds: Some(gpui::WindowBounds::Windowed(gpui::Bounds::new(
                gpui::point(px(origin.0), px(origin.1)),
                gpui::size(px(w), px(h)),
            ))),
            titlebar: Some(gpui::TitlebarOptions {
                title: Some(title.into()),
                appears_transparent: false,
                traffic_light_position: None,
            }),
            window_min_size: Some(gpui::size(px(760.), px(520.))),
            ..Default::default()
        };
        let opened = cx.open_window(options, move |_window, cx| {
            cx.new(move |cx| {
                crate::pdf_window::PdfWindow::new(
                    window_code,
                    name,
                    page_no,
                    path,
                    prefs,
                    Some(main),
                    cx,
                )
            })
        });
        match opened {
            Ok(handle) => {
                // 记下 PDF 窗口句柄：之后切编号时喊它跟着翻页
                self.pdf_handle = Some(handle);
                self.set_status(
                    "PDF 取图：翻到页次那一页，拖出区域后右侧「生成并挂图」（切编号会跟着跳页）",
                );
            }
            Err(err) => self.set_status(format!("开不了 PDF 窗口：{err}")),
        }
        cx.notify();
    }

    /// PDF 窗口挂完图之后：重读规格、让同页组员共用这套图、把目录刷新一遍。
    pub fn after_pdf_attach(&mut self, code: &str, slots: &[String], cx: &mut Context<Self>) {
        for slot in slots {
            self.catalog.set_group_share(code, slot);
        }
        if let Err(err) = self.catalog.save_groups() {
            self.set_status(format!("组共用来源没写进 page_groups.json：{err}"));
        }
        self.reload_specs();
        self.rebuild_row_items();
        self.catalog_tool.coverage_cache = None;
        if self.catalog_tool.active_code.as_deref() == Some(code) {
            // 文件名跟上次一样（重裁会原地覆盖）：先清掉，逼着从盘上重读
            self.catalog_tool.left.clear();
            self.catalog_tool.right.clear();
            self.catalog_select(code, cx);
        }
        cx.notify();
    }
}
