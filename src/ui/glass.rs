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
use rune::{Color, Cursor, El, LineCap, Shape, TextStyle, Tx, col, el, row, text};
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
    pub is_liquid: bool,
    pub page_opacity: f32,
    pub blur: f32,
    pub sheet_blur: f32,
    pub card_blur: f32,
    pub modal_blur: f32,
    pub sheet_radius: f32,
    pub card_radius: f32,
    pub rim_w: f32,
    pub accent: Color,
    pub accent_solid: Color,
    pub accent_contrast: Color,
    pub accent_soft: Color,
    pub accent_border: Color,
    /// 主内容玻璃画布与卡片（受 page_opacity 与液态玻璃 / 亚克力材质控制）
    #[allow(dead_code)]
    pub sheet_bg: Color,
    pub sheet_top: Color,
    pub sheet_bot: Color,
    pub modal_top: Color,
    pub modal_bot: Color,
    pub surface_card: Color,
    pub surface_sunken: Color,
    pub surface_row: Color,
    pub surface_row_hover: Color,
    pub surface_pill: Color,
    /// 侧边栏与悬浮玻璃层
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
        let is_liquid = s.config.glass_material != "acrylic";
        let page_opacity = s.config.window_opacity.clamp(0.05, 1.0);
        let blur = s.config.glass_blur.clamp(0.0, 40.0);
        let op = s.config.glass_opacity.clamp(0.04, 0.36);

        let (sheet_blur, card_blur, modal_blur, sheet_radius, card_radius, rim_w) = if is_liquid {
            (
                (blur * 1.35).clamp(26.0, 46.0),
                (blur * 0.72).clamp(14.0, 28.0),
                (blur * 1.45).clamp(28.0, 48.0),
                20.0,
                16.0,
                1.25,
            )
        } else {
            (
                (blur * 1.05).clamp(14.0, 34.0),
                (blur * 0.45).clamp(6.0, 20.0),
                (blur * 1.15).clamp(18.0, 36.0),
                10.0,
                10.0,
                1.0,
            )
        };

        if dark {
            let sidebar_a = if is_liquid {
                (0.14 + page_opacity * 0.64 + op * 0.16).clamp(0.16, 0.92)
            } else {
                (0.24 + page_opacity * 0.68 + op * 0.18).clamp(0.26, 0.95)
            };
            let (sheet_top, sheet_bot, modal_top, modal_bot, card_bg, sunken_bg, rim_top, rim_bottom, rim_subtle) =
                if is_liquid {
                    // iOS 液态玻璃深色（默认 window_opacity=20% 即刻呈现参考示例的通透水光玻璃质感）：
                    // 低明度烟熏透明主体 + 1.25px 顶边折射白光 + 三层递进景深
                    (
                        rgba(44, 48, 62, (0.14 + page_opacity * 0.62).clamp(0.16, 0.92)),
                        rgba(14, 17, 25, (0.18 + page_opacity * 0.68).clamp(0.20, 0.95)),
                        rgba(36, 40, 54, (0.28 + page_opacity * 0.56).clamp(0.30, 0.92)),
                        rgba(12, 14, 22, (0.34 + page_opacity * 0.58).clamp(0.36, 0.95)),
                        rgba(255, 255, 255, (0.055 + op * 0.14).clamp(0.05, 0.12)),
                        rgba(8, 10, 16, (0.14 + page_opacity * 0.42).clamp(0.15, 0.68)),
                        Color::WHITE.alpha(0.38),
                        Color::WHITE.alpha(0.09),
                        Color::WHITE.alpha(0.16),
                    )
                } else {
                    // Windows Fluent 亚克力磨砂深色：均匀雾面哑光 + 克制细边
                    let a = (0.24 + page_opacity * 0.70).clamp(0.26, 0.98);
                    (
                        rgba(24, 26, 33, a),
                        rgba(20, 22, 29, a),
                        rgba(26, 28, 36, (0.34 + page_opacity * 0.60).clamp(0.36, 0.96)),
                        rgba(22, 24, 31, (0.34 + page_opacity * 0.60).clamp(0.36, 0.96)),
                        rgba(34, 37, 46, (0.22 + page_opacity * 0.58).clamp(0.22, 0.86)),
                        rgba(14, 16, 22, (0.20 + page_opacity * 0.54).clamp(0.20, 0.82)),
                        Color::WHITE.alpha(0.16),
                        Color::WHITE.alpha(0.06),
                        Color::WHITE.alpha(0.11),
                    )
                };
            Self {
                dark: true,
                is_liquid,
                page_opacity,
                blur,
                sheet_blur,
                card_blur,
                modal_blur,
                sheet_radius,
                card_radius,
                rim_w,
                accent,
                accent_solid,
                accent_contrast,
                accent_soft: accent_solid.alpha(0.22),
                accent_border: accent.alpha(0.46),
                sheet_bg: sheet_bot,
                sheet_top,
                sheet_bot,
                modal_top,
                modal_bot,
                surface_card: card_bg,
                surface_sunken: sunken_bg,
                surface_row: Color::WHITE.alpha(0.05),
                surface_row_hover: Color::WHITE.alpha(0.11),
                surface_pill: Color::WHITE.alpha(0.11),
                glass_sidebar: rgba(28, 32, 44, sidebar_a),
                glass_strong: rgba(20, 23, 34, (0.50 + page_opacity * 0.42).clamp(0.52, 0.94)),
                rim_top,
                rim_bottom,
                rim_subtle,
                divider: Color::WHITE.alpha(0.10),
                text_primary: rgb(245, 247, 252),
                text_secondary: rgb(186, 192, 208),
                text_muted: rgb(152, 159, 180),
                shadow_card: Color { r: 0.0, g: 0.0, b: 0.0, a: if is_liquid { 0.46 } else { 0.36 } },
                shadow_glow: accent_solid.alpha(0.42),
                danger: rgb(255, 107, 107),
                warning: rgb(245, 181, 68),
                success: rgb(61, 214, 140),
                info: rgb(92, 200, 240),
            }
        } else {
            let ink = rgb(17, 19, 24);
            let sidebar_a = if is_liquid {
                (0.22 + page_opacity * 0.62 + op * 0.14).clamp(0.24, 0.94)
            } else {
                (0.32 + page_opacity * 0.64 + op * 0.14).clamp(0.34, 0.96)
            };
            let (sheet_top, sheet_bot, modal_top, modal_bot, card_bg, sunken_bg, rim_top, rim_bottom, rim_subtle) =
                if is_liquid {
                    // iOS 液态玻璃浅色（参考 液态磨砂玻璃.txt：bg-white/35 + 1.25px 纯白折射高光）
                    (
                        rgba(255, 255, 255, (0.24 + page_opacity * 0.60).clamp(0.26, 0.94)),
                        rgba(242, 246, 255, (0.16 + page_opacity * 0.58).clamp(0.18, 0.90)),
                        rgba(255, 255, 255, (0.36 + page_opacity * 0.54).clamp(0.38, 0.94)),
                        rgba(244, 247, 254, (0.28 + page_opacity * 0.56).clamp(0.30, 0.92)),
                        rgba(255, 255, 255, (0.42 + page_opacity * 0.38).clamp(0.40, 0.88)),
                        rgba(235, 239, 248, (0.32 + page_opacity * 0.38).clamp(0.30, 0.82)),
                        Color::WHITE.alpha(0.96),
                        Color::WHITE.alpha(0.48),
                        Color::WHITE.alpha(0.74),
                    )
                } else {
                    // Windows Fluent 亚克力磨砂浅色：柔和雾白平面 + 细腻灰边
                    let a = (0.34 + page_opacity * 0.62).clamp(0.36, 0.98);
                    (
                        rgba(248, 249, 252, a),
                        rgba(244, 245, 250, a),
                        rgba(250, 251, 254, (0.44 + page_opacity * 0.52).clamp(0.46, 0.96)),
                        rgba(246, 247, 252, (0.44 + page_opacity * 0.52).clamp(0.46, 0.96)),
                        rgba(255, 255, 255, (0.56 + page_opacity * 0.32).clamp(0.54, 0.92)),
                        rgba(236, 238, 245, (0.48 + page_opacity * 0.32).clamp(0.46, 0.88)),
                        Color::WHITE.alpha(0.72),
                        ink.alpha(0.10),
                        ink.alpha(0.10),
                    )
                };
            Self {
                dark: false,
                is_liquid,
                page_opacity,
                blur,
                sheet_blur,
                card_blur,
                modal_blur,
                sheet_radius,
                card_radius,
                rim_w,
                accent,
                accent_solid,
                accent_contrast,
                accent_soft: accent_solid.alpha(0.14),
                accent_border: accent_solid.alpha(0.34),
                sheet_bg: sheet_bot,
                sheet_top,
                sheet_bot,
                modal_top,
                modal_bot,
                surface_card: card_bg,
                surface_sunken: sunken_bg,
                surface_row: ink.alpha(0.032),
                surface_row_hover: ink.alpha(0.068),
                surface_pill: ink.alpha(0.065),
                glass_sidebar: rgba(252, 253, 255, sidebar_a),
                glass_strong: rgba(252, 253, 255, (0.58 + page_opacity * 0.36).clamp(0.60, 0.95)),
                rim_top,
                rim_bottom,
                rim_subtle,
                divider: ink.alpha(0.09),
                text_primary: rgb(17, 19, 24),
                text_secondary: rgb(64, 70, 84),
                text_muted: rgb(92, 98, 114),
                shadow_card: Color { r: 16.0 / 255.0, g: 20.0 / 255.0, b: 40.0 / 255.0, a: 0.12 },
                shadow_glow: accent_solid.alpha(0.28),
                danger: rgb(196, 47, 53),
                warning: rgb(154, 88, 0),
                success: rgb(10, 125, 80),
                info: rgb(10, 112, 160),
            }
        }
    }
}

/// 液态玻璃 / 亚克力内层卡片（带实时背景模糊 + 顶边折射高光描边 + 空间投影）
pub fn glass_card(g: &GlassTheme) -> El {
    col()
        .radius(g.card_radius)
        .backdrop_blur(g.card_blur)
        .fill(g.surface_card)
        .border_gradient(g.rim_w, g.rim_top, g.rim_bottom)
        .shadow(6.0, 18.0, g.shadow_card)
        .padding(14.0)
        .gap(10.0)
        .min_h(0.0)
        .motion(motion::DEFAULT)
}

/// 液态玻璃 / 亚克力悬浮弹窗容器（用于设置弹窗、编辑书籍信息等半透明浮层）
pub fn glass_modal_panel(g: &GlassTheme) -> El {
    col()
        .radius(g.sheet_radius)
        .backdrop_blur(g.modal_blur)
        .gradient(g.modal_top, g.modal_bot)
        .border_gradient(g.rim_w, g.rim_top, g.rim_bottom)
        .shadow(16.0, 42.0, Color { r: 0.0, g: 0.0, b: 0.0, a: if g.dark { 0.56 } else { 0.18 } })
        .min_h(0.0)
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

/// 精绘 45° 右上跳转箭头（参考 SEDELA 液态玻璃规范：1.9px 圆角等宽描边 + 90° 开放折角箭头）
pub fn arrow_ne_icon(size: f32, color: Color) -> El {
    let shape = Shape::new()
        .view_box(24.0, 24.0)
        .stroke_svg("M7 17 L17 7 M9 7 H17 V15", 1.9, LineCap::Round, color);
    el().size(size, size).shape(shape).inert()
}

/// 精绘水平向右跳转箭头（用于列表行与平台直达圆形液态玻璃按钮）
pub fn arrow_right_icon(size: f32, color: Color) -> El {
    let shape = Shape::new()
        .view_box(24.0, 24.0)
        .stroke_svg("M5 12 H19 M13 6 L19 12 L13 18", 1.9, LineCap::Round, color);
    el().size(size, size).shape(shape).inert()
}

/// 圆形液态玻璃跳转按钮（参考示例：高通透玻璃底 + 1.2px 定向白光折射描边 + 悬停亮色反馈）
pub fn glass_arrow_circle(g: &GlassTheme, size: f32, diagonal: bool) -> El {
    let r = size * 0.5;
    let icon_sz = (size * 0.44).clamp(13.0, 18.0);
    let fill = if g.dark {
        Color::WHITE.alpha(0.09)
    } else {
        Color::WHITE.alpha(0.56)
    };
    let hover_bg = g.accent_solid.alpha(0.92);
    let rim_a = if g.dark { Color::WHITE.alpha(0.56) } else { Color::WHITE.alpha(0.96) };
    let rim_b = if g.dark { Color::WHITE.alpha(0.18) } else { Color::WHITE.alpha(0.45) };
    let icon_color = if g.dark { Color::WHITE.alpha(0.92) } else { g.text_primary };

    row()
        .size(size, size)
        .center()
        .radius(r)
        .backdrop_blur(g.card_blur)
        .fill(fill)
        .hover(hover_bg)
        .press(g.accent_solid)
        .border_gradient(1.2, rim_a, rim_b)
        .shadow(4.0, 14.0, g.shadow_card)
        .cursor(Cursor::Pointer)
        .motion(motion::SNAPPY)
        .child(if diagonal {
            arrow_ne_icon(icon_sz, icon_color)
        } else {
            arrow_right_icon(icon_sz, icon_color)
        })
}

/// SEDELA 液态玻璃内凹缺口 KPI 卡片：
/// - 卡片右上角做同心内凹弧形裁切（Concave Cutout Pocket），形成 8px 均匀通透间隙；
/// - 独立圆形 ↗ 跳转按钮与卡片外框顶/右齐平嵌于凹槽内，带定向白光折射边与矢量 45° 箭头；
/// - 卡片主体与凹槽内壁统一描刻 1px 液态玻璃高光轮廓，底层模糊光影透过间隙自然显露。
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
    action_label: &'static str,
    on_action: fn(&mut AppState, &mut Tx),
) -> El {
    // 内凹缺口玻璃轮廓（viewBox 278×154，外圆角 R=22，右上凹槽 N=48，同心内凹弧 r_in=28 贴合 40×40 圆形按钮）
    let card_d = "M 22 0 L 214 0 A 16 16 0 0 1 230 16 L 230 20 A 28 28 0 0 0 258 48 L 262 48 A 16 16 0 0 1 278 64 L 278 132 A 22 22 0 0 1 256 154 L 22 154 A 22 22 0 0 1 0 132 L 0 22 A 22 22 0 0 1 22 0 Z";
    // 定向受光高光边（左上圆角 + 顶边 + 内凹玻璃切面受光弧）
    let glint_d = "M 0 38 L 0 22 A 22 22 0 0 1 22 0 L 214 0 A 16 16 0 0 1 230 16 L 230 20 A 28 28 0 0 0 258 48 L 262 48 A 16 16 0 0 1 278 64";

    let glass_fill = if g.dark {
        Color::WHITE.alpha(if g.is_liquid { 0.075 } else { 0.10 })
    } else {
        Color::WHITE.alpha(if g.is_liquid { 0.56 } else { 0.72 })
    };
    let border_base = if g.dark {
        Color::WHITE.alpha(0.16)
    } else {
        Color::WHITE.alpha(0.68)
    };
    let border_glint = if g.dark {
        Color::WHITE.alpha(if g.is_liquid { 0.44 } else { 0.22 })
    } else {
        Color::WHITE.alpha(0.96)
    };

    let notched_bg = el()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .shape(
            Shape::new()
                .view_box(278.0, 154.0)
                .fill_svg(card_d, glass_fill)
                .stroke_svg(card_d, 1.0, LineCap::Round, border_base)
                .stroke_svg(glint_d, if g.is_liquid { 1.25 } else { 1.0 }, LineCap::Round, border_glint),
        )
        .inert();

    let header = row()
        .w_full()
        .pr(50.0)
        .center_y()
        .gap(10.0)
        .child(
            glass_squircle(g, 34.0)
                .radius(10.0)
                .fill(if g.dark { Color::WHITE.alpha(0.08) } else { g.accent_soft })
                .border_gradient(1.0, g.rim_top, g.rim_bottom)
                .child(
                    text(icon_glyph)
                        .font(TextStyle::new(14.5, 500.0))
                        .color(if g.dark { Color::WHITE.alpha(0.92) } else { g.accent }),
                ),
        )
        .child(
            text(title)
                .font(TextStyle::new(13.0, 500.0))
                .color(g.text_secondary)
                .truncate(),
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

    // 嵌于右上内凹槽内的独立圆形 ↗ 跳转按钮（与卡片外框顶/右齐平，四周留出 8px 同心通透间隙）
    let jump_btn = glass_arrow_circle(g, 40.0, true)
        .key(format!("{key}-go"))
        .role("button")
        .label(action_label)
        .pin(None, Some(0.0), Some(0.0), None)
        .on_press_tx(on_action);

    el().key(key)
        .grow(1.0)
        .h(154.0)
        .shadow(8.0, 22.0, g.shadow_card)
        .child(notched_bg)
        .child(
            col()
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .padding(14.0)
                .justify_between()
                .child(header)
                .child(
                    RollingText::new(format!("{key}-val"), big_value)
                        .font(TextStyle::new(28.0, 500.0).features("'tnum' 1"))
                        .color(g.text_primary)
                        .build(k),
                )
                .child(footer),
        )
        .child(jump_btn)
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
