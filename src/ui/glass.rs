//! macOS 液态玻璃（Liquid Glass）视觉系统与动效组件原语。
//!
//! 设计原则：
//! - 深浅主题切换主要改变底层壁纸与背景光影，玻璃组件保持中性半透明质感；
//! - 同心圆角嵌套（外框 22pt -> Bento 卡片 18pt -> 内嵌列表行 12pt -> 徽标胶囊 999pt）；
//! - 顶部高光渐变描边（border_gradient）模拟玻璃边缘折射；
//! - 全链路使用 Rune 物理弹簧（motion::SNAPPY / DEFAULT / CALM）。

use crate::ui::state::AppState;
use rune::tok::motion;
use rune::{Color, Cursor, El, TextStyle, Transition, col, el, row, text};
use rune_kit::{Kit, RollingText};

pub const ACCENT_PRESETS: [(&str, Color); 5] = [
    ("落日橘", Color { r: 1.0, g: 0.42, b: 0.10, a: 1.0 }),     // #FF6B1A (SEDELA)
    ("电光蓝", Color { r: 0.29, g: 0.49, b: 1.0, a: 1.0 }),      // #4A7CFF (RETRADE)
    ("翡翠绿", Color { r: 0.06, g: 0.73, b: 0.51, a: 1.0 }),     // #10B981
    ("紫罗兰", Color { r: 0.55, g: 0.36, b: 0.96, a: 1.0 }),     // #8B5CF6
    ("玫瑰粉", Color { r: 0.96, g: 0.25, b: 0.37, a: 1.0 }),     // #F43F5E
];

#[derive(Clone, Copy)]
pub struct GlassTheme {
    pub dark: bool,
    pub blur: f32,
    pub accent: Color,
    pub accent_soft: Color,
    pub surface_card: Color,
    pub surface_row: Color,
    pub surface_row_hover: Color,
    pub surface_pill: Color,
    pub rim_top: Color,
    pub rim_bottom: Color,
    pub rim_subtle: Color,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub shadow_card: Color,
    pub shadow_glow: Color,
    pub danger: Color,
    pub warning: Color,
    pub success: Color,
}

impl GlassTheme {
    pub fn from_state(s: &AppState, dark: bool) -> Self {
        let accent = ACCENT_PRESETS
            .get(s.config.accent_index)
            .map(|(_, c)| *c)
            .unwrap_or(ACCENT_PRESETS[0].1);
        let blur = s.config.glass_blur.clamp(0.0, 36.0);
        let op = s.config.glass_opacity.clamp(0.04, 0.36);

        // 组件本身保持中性玻璃质感（浅色模式下只轻微提高白雾透光以保证对比度）
        let (card_a, row_a, pill_a, rim_t, rim_b) = if dark {
            (
                op,
                (op * 0.85).clamp(0.04, 0.28),
                (op * 1.15).clamp(0.08, 0.34),
                0.28,
                0.09,
            )
        } else {
            (
                (op * 1.7 + 0.22).clamp(0.28, 0.62),
                (op * 1.3 + 0.18).clamp(0.22, 0.54),
                (op * 1.5 + 0.26).clamp(0.32, 0.68),
                0.78,
                0.32,
            )
        };

        let white = Color::WHITE;
        let ink = if dark {
            Color::WHITE
        } else {
            Color { r: 0.08, g: 0.10, b: 0.14, a: 1.0 }
        };

        Self {
            dark,
            blur,
            accent,
            accent_soft: accent.alpha(if dark { 0.24 } else { 0.18 }),
            surface_card: white.alpha(card_a),
            surface_row: white.alpha(row_a),
            surface_row_hover: white.alpha((row_a + if dark { 0.07 } else { 0.14 }).min(0.75)),
            surface_pill: white.alpha(pill_a),
            rim_top: white.alpha(rim_t),
            rim_bottom: white.alpha(rim_b),
            rim_subtle: white.alpha(if dark { 0.14 } else { 0.45 }),
            text_primary: ink,
            text_secondary: ink.alpha(if dark { 0.72 } else { 0.68 }),
            text_muted: ink.alpha(if dark { 0.50 } else { 0.48 }),
            shadow_card: Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: if dark { 0.28 } else { 0.09 },
            },
            shadow_glow: accent.alpha(if dark { 0.36 } else { 0.28 }),
            danger: Color { r: 0.96, g: 0.34, b: 0.34, a: 1.0 },
            warning: Color { r: 0.98, g: 0.72, b: 0.22, a: 1.0 },
            success: Color { r: 0.20, g: 0.82, b: 0.52, a: 1.0 },
        }
    }
}

/// 液态玻璃主卡片（带实时背景模糊 + 顶部高光渐变描边 + 柔和环境投影 + 入场弹性动效）
pub fn glass_card(g: &GlassTheme) -> El {
    col()
        .radius(18.0)
        .backdrop_blur(g.blur)
        .fill(g.surface_card)
        .border_gradient(1.0, g.rim_top, g.rim_bottom)
        .shadow(8.0, 24.0, g.shadow_card)
        .padding(14.0)
        .gap(10.0)
        .min_h(0.0)
        .motion(motion::DEFAULT)
        .transition(Transition::scale(0.97))
}

/// 液态玻璃内嵌列表行（同心圆角 12pt，带 1px 玻璃细边、弹性悬停与按压反馈）
pub fn glass_row(g: &GlassTheme, selected: bool) -> El {
    let fill = if selected { g.accent_soft } else { g.surface_row };
    let border_top = if selected { g.accent.alpha(0.65) } else { g.rim_subtle };
    let border_bot = if selected { g.accent.alpha(0.25) } else { g.rim_bottom };
    row()
        .w_full()
        .radius(12.0)
        .fill(fill)
        .hover(g.surface_row_hover)
        .press(g.accent.alpha(0.22))
        .border_gradient(1.0, border_top, border_bot)
        .motion(motion::SNAPPY)
        .transition(Transition::opacity())
}

/// 液态玻璃胶囊按钮/标签（SEDELA 风格：选中态高饱和强调色 + 光晕，未选中态磨砂玻璃 + 按压反馈）
pub fn glass_pill(g: &GlassTheme, active: bool) -> El {
    let mut e = row()
        .center()
        .px(14.0)
        .h(34.0)
        .radius(17.0)
        .cursor(Cursor::Pointer)
        .motion(motion::SNAPPY);
    if active {
        e = e
            .fill(g.accent)
            .hover(g.accent.alpha(0.88))
            .press(g.accent.alpha(0.72))
            .border_gradient(1.0, Color::WHITE.alpha(0.45), g.accent.alpha(0.3))
            .shadow(4.0, 14.0, g.shadow_glow);
    } else {
        e = e
            .fill(g.surface_pill)
            .hover(g.surface_row_hover)
            .press(g.accent.alpha(0.22))
            .border_gradient(1.0, g.rim_top, g.rim_bottom);
    }
    e
}

/// 液态玻璃圆角方形/圆形图标按钮（工具栏与卡片右上角 ↗ 操作）
pub fn glass_squircle(g: &GlassTheme, size: f32) -> El {
    row()
        .size(size, size)
        .center()
        .radius(size * 0.36)
        .fill(g.surface_pill)
        .hover(g.surface_row_hover)
        .press(g.accent.alpha(0.24))
        .border_gradient(1.0, g.rim_top, g.rim_bottom)
        .cursor(Cursor::Pointer)
        .motion(motion::SNAPPY)
}

/// 液态玻璃状态胶囊徽标
pub fn glass_badge(g: &GlassTheme, label: &str, color: Option<Color>) -> El {
    let fg = color.unwrap_or(g.text_secondary);
    let bg = color.map(|c| c.alpha(0.18)).unwrap_or(g.surface_pill);
    row()
        .px(10.0)
        .h(24.0)
        .center()
        .radius(12.0)
        .fill(bg)
        .border(1.0, color.map(|c| c.alpha(0.35)).unwrap_or(g.rim_subtle))
        .child(
            text(label)
                .font(TextStyle::new(11.0, 500.0))
                .color(fg),
        )
}

/// SEDELA 风格玻璃 KPI 卡片（带右上角圆形 ↗ 快捷跳转按钮、大号等宽数字与双指标底栏）
#[allow(clippy::too_many_arguments)]
pub fn kpi_card(
    g: &GlassTheme,
    k: &Kit,
    key: &str,
    icon_glyph: &str,
    title: &str,
    big_value: &str,
    sub_left_label: &str,
    sub_left_val: &str,
    sub_right_label: &str,
    sub_right_val: &str,
    on_action: fn(&mut AppState),
) -> El {
    let header = row()
        .w_full()
        .center_y()
        .justify_between()
        .child(
            row()
                .center_y()
                .gap(10.0)
                .child(
                    glass_squircle(g, 34.0)
                        .fill(g.accent_soft)
                        .border(1.0, g.accent.alpha(0.45))
                        .child(
                            text(icon_glyph)
                                .font(TextStyle::new(14.0, 600.0))
                                .color(g.accent),
                        ),
                )
                .child(
                    text(title)
                        .font(TextStyle::new(13.0, 500.0))
                        .color(g.text_secondary),
                ),
        )
        .child(
            glass_squircle(g, 30.0)
                .key(format!("{key}-go"))
                .radius(15.0)
                .on_press(on_action)
                .child(
                    text("↗")
                        .font(TextStyle::new(13.0, 600.0))
                        .color(g.text_primary),
                ),
        );

    let footer = row()
        .w_full()
        .justify_between()
        .pt(6.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], g.rim_subtle)
        .child(
            col()
                .gap(2.0)
                .child(text(sub_left_label).font(TextStyle::new(11.0, 400.0)).color(g.text_muted))
                .child(text(sub_left_val).font(TextStyle::new(12.0, 500.0)).color(g.text_primary)),
        )
        .child(
            col()
                .gap(2.0)
                .child(text(sub_right_label).font(TextStyle::new(11.0, 400.0)).color(g.text_muted))
                .child(text(sub_right_val).font(TextStyle::new(12.0, 500.0)).color(g.accent)),
        );

    glass_card(g)
        .key(key)
        .grow(1.0)
        .gap(10.0)
        .hover(g.surface_row_hover)
        .child(header)
        .child(
            RollingText::new(format!("{key}-val"), big_value)
                .font(TextStyle::new(28.0, 600.0).features("'tnum' 1"))
                .color(g.text_primary)
                .build(k),
        )
        .child(footer)
}

/// 实时音频律动条（播放时随节拍弹性跳动，暂停时柔和归位）
pub fn eq_bars(g: &GlassTheme, playing: bool, phase: f64) -> El {
    let mut r = row().key("eq-bars").center_y().gap(3.0).h(16.0);
    for i in 0..4usize {
        let h = if playing {
            let v = ((phase * 5.2 + i as f64 * 1.35).sin() * 0.5 + 0.5) as f32;
            4.0 + v * 12.0
        } else {
            4.0
        };
        r = r.child(
            el().key(format!("eq-bar-{i}"))
                .w(3.0)
                .h(h)
                .radius(1.5)
                .fill(if playing { g.accent } else { g.text_muted })
                .motion(motion::SNAPPY),
        );
    }
    r
}
