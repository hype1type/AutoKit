//! `CarreApp` 里「input」这一块（从 editor.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl Editor {
    /// 处理一个按键；返回是否消费。
    ///
    /// **不再插入可打印字符**：那个活儿交给平台输入处理器（见文件头），
    /// 这里只认「动作键」。`ch` 参数保留是为了兼容调用方，实际不再使用。
    pub fn handle_key(&mut self, key: &str, _ch: Option<&str>, ctrl: bool, shift: bool) -> bool {
        if self.readonly {
            return false;
        }
        match key {
            "backspace" => self.backspace(),
            "delete" => self.delete_forward(),
            "left" => self.move_h(-1, shift),
            "right" => self.move_h(1, shift),
            "up" => self.move_v(-1, shift),
            "down" => self.move_v(1, shift),
            "home" => self.move_home(shift),
            "end" => self.move_end(shift),
            "enter" => {
                if self.multiline {
                    self.insert_text("\n");
                } else {
                    return false;
                }
            }
            "tab" => {
                if self.multiline {
                    self.insert_text("  ");
                } else {
                    return false;
                }
            }
            _ => {
                let _ = ctrl;
                return false;
            }
        }
        true
    }

    /// 把窗口坐标换算成字节光标位置（点击定位用）。
    pub fn index_for_point(&self, position: Point<Pixels>, window: &mut Window) -> usize {
        let bounds = self.bounds.get();
        let gutter = if self.gutter { GUTTER_W } else { 0.0 };
        let avail = (f32::from(bounds.size.width) - gutter - PAD_X * 2.0).max(1.0);
        let lines: Vec<&str> = self.text.split('\n').collect();
        let line = if self.multiline {
            let local_y =
                f32::from(position.y) - f32::from(bounds.origin.y) - PAD_Y + self.scroll_y;
            let line = (local_y / self.line_height).floor().max(0.0) as usize;
            line.min(lines.len().saturating_sub(1))
        } else {
            0
        };
        let local_x = f32::from(position.x) - f32::from(bounds.origin.x) - gutter - PAD_X;
        if local_x <= 0.0 {
            return self.line_starts()[line];
        }
        let line_text = lines[line];
        let shaped = window.text_system().shape_line(
            SharedString::from(line_text.to_string()),
            px(self.font_size),
            &[self.run(line_text.len())],
            None,
        );
        let dx = align_offset(self.align, avail, f32::from(shaped.width));
        let index = shaped.closest_index_for_x(px(local_x - dx));
        self.line_starts()[line] + index.min(line_text.len())
    }
}
