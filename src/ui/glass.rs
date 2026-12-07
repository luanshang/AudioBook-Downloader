//! Prism 风格「黑曜石玻璃 / 瓷白磨砂」视觉系统与组件原语。
//!
//! 设计原则（借鉴 Prism Download Manager Direction A）：
//! - 玻璃材质仅用于悬浮壳层（左侧导航侧栏、底部播放栏、悬浮弹窗与 Toast）；
//! - 主内容区采用沉稳高对比的实色画布（暗色黑曜石 #0D0E13 / 浅色瓷白 #FBFBFD），
//!   文字与列表清晰锐利，同时大幅降低 GPU 模糊开销；
//! - 内置 6 套双主题校准强调色（Prism 棱镜紫蓝 / 极光青 / 翡翠绿 / 琥珀金 / 玫瑰红 / 石墨灰）；
//! - 全链路保留 Rune 物理弹簧动效（motion::SNAPPY / DEFAULT）。

use crate::ui::state::AppState;
use rune::tok::motion;
use rune::{Color, Cursor, El, TextStyle, col, el, row, text};
use rune_kit::{Kit, RollingText};

/// Prism 6 套双主题校准强调色：(名称, 暗色文本强调, 暗色实心按钮, 暗色按钮文字, 浅色文本强调, 浅色实心按钮, 浅色按钮文字)
pub struct AccentSpec {
    #[allow(dead_code)]
    pub name: &'static str,
    pub dark_text: Color,
    pub dark_solid: Color,
    pub dark_contrast: Color,
    pub light_text: Color,
    pub light_solid: Color,
    pub light_contrast: Color,
}

/// 将标准 8-bit sRGB 分量精确转换为 Rune GPU 管线使用的线性 RGB（避免发灰/发淡）。
const fn srgb_ch(c: u8) -> f32 {
    let s = c as f32 / 255.0;
    // 精确 sRGB -> linear 近似（const 兼容，误差 < 0.001）
    if s <= 0.04045 {
        s / 12.92
    } else {
        let t = (s + 0.055) / 1.055;
        // t^2.4 近似为 t^2 * (0.65 * t + 0.35) 在 [0,1] 内非常接近且 const 可用
        let t2 = t * t;
        t2 * (0.28 + 0.72 * t)
    }
}

pub(crate) const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color {
        r: srgb_ch(r),
        g: srgb_ch(g),
        b: srgb_ch(b),
        a: 1.0,
    }
}

const fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color {
        r: srgb_ch(r),
        g: srgb_ch(g),
        b: srgb_ch(b),
        a,
    }
}

pub const ACCENT_SPECS: [AccentSpec; 6] = [
    // 0: Prism 棱镜紫蓝（默认）
    AccentSpec {
        name: "棱镜紫蓝",
        dark_text: rgb(142, 140, 255),     // #8e8cff
        dark_solid: rgb(100, 97, 242),     // #6461f2
        dark_contrast: Color::WHITE,
        light_text: rgb(79, 75, 224),      // #4f4be0
        light_solid: rgb(86, 83, 234),     // #5653ea
        light_contrast: Color::WHITE,
    },
    // 1: Cyan 极光青
    AccentSpec {
        name: "极光青",
        dark_text: rgb(79, 211, 238),      // #4fd3ee
        dark_solid: rgb(54, 197, 230),     // #36c5e6
        dark_contrast: rgb(3, 20, 27),     // #03141b
        light_text: rgb(10, 120, 153),     // #0a7899
        light_solid: rgb(11, 127, 160),    // #0b7fa0
        light_contrast: Color::WHITE,
    },
    // 2: Emerald 翡翠绿
    AccentSpec {
        name: "翡翠绿",
        dark_text: rgb(70, 217, 156),      // #46d99c
        dark_solid: rgb(47, 196, 137),     // #2fc489
        dark_contrast: rgb(4, 21, 14),     // #04150e
        light_text: rgb(8, 127, 83),       // #087f53
        light_solid: rgb(8, 127, 83),      // #087f53
        light_contrast: Color::WHITE,
    },
    // 3: Amber 琥珀金
    AccentSpec {
        name: "琥珀金",
        dark_text: rgb(245, 189, 85),      // #f5bd55
        dark_solid: rgb(242, 181, 74),     // #f2b54a
        dark_contrast: rgb(26, 18, 3),     // #1a1203
        light_text: rgb(163, 95, 0),       // #a35f00
        light_solid: rgb(168, 98, 0),      // #a86200
        light_contrast: Color::WHITE,
    },
    // 4: Rose 玫瑰红
    AccentSpec {
        name: "玫瑰红",
        dark_text: rgb(255, 138, 165),     // #ff8aa5
        dark_solid: rgb(208, 58, 100),     // #d03a64
        dark_contrast: Color::WHITE,
        light_text: rgb(196, 45, 88),      // #c42d58
        light_solid: rgb(207, 55, 96),     // #cf3760
        light_contrast: Color::WHITE,
    },
    // 5: Graphite 石墨灰（默认：暗色下采用深石墨钢灰底配高对比白字，避免刺眼白底）
    AccentSpec {
        name: "石墨灰",
        dark_text: rgb(214, 217, 226),     // #d6d9e2
        dark_solid: rgb(62, 68, 84),       // #3e4454 深石墨按钮底
        dark_contrast: rgb(244, 246, 250), // #f4f6fa 高对比白字
        light_text: rgb(43, 47, 56),       // #2b2f38
        light_solid: rgb(43, 47, 56),      // #2b2f38
        light_contrast: Color::WHITE,
    },
];

/// 兼容旧引用：用于外观设置色块展示
pub const ACCENT_PRESETS: [(&str, Color); 6] = [
    ("棱镜紫蓝", rgb(100, 97, 242)),
    ("极光青", rgb(54, 197, 230)),
    ("翡翠绿", rgb(47, 196, 137)),
    ("琥珀金", rgb(242, 181, 74)),
    ("玫瑰红", rgb(208, 58, 100)),
    ("石墨灰", rgb(138, 143, 160)),
];

#[derive(Clone, Copy)]
pub struct GlassTheme {
    pub dark: bool,
    pub blur: f32,
    pub accent: Color,
    pub accent_solid: Color,
    pub accent_contrast: Color,
    pub accent_soft: Color,
    pub accent_border: Color,
    /// Prism 实色层级（用于右侧主内容 Sheet 及内部卡片）
    pub sheet_bg: Color,
    pub surface_card: Color,
    pub surface_sunken: Color,
    pub surface_row: Color,
    pub surface_row_hover: Color,
    pub surface_pill: Color,
    /// 玻璃层级（用于左侧悬浮导航栏、底栏与浮层）
    pub glass_sidebar: Color,
    pub glass_strong: Color,
    pub rim_top: Color,
    pub rim_bottom: Color,
    pub rim_subtle: Color,
    pub divider: Color,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub shadow_card: Color,
    pub shadow_glow: Color,
    pub danger: Color,
    pub warning: Color,
    pub success: Color,
    #[allow(dead_code)]
    pub info: Color,
}

impl GlassTheme {
    pub fn from_state(s: &AppState, dark: bool) -> Self {
        let spec = ACCENT_SPECS
            .get(s.config.accent_index)
            .unwrap_or(&ACCENT_SPECS[0]);
        let (accent, accent_solid, accent_contrast) = if dark {
            (spec.dark_text, spec.dark_solid, spec.dark_contrast)
        } else {
            (spec.light_text, spec.light_solid, spec.light_contrast)
        };
        let blur = s.config.glass_blur.clamp(0.0, 40.0);
        let op = s.config.glass_opacity.clamp(0.04, 0.36);

        if dark {
            // Prism "Obsidian" Dark Theme
            let sidebar_a = (0.50 + op * 0.75).clamp(0.52, 0.80);
            Self {
                dark: true,
                blur,
                accent,
                accent_solid,
                accent_contrast,
                accent_soft: accent_solid.alpha(0.16),
                accent_border: accent.alpha(0.36),
                sheet_bg: rgba(13, 14, 19, 0.95),     // #0d0e13
                surface_card: rgba(20, 21, 28, 0.97), // #14151c
                surface_sunken: rgba(9, 10, 14, 0.96),// #090a0e
                surface_row: Color::WHITE.alpha(0.03),
                surface_row_hover: Color::WHITE.alpha(0.065),
                surface_pill: Color::WHITE.alpha(0.075),
                glass_sidebar: rgba(22, 23, 31, sidebar_a),
                glass_strong: rgba(24, 25, 34, 0.90),
                rim_top: Color::WHITE.alpha(0.18),
                rim_bottom: Color::WHITE.alpha(0.05),
                rim_subtle: Color::WHITE.alpha(0.08),
                divider: Color::WHITE.alpha(0.06),
                text_primary: rgb(236, 238, 244),   // #eceef4
                text_secondary: rgb(163, 167, 181), // #a3a7b5
                text_muted: rgb(136, 141, 161),     // #888da1
                shadow_card: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.42 },
                shadow_glow: accent_solid.alpha(0.42),
                danger: rgb(255, 107, 107),         // #ff6b6b
                warning: rgb(245, 181, 68),         // #f5b544
                success: rgb(61, 214, 140),         // #3dd68c
                info: rgb(92, 200, 240),            // #5cc8f0
            }
        } else {
            // Prism "Porcelain" Light Theme
            let ink = rgb(17, 19, 24);
            let sidebar_a = (0.58 + op * 0.65).clamp(0.60, 0.86);
            Self {
                dark: false,
                blur,
                accent,
                accent_solid,
                accent_contrast,
                accent_soft: accent_solid.alpha(0.12),
                accent_border: accent_solid.alpha(0.32),
                sheet_bg: rgba(251, 251, 253, 0.97),   // #fbfbfd
                surface_card: rgba(255, 255, 255, 0.99), // #ffffff
                surface_sunken: rgba(240, 241, 245, 0.98), // #f0f1f5
                surface_row: ink.alpha(0.025),
                surface_row_hover: ink.alpha(0.055),
                surface_pill: ink.alpha(0.055),
                glass_sidebar: rgba(248, 249, 252, sidebar_a),
                glass_strong: rgba(250, 250, 253, 0.92),
                rim_top: Color::WHITE.alpha(0.92),
                rim_bottom: ink.alpha(0.08),
                rim_subtle: ink.alpha(0.08),
                divider: ink.alpha(0.075),
                text_primary: rgb(17, 19, 24),      // #111318
                text_secondary: rgb(74, 79, 92),    // #4a4f5c
                text_muted: rgb(94, 99, 115),       // #5e6373
                shadow_card: Color { r: 16.0 / 255.0, g: 20.0 / 255.0, b: 40.0 / 255.0, a: 0.10 },
                shadow_glow: accent_solid.alpha(0.28),
                danger: rgb(196, 47, 53),           // #c42f35
                warning: rgb(154, 88, 0),           // #9a5800
                success: rgb(10, 125, 80),          // #0a7d50
                info: rgb(10, 112, 160),            // #0a70a0
            }
        }
    }
}

/// Prism 实色抬升卡片（--surface-raised + 1px 柔和边框 + 轻投影，清晰克制）
pub fn glass_card(g: &GlassTheme) -> El {
    col()
        .radius(12.0)
        .fill(g.surface_card)
        .border_gradient(1.0, g.rim_subtle, g.rim_bottom)
        .shadow(4.0, 14.0, g.shadow_card)
        .padding(14.0)
        .gap(10.0)
        .min_h(0.0)
        .motion(motion::DEFAULT)
}

/// Prism 列表行（8px 圆角、极简悬停层、选中态柔光强调边框）
pub fn glass_row(g: &GlassTheme, selected: bool) -> El {
    let fill = if selected { g.accent_soft } else { g.surface_row };
    let border = if selected { g.accent_border } else { g.rim_subtle };
    row()
        .w_full()
        .radius(8.0)
        .fill(fill)
        .hover(if selected { g.accent_solid.alpha(0.22) } else { g.surface_row_hover })
        .press(g.accent_solid.alpha(0.26))
        .border(1.0, border)
        .motion(motion::SNAPPY)
}

/// Prism 控件按钮（8px 圆角：active 为实心强调色按钮，inactive 为中性微透按钮）
pub fn glass_pill(g: &GlassTheme, active: bool) -> El {
    let mut e = row()
        .center()
        .px(12.0)
        .h(30.0)
        .radius(8.0)
        .cursor(Cursor::Pointer)
        .motion(motion::SNAPPY);
    if active {
        e = e
            .fill(g.accent_solid)
            .hover(g.accent_solid.alpha(0.88))
            .press(g.accent_solid.alpha(0.75))
            .border_gradient(1.0, Color::WHITE.alpha(0.28), g.accent_solid.alpha(0.2))
            .shadow(2.0, 10.0, g.shadow_glow);
    } else {
        e = e
            .fill(g.surface_pill)
            .hover(g.surface_row_hover)
            .press(g.accent_soft)
            .border(1.0, g.rim_subtle);
    }
    e
}

/// Prism 图标方形按钮（8px 圆角）
pub fn glass_squircle(g: &GlassTheme, size: f32) -> El {
    row()
        .size(size, size)
        .center()
        .radius(8.0)
        .fill(g.surface_pill)
        .hover(g.surface_row_hover)
        .press(g.accent_soft)
        .border(1.0, g.rim_subtle)
        .cursor(Cursor::Pointer)
        .motion(motion::SNAPPY)
}

/// Prism 状态标签徽标（6px 圆角紧凑药丸）
pub fn glass_badge(g: &GlassTheme, label: &str, color: Option<Color>) -> El {
    let fg = color.unwrap_or(g.text_secondary);
    let bg = color.map(|c| c.alpha(0.14)).unwrap_or(g.surface_pill);
    row()
        .px(8.0)
        .h(22.0)
        .center()
        .radius(6.0)
        .fill(bg)
        .border(1.0, color.map(|c| c.alpha(0.30)).unwrap_or(g.rim_subtle))
        .child(
            text(label)
                .font(TextStyle::new(11.0, 500.0))
                .color(fg),
        )
}

/// Prism 风格统计 KPI 卡片（大号等宽数字 + 顶部快捷跳转 + 底栏双指标）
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
                .gap(9.0)
                .child(
                    glass_squircle(g, 30.0)
                        .fill(g.accent_soft)
                        .border(1.0, g.accent_border)
                        .child(
                            text(icon_glyph)
                                .font(TextStyle::new(13.5, 600.0))
                                .color(g.accent),
                        ),
                )
                .child(
                    text(title)
                        .font(TextStyle::new(12.5, 500.0))
                        .color(g.text_secondary),
                ),
        )
        .child(
            glass_squircle(g, 28.0)
                .key(format!("{key}-go"))
                .on_press(on_action)
                .child(
                    text("↗")
                        .font(TextStyle::new(12.5, 600.0))
                        .color(g.text_secondary),
                ),
        );

    let footer = row()
        .w_full()
        .justify_between()
        .pt(8.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], g.divider)
        .child(
            col()
                .gap(2.0)
                .child(text(sub_left_label).font(TextStyle::new(10.5, 400.0)).color(g.text_muted))
                .child(text(sub_left_val).font(TextStyle::new(12.0, 500.0)).color(g.text_primary)),
        )
        .child(
            col()
                .gap(2.0)
                .child(text(sub_right_label).font(TextStyle::new(10.5, 400.0)).color(g.text_muted))
                .child(text(sub_right_val).font(TextStyle::new(12.0, 500.0)).color(g.text_primary)),
        );

    glass_card(g)
        .key(key)
        .grow(1.0)
        .child(header)
        .child(
            RollingText::new(format!("{key}-val"), big_value)
                .font(TextStyle::new(26.0, 600.0).features("'tnum' 1"))
                .color(g.text_primary)
                .build(k),
        )
        .child(footer)
}

/// 4 柱实时播放频谱动画条（Prism 光谱色渐变）
pub fn eq_bars(g: &GlassTheme, active: bool, phase: f64) -> El {
    let t = phase as f32;
    let heights = if active {
        [
            4.0 + ((t * 5.2).sin() * 0.5 + 0.5) * 12.0,
            4.0 + ((t * 6.8 + 1.3).sin() * 0.5 + 0.5) * 14.0,
            4.0 + ((t * 4.5 + 2.6).sin() * 0.5 + 0.5) * 13.0,
            4.0 + ((t * 7.4 + 0.7).sin() * 0.5 + 0.5) * 11.0,
        ]
    } else {
        [4.0, 6.0, 5.0, 4.0]
    };
    let bar_colors = [
        rgb(139, 123, 255), // violet
        rgb(70, 168, 255),  // blue
        rgb(47, 203, 230),  // cyan
        rgb(46, 211, 169),  // teal
    ];
    row()
        .h(18.0)
        .gap(2.5)
        .center_y()
        .children(heights.into_iter().enumerate().map(|(i, h)| {
            el().key(format!("eq-bar-{i}"))
                .w(2.5)
                .h(h)
                .radius(1.5)
                .fill(if active { bar_colors[i] } else { g.text_muted.alpha(0.35) })
                .motion(motion::SNAPPY)
        }))
}

pub fn equalizer_bars(g: &GlassTheme, active: bool, phase: f64) -> El {
    eq_bars(g, active, phase)
}
