//! 配色与字体常量。
//!
//! 浅色主题：侧边栏深灰蓝、内容区浅灰白、卡片按状态着色。

use std::sync::atomic::{AtomicBool, Ordering};

use gpui::{rgb, Hsla};

static DARK: AtomicBool = AtomicBool::new(false);

/// 切到 / 切回深色（设置面板调用，启动时按 config 套一次）。
pub fn set_dark(on: bool) {
    DARK.store(on, Ordering::Relaxed);
}

pub fn is_dark() -> bool {
    DARK.load(Ordering::Relaxed)
}

/// 取颜色：深色模式下按下面那张对照表换成深色值。
pub fn c(hex: u32) -> Hsla {
    rgb(if is_dark() { dark_of(hex) } else { hex }).into()
}

/// 浅色 → 深色对照表。
///
/// 不是简单反色：反色会把品牌蓝变成橙色、把警告黄变成蓝色，认不出来。
/// 所以主色逐一手工挑（蓝要更亮才压得住深底，卡片底色改成低饱和的暗色），
/// 表里没有的就退回「亮度翻转」。
///
/// 用「表」而不是 `match`：好几个常量取值相同（`TEXT` 与 `ACTIVE_CARET`、
/// `ACCENT` 与 `SIDEBAR_ACTIVE_BG` …），写成 `match` 分支会被判成
/// unreachable pattern。表是顺序查找，先出现的先生效。
const DARK_MAP: &[(u32, u32)] = &[
    // 外壳
    (BG, 0x14161a),
    (PANEL, 0x1e2126),
    (BORDER, 0x3a4048),
    (TEXT, 0xe6e9ef),
    (ACTIVE_CARET, 0xe6e9ef),
    (MUTED, 0x9aa3b2),
    (ACCENT, 0x7f9be0),
    (ACCENT_SOFT, 0x2a3550),
    (SELECTION_BG, 0x33528c),
    // 侧边栏（中性灰，跟外壳一色；深色下只是明度换一档）
    (SIDEBAR_BG, 0x1c1f24),
    (SIDEBAR_FG, 0xd3d9e2),
    (SIDEBAR_ACTIVE_BG, 0x2b3038),
    (SIDEBAR_ACTIVE_FG, 0xe6e9ef),
    (SIDEBAR_SEP, 0x2a2f37),
    (SIDEBAR_HOVER, 0x252a31),
    (SIDEBAR_MUTED, 0x8b93a1),
    // 卡片状态色
    (CARD_BORDER_NORMAL, 0x4a5058),
    (CARD_BORDER_DUP, 0xef6b68),
    (CARD_BORDER_WARN, 0xf2b544),
    (CARD_BORDER_ERROR, 0xe05a70),
    (CARD_BORDER_BATCH_MARKED, 0x5cb85c),
    (CARD_BORDER_HISTORY_MARKED, 0x7f9c7f),
    (CARD_TITLE_DUP, 0xff7b72),
    (CARD_TITLE_WARN, 0xf0b55b),
    (CARD_FOCUS_BORDER, 0x5aa9ff),
    (CARD_BG_NORMAL, 0x1e2126),
    (CARD_BG_DUP, 0x33201f),
    (CARD_BG_WARN, 0x332c1c),
    (CARD_BG_ERROR, 0x33201f),
    (CARD_BG_BATCH_MARKED, 0x1e2c1f),
    (CARD_BG_HISTORY_MARKED, 0x222722),
    (SPEC_OK, 0x6cc070),
    (SPEC_ATTENTION, 0xb98ce0),
    // 代码里零散用到的几个（列表悬停、侧栏悬停、状态栏小字）
    (ROW_HOVER, 0x2a2e36),
    (ACCENT_DEEP, 0x35406a),
    (0x9aa1ad, 0x8d95a3),
    (0x9aa3b2, 0x8d95a3),
    (0xffffff, 0xffffff),
    (0x000000, 0x000000),
    // ---- 底色类：深色下压到「比 PANEL 稍亮/稍暗」的一档 ----
    (TOOLBAR_BG, 0x24282f),
    (SHEET_BG, 0x1a1d22),
    // ---- 文字类：**必须变亮** ----------------------------------------
    // 兜底的亮度翻转对「浅底深字」是对的，对「深字」却会把它翻得更黑，
    // 深色主题下就成了深灰配深灰（原来「看不清」的原因）。文字色一律显式给值。
    (SEP_TEXT, 0x848c99),
    (HINT_TEXT, 0x8b93a1),
    (BADGE_MUTED, 0x9fbf9f),
    (GUIDE, 0x4fd1c5),
    (MAG_BG, 0xffffff),
    (MAG_BORDER, 0x212121),
];

fn dark_of(hex: u32) -> u32 {
    for &(light, dark) in DARK_MAP {
        if light == hex {
            return dark;
        }
    }
    flip_lightness(hex)
}

/// 兜底：把亮度翻过来（保留色相、稍微降一点饱和），并夹在可读区间。
fn flip_lightness(hex: u32) -> u32 {
    let r = ((hex >> 16) & 0xff) as f32 / 255.0;
    let g = ((hex >> 8) & 0xff) as f32 / 255.0;
    let b = (hex & 0xff) as f32 / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    let d = max - min;
    if d < 0.004 {
        // 灰的：直接翻转明度
        let v = ((1.0 - l).clamp(0.10, 0.92) * 255.0).round() as u32;
        return (v << 16) | (v << 8) | v;
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs());
    let h = if (max - r).abs() < 1e-6 {
        ((g - b) / d).rem_euclid(6.0)
    } else if (max - g).abs() < 1e-6 {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    } * 60.0;
    hsl_to_rgb(h, (s * 0.85).min(1.0), (1.0 - l).clamp(0.12, 0.90))
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> u32 {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = h / 60.0;
    let x = c * (1.0 - (hp.rem_euclid(2.0) - 1.0).abs());
    let (r1, g1, b1) = match hp as i32 % 6 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    let to = |v: f32| ((v + m).clamp(0.0, 1.0) * 255.0).round() as u32;
    (to(r1) << 16) | (to(g1) << 8) | to(b1)
}

// 外壳
pub const BG: u32 = 0xf5f6f8;
pub const PANEL: u32 = 0xffffff;
pub const BORDER: u32 = 0xd9dee5;
pub const TEXT: u32 = 0x1f2430;
pub const ACTIVE_CARET: u32 = 0x1f2430;
pub const MUTED: u32 = 0x6b7280;
pub const ACCENT: u32 = 0x4a69bd;
/// 强调色的深一档（主按钮悬停）
pub const ACCENT_DEEP: u32 = 0x3b58a5;
pub const ACCENT_SOFT: u32 = 0xe8edf9;
/// 文本选区底色。
///
/// 以前直接拿 `ACCENT_SOFT` 当选区：那个色是给「悬停 / 选中行」用的浅底
/// （`0xe8edf9` 压在白底上几乎看不出边界），框选一段文字像没选中。选区要
/// 明显压过底色，又不能把深色正文盖住 —— 取一档饱和度更高的浅蓝。
pub const SELECTION_BG: u32 = 0xb9d1f2;
/// 工具栏 / 图面这类「浅一档的底」
pub const TOOLBAR_BG: u32 = 0xfafbfc;
/// 比工具栏再浅半档的底（解析结果区）
pub const SHEET_BG: u32 = 0xfbfcfd;
/// 列表行悬停
pub const ROW_HOVER: u32 = 0xeef2f8;
/// 元信息之间的分隔符「|」
pub const SEP_TEXT: u32 = 0xc4cad4;
/// 空槽位里的第二行提示（比 MUTED 更淡）
pub const HINT_TEXT: u32 = 0xaab1bd;
/// 徽章上的弱化文字（历史已录入）
pub const BADGE_MUTED: u32 = 0x5f7f5f;
/// 钉住的导引线（青绿）
pub const GUIDE: u32 = 0x00897b;
/// 放大镜的底与描边（永远是白底深框，深浅主题都不变）
pub const MAG_BG: u32 = 0xffffff;
pub const MAG_BORDER: u32 = 0x212121;

/// 压在强调色 / 危险色 / 彩色组标上的字。
///
/// **取值一律走 `fixed()`，不要走 `c()`**：`c()` 是按 hex 值查 `DARK_MAP` 的，
/// 而这个值和 `PANEL`（同为 `0xffffff`）撞了 —— 表里 `PANEL` 排在前面，
/// 于是深色主题下白字被换成 `PANEL` 的深灰 `0x1e2126`，压在蓝底主按钮上
/// 几乎看不见（品牌块的「CarRe」也是这样消失的）。
/// 语义不同的颜色共用同一个数值时，查表就会串味，这类颜色只能走固定值。
pub const TEXT_ON_ACCENT: u32 = 0xffffff;

/// 取一个**不随主题翻转**的固定色。
///
/// 用在「底本身就是彩色，字不需要跟着主题变」的地方（彩色块上的白字）。
pub fn fixed(hex: u32) -> Hsla {
    rgb(hex).into()
}

/// 按当前主题在「深色值 / 浅色值」里二选一，**不再查 `DARK_MAP`**。
///
/// 传给它的两个值本身就是「某个主题下的最终值」，再过一遍 `c()` 会被
/// `dark_of` 查表：表里按**浅色值**建索引，深色值（如 `ACCENT_FILL_DARK`
/// 的 `0x3f5da8`）查不到，就掉进兜底的 `flip_lightness` 被翻成另一个颜色
/// —— 深色主题下的主按钮因此不是设计稿那一档蓝。这类「已经定好的值」
/// 一律走这里，别走 `c()`。
pub fn themed(dark: u32, light: u32) -> Hsla {
    rgb(if is_dark() { dark } else { light }).into()
}

/// 实心强调块的**填充色**（主按钮 / 选中的 chip / 勾选框）。
///
/// 跟 `ACCENT` 分开：`ACCENT` 在深色下要提亮到 `0x7f9be0` 才够当**文字色**，
/// 但同一个亮蓝当**填充**时白字压上去只有 2.6:1（糊）。填充这边反过来压暗，
/// 让白字保住 4.5:1。这两个用途必须两个值。
///
/// 注意不能写成「常量 + DARK_MAP 一条」：浅色值跟 `ACCENT` 一模一样，
/// 查表时会先命中 `ACCENT` 那条，深色下还是拿到亮蓝。只能按主题直接取。
pub fn accent_fill() -> Hsla {
    themed(ACCENT_FILL_DARK, ACCENT)
}

/// 实心强调块在深色主题下的填充：比 `ACCENT` 的深色值暗一档，
/// 白字压上去才有 4.5:1（亮蓝 `0x7f9be0` 只有 2.6:1）。
pub const ACCENT_FILL_DARK: u32 = 0x3f5da8;

/// 侧栏「当前项」的底色：**中性灰，不用品牌蓝**（整条侧栏跟外壳一个色系）。
///
/// 以前这里是 `ACCENT` 的蓝（还和 `ACCENT` 撞了同一个数值，深色下查表串味），
/// 侧栏整条蓝跟内容区两个调子；现在跟 `PANEL` / `BORDER` 同一套灰阶，
/// 「当前项」靠「底色 + 加粗 + 左侧指示条」区分，不靠颜色。
pub fn sidebar_active() -> Hsla {
    themed(SIDEBAR_ACTIVE_DARK, SIDEBAR_ACTIVE_BG)
}

/// 侧栏选中项在深色主题下的底色（比面板亮一档的灰）。
pub const SIDEBAR_ACTIVE_DARK: u32 = 0x2b3038;

/// 模态遮罩：盖在下面那一层上的半透明黑。`alpha` 取 0~1。
pub fn scrim(alpha: f32) -> Hsla {
    c(0x000000).opacity(alpha)
}

/// 裁剪框的组色（≥2 组一眼分得开；1 组也不跟其它标记撞色）
pub const CROP_GROUPS: [u32; 6] = [0xd84315, 0x1565c0, 0x2e7d32, 0x6a1b9a, 0xb8860b, 0x00838f];

/// 危险动作（移除 / 覆盖）的按钮色：跟普通「确认」的蓝拉开距离
pub const DANGER: u32 = 0xd93b30;
pub const DANGER_DEEP: u32 = 0xb32b22;

/// 组号（从 1 开始）→ 该组的颜色。
pub fn crop_color(group: usize) -> u32 {
    CROP_GROUPS[(group.saturating_sub(1)) % CROP_GROUPS.len()]
}

// 侧边栏：与外壳同一套中性灰（面板白 / 边框灰 / 正文灰），**不含品牌蓝**。
// 深浅主题只是明度换档，色相始终是灰的（`sidebar_palette_is_neutral` 有断言）。
pub const SIDEBAR_BG: u32 = 0xfdfdfe;
/// 侧栏条目文字（比正文稍柔一档）
pub const SIDEBAR_FG: u32 = 0x333a47;
/// 当前项底色：比面板暗半档的灰
pub const SIDEBAR_ACTIVE_BG: u32 = 0xe8ebf0;
/// 侧栏里的「实心」元素：当前项文字、左侧指示条、品牌小方块底
pub const SIDEBAR_ACTIVE_FG: u32 = 0x2b2f34;
pub const SIDEBAR_SEP: u32 = 0xe3e7ec;
/// 侧栏项悬停底色（比选中态淡一档，不然分不清「指着」和「当前」）
pub const SIDEBAR_HOVER: u32 = 0xf1f3f7;
/// 侧栏里的弱化文字（副标题、快捷键提示、计数）
pub const SIDEBAR_MUTED: u32 = 0x69707d;

// 卡片状态色
pub const CARD_BORDER_NORMAL: u32 = 0xc0c0c0;
pub const CARD_BORDER_DUP: u32 = 0xe53935;
pub const CARD_BORDER_WARN: u32 = 0xef9a00;
pub const CARD_BORDER_ERROR: u32 = 0xb00020;
pub const CARD_BORDER_BATCH_MARKED: u32 = 0x2e7d32;
pub const CARD_BORDER_HISTORY_MARKED: u32 = 0x7a9a7a;

// ---- 卡片标题色（重复暗红、告警琥珀）----
pub const CARD_TITLE_DUP: u32 = 0xc62828;
pub const CARD_TITLE_WARN: u32 = 0xb26a00;
pub const CARD_FOCUS_BORDER: u32 = 0x1976d2;

pub const CARD_BG_NORMAL: u32 = 0xffffff;
pub const CARD_BG_DUP: u32 = 0xfff5f5;
pub const CARD_BG_WARN: u32 = 0xfffbf0;
pub const CARD_BG_ERROR: u32 = 0xfdf2f2;
/// 本批已录入（亮绿）
pub const CARD_BG_BATCH_MARKED: u32 = 0xe8f5e9;
/// 历史已录入（暗绿）
pub const CARD_BG_HISTORY_MARKED: u32 = 0xf4f8f4;

// 规格核对专用配色（不是告警也不是错误）
pub const SPEC_OK: u32 = 0x2e7d32;
pub const SPEC_ATTENTION: u32 = 0x6a1b9a;

pub const FONT_UI: &str = "Microsoft YaHei UI";
pub const FONT_MONO: &str = "Consolas";

pub const LINE_HEIGHT: f32 = 20.0;
pub const CODE_FONT_SIZE: f32 = 13.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_palette_keeps_accent_blue() {
        // 深色模式不能把品牌蓝翻成橙色：对照表里要显式给一个更亮的蓝
        let d = dark_of(ACCENT);
        let r = (d >> 16) & 0xff;
        let b = d & 0xff;
        assert!(b > r, "深色下的强调色应该还是偏蓝：{d:06x}");
    }

    #[test]
    fn flip_lightness_inverts_grays() {
        // 近黑 → 近白，近白 → 近黑（夹在可读区间里）
        let dark = flip_lightness(0x101010);
        let light = flip_lightness(0xf0f0f0);
        assert!((dark >> 16) & 0xff > 0x80);
        assert!((light >> 16) & 0xff < 0x80);
    }

    #[test]
    fn hsl_roundtrip_stays_in_range() {
        for h in [0.0, 60.0, 120.0, 180.0, 240.0, 300.0] {
            let v = hsl_to_rgb(h, 0.6, 0.5);
            assert!(v <= 0xffffff);
        }
    }

    /// 相对亮度（WCAG 口径）。
    fn luminance(hex: u32) -> f32 {
        let channel = |v: u32| {
            let v = v as f32 / 255.0;
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel((hex >> 16) & 0xff)
            + 0.7152 * channel((hex >> 8) & 0xff)
            + 0.0722 * channel(hex & 0xff)
    }

    /// 对比度（越小越糊，正文至少要 4.5）。
    fn contrast(a: u32, b: u32) -> f32 {
        let (x, y) = (luminance(a), luminance(b));
        let (hi, lo) = if x > y { (x, y) } else { (y, x) };
        (hi + 0.05) / (lo + 0.05)
    }

    /// 深色主题下**文字色必须是亮的**。
    ///
    /// 以前这些颜色靠兜底的「亮度翻转」换算：浅底上的浅灰字（如 0xaab1bd）
    /// 翻过来变成深灰，正好压在深色底上 —— 用户说的「看不清」就是这一条。
    #[test]
    fn dark_text_colors_stay_readable() {
        let panel = dark_of(PANEL);
        for color in [TEXT, MUTED, SEP_TEXT, HINT_TEXT, BADGE_MUTED] {
            let dark = dark_of(color);
            let ratio = contrast(dark, panel);
            assert!(
                ratio >= 3.0,
                "深色主题下 {color:06x} → {dark:06x} 对底色 {panel:06x} 的对比度只有 {ratio:.2}"
            );
            assert!(
                luminance(dark) > luminance(panel),
                "{color:06x} 在深色主题下应当是浅色文字"
            );
        }
    }

    /// 选区底色必须**看得出边界**。
    ///
    /// 以前用的是 `ACCENT_SOFT`（悬停 / 当前行那种浅底），压在白底上对比度只有
    /// 1.08，选一段字几乎看不出来 —— 用户直接说「框选文字看不到选中背景」。
    #[test]
    fn selection_background_stands_out() {
        assert!(
            contrast(SELECTION_BG, PANEL) > contrast(ACCENT_SOFT, PANEL) + 0.15,
            "选区要比悬停底明显得多"
        );
        assert!(contrast(SELECTION_BG, PANEL) > 1.25, "选区与白底要分得开");
        // 深色主题：选区得比面板底色亮，不能糊成一片
        assert!(luminance(dark_of(SELECTION_BG)) > luminance(dark_of(PANEL)));
    }

    /// 实心色块上的字（主按钮 / 危险按钮 / 选中的 chip / 勾选框）要看得清。
    ///
    /// 深色主题把 `ACCENT` 提亮到 `0x7f9be0` 是为了让它当**文字色**时压在深底上
    /// 够亮；但同一个值当**填充色**时，白字压上去就糊了。这两件事得分开算。
    /// 实心色块上的字（主按钮 / 危险按钮 / 选中的 chip / 勾选框）要看得清。
    ///
    /// 这里踩过两个坑，都在这条测试里兜住：
    /// 1. 白字以前走 `c(0xffffff)`，按 hex 查表先命中 `PANEL`，深色下变成深灰 ——
    ///    现在走 `fixed()`，永远是白；
    /// 2. 深色下 `ACCENT` 要提亮才够当文字色，但同一个亮蓝当填充时白字只有
    ///    2.6:1 —— 填充另外压暗一档（`ACCENT_FILL_DARK`）。
    #[test]
    fn text_on_accent_fills_is_readable() {
        let white = TEXT_ON_ACCENT; // fixed：不随主题翻转
        for (name, light, dark) in [
            ("强调填充", ACCENT, ACCENT_FILL_DARK),
            ("危险按钮", DANGER, dark_of(DANGER)),
        ] {
            for (mode, fill) in [("浅色", light), ("深色", dark)] {
                let ratio = contrast(fill, white);
                assert!(
                    ratio >= 4.5,
                    "{mode}主题：{name} 填充 {fill:06x} 上的白字对比度只有 {ratio:.2}"
                );
            }
        }
    }

    /// 侧栏配色是**中性灰**：整条侧栏跟外壳一个色系，不掺品牌蓝。
    ///
    /// 以前侧栏是一整条深灰蓝 + 蓝色选中块，和内容区两个调子；现在统一到
    /// `PANEL` / `BORDER` 这套灰阶，「当前项」靠底色 + 加粗 + 左侧指示条区分。
    #[test]
    fn sidebar_palette_is_neutral() {
        /// 彩度（0 = 纯灰；蓝 / 橙这类有彩色的都在 0.1 以上）
        fn chroma(hex: u32) -> f32 {
            let ch = |shift: u32| ((hex >> shift) & 0xff) as f32 / 255.0;
            let (r, g, b) = (ch(16), ch(8), ch(0));
            r.max(g).max(b) - r.min(g).min(b)
        }
        for (name, light, dark) in [
            ("侧栏底", SIDEBAR_BG, dark_of(SIDEBAR_BG)),
            ("当前项底", SIDEBAR_ACTIVE_BG, SIDEBAR_ACTIVE_DARK),
            ("实心块", SIDEBAR_ACTIVE_FG, dark_of(SIDEBAR_ACTIVE_FG)),
            ("悬停底", SIDEBAR_HOVER, dark_of(SIDEBAR_HOVER)),
            ("分隔线", SIDEBAR_SEP, dark_of(SIDEBAR_SEP)),
        ] {
            for (mode, hex) in [("浅色", light), ("深色", dark)] {
                assert!(
                    chroma(hex) <= 0.06,
                    "{mode}主题：{name} {hex:06x} 还带颜色（彩度 {:.3}），侧栏应当是中性的",
                    chroma(hex)
                );
            }
        }
    }

    /// 侧栏里的字（条目 / 当前项 / 弱化 / 品牌方块上的字）在两种主题下都要够清楚。
    #[test]
    fn sidebar_text_is_readable() {
        for (name, text, bg) in [
            ("条目文字", SIDEBAR_FG, SIDEBAR_BG),
            ("当前项文字", SIDEBAR_ACTIVE_FG, SIDEBAR_ACTIVE_BG),
            ("弱化文字", SIDEBAR_MUTED, SIDEBAR_BG),
            ("品牌方块上的字", SIDEBAR_BG, SIDEBAR_ACTIVE_FG),
        ] {
            for (mode, ratio) in [
                ("浅色", contrast(text, bg)),
                ("深色", contrast(dark_of(text), dark_of(bg))),
            ] {
                assert!(ratio >= 4.5, "{mode}主题：{name} 对比度只有 {ratio:.2}");
            }
        }
    }

    /// `themed()` 给出的值**不再过 `DARK_MAP`**。
    ///
    /// 深色常量（如 `ACCENT_FILL_DARK`）不在那张以浅色值为键的表里，走 `c()`
    /// 会被兜底的亮度翻转改成另一个颜色 —— 深色主题下的主按钮就不是设计稿
    /// 那一档蓝了。这条测试把「按主题二选一」和「查表」两件事钉死。
    #[test]
    fn themed_does_not_remap() {
        set_dark(true);
        assert_eq!(accent_fill(), rgb(ACCENT_FILL_DARK).into());
        assert_eq!(sidebar_active(), rgb(SIDEBAR_ACTIVE_DARK).into());
        set_dark(false);
        assert_eq!(accent_fill(), rgb(ACCENT).into());
        assert_eq!(sidebar_active(), rgb(SIDEBAR_ACTIVE_BG).into());
    }

    #[test]
    fn crop_group_colors_cycle() {
        assert_eq!(crop_color(1), CROP_GROUPS[0]);
        assert_eq!(
            crop_color(CROP_GROUPS.len()),
            CROP_GROUPS[CROP_GROUPS.len() - 1]
        );
        assert_eq!(
            crop_color(CROP_GROUPS.len() + 1),
            CROP_GROUPS[0],
            "组号超了要循环"
        );
        assert_eq!(crop_color(0), CROP_GROUPS[0], "组号从 1 开始，0 也当第一组");
    }
}
