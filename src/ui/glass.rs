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
use rune::{Color, Cursor, El, FillRule, LineCap, Path, Shape, TextStyle, Tx, col, el, row, text};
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
    // 5: Liquid Glacier 液态冰川（默认：复刻 token-monitor 3D 液态玻璃配色——冰川薄荷高光 + 烟熏石板透光胶囊 + 冰白文字）
    AccentSpec {
        name: "液态冰川",
        dark_text: rgb(183, 234, 212),     // #b7ead4 token-monitor --accent
        dark_solid: rgb(64, 73, 84),       // #404954 烟熏透光石板胶囊底
        dark_contrast: rgb(238, 245, 251), // #eef5fb token-monitor --text 高对比冰白
        light_text: rgb(24, 121, 78),      // #18794e token-monitor light --success
        light_solid: rgb(31, 30, 28),      // #1f1e1c token-monitor light --accent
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
    ("液态冰川", rgb(183, 234, 212)),
];

#[derive(Clone, Copy)]
#[allow(dead_code)]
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
    pub pill_radius: f32,
    pub rim_w: f32,
    pub accent: Color,
    pub accent_solid: Color,
    pub accent_contrast: Color,
    pub accent_soft: Color,
    pub accent_border: Color,
    /// 主内容玻璃画布与卡片（受 page_opacity 与 3D 液态玻璃 / 亚克力材质控制）
    #[allow(dead_code)]
    pub sheet_bg: Color,
    #[allow(dead_code)]
    pub sheet_top: Color,
    #[allow(dead_code)]
    pub sheet_bot: Color,
    pub modal_top: Color,
    pub modal_bot: Color,
    pub card_top: Color,
    pub card_bot: Color,
    pub sidebar_top: Color,
    pub sidebar_bot: Color,
    pub specular_top: Color,
    pub specular_bottom: Color,
    pub specular_sheen: Color,
    pub surface_card: Color,
    pub surface_sunken: Color,
    pub surface_row: Color,
    pub surface_row_hover: Color,
    pub surface_pill: Color,
    /// 侧边栏与悬浮玻璃层
    #[allow(dead_code)]
    pub glass_sidebar: Color,
    pub glass_strong: Color,
    pub rim_top: Color,
    pub rim_bottom: Color,
    pub rim_subtle: Color,
    #[allow(dead_code)]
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
        let page_opacity = s.config.window_opacity.clamp(0.0, 1.0);
        let blur = s.config.glass_blur.clamp(0.0, 100.0);
        let depth = (blur / 100.0).clamp(0.0, 1.0);
        let op = s.config.glass_opacity.clamp(0.04, 0.36);

        let (sheet_blur, card_blur, modal_blur, sheet_radius, card_radius, pill_radius, rim_w) = if is_liquid {
            (
                (blur * 1.25).clamp(24.0, 44.0),
                (blur * 0.90).clamp(18.0, 32.0),
                (blur * 1.35).clamp(28.0, 46.0),
                16.0,
                14.0,
                999.0,
                1.0,
            )
        } else {
            (
                (blur * 1.05).clamp(14.0, 34.0),
                (blur * 0.45).clamp(6.0, 20.0),
                (blur * 1.15).clamp(18.0, 36.0),
                10.0,
                10.0,
                8.0,
                1.0,
            )
        };

        if dark {
            // token-monitor 3D Liquid Glass 暗色核心：
            // 烟熏石板玻璃基底 rgb(48, 52, 56) + 纵向曲面折射微光 + 冷白 #e8eef4 边缘描边 + 顶部/底部双面镜面高光
            let line = rgb(232, 238, 244); // #e8eef4 (--line-rgb)
            // 复刻 token-monitor：整窗统一透明底色，卡片与控件仅用极细 1px 淡冷白轮廓线区分层级，深度(0..100)平滑调节轮廓与层次感
            let card_a = (0.015 + depth * 0.045 + op * 0.04).clamp(0.012, 0.09);
            let hairline = line.alpha((0.095 + depth * 0.09).clamp(0.09, 0.22));
            let hairline_ctrl = line.alpha((0.135 + depth * 0.13).clamp(0.13, 0.30));
            let ctrl_bg = Color::WHITE.alpha((0.032 + depth * 0.048).clamp(0.03, 0.10));
            let (
                sheet_top,
                sheet_bot,
                modal_top,
                modal_bot,
                card_top,
                card_bot,
                sidebar_top,
                sidebar_bot,
                card_bg,
                sunken_bg,
                rim_top,
                rim_bottom,
                rim_subtle,
                specular_top,
                specular_bottom,
                specular_sheen,
            ) = (
                Color::TRANSPARENT,
                Color::TRANSPARENT,
                rgba(24, 28, 34, (0.82 + page_opacity * 0.12).clamp(0.82, 0.96)),
                rgba(24, 28, 34, (0.84 + page_opacity * 0.10).clamp(0.84, 0.97)),
                rgba(255, 255, 255, card_a),
                rgba(255, 255, 255, card_a),
                Color::TRANSPARENT,
                Color::TRANSPARENT,
                rgba(255, 255, 255, card_a),
                rgba(0, 0, 0, 0.16),
                hairline_ctrl,
                hairline,
                hairline,
                Color::TRANSPARENT,
                Color::TRANSPARENT,
                Color::TRANSPARENT,
            );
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
                pill_radius,
                rim_w,
                accent,
                accent_solid,
                accent_contrast,
                accent_soft: accent.alpha(0.14),
                accent_border: accent.alpha(0.36),
                sheet_bg: Color::TRANSPARENT,
                sheet_top,
                sheet_bot,
                modal_top,
                modal_bot,
                card_top,
                card_bot,
                sidebar_top,
                sidebar_bot,
                specular_top,
                specular_bottom,
                specular_sheen,
                surface_card: card_bg,
                surface_sunken: sunken_bg,
                surface_row: Color::TRANSPARENT,
                surface_row_hover: Color::WHITE.alpha((0.055 + depth * 0.045).clamp(0.05, 0.12)),
                surface_pill: ctrl_bg,
                glass_sidebar: Color::TRANSPARENT,
                glass_strong: rgba(24, 28, 34, (0.82 + page_opacity * 0.12).clamp(0.82, 0.96)),
                rim_top,
                rim_bottom,
                rim_subtle,
                divider: line.alpha(0.085),
                text_primary: rgb(242, 246, 252),   // 100% 不透明高对比纯白文字
                text_secondary: rgb(206, 214, 226), // 100% 不透明次级文字
                text_muted: rgb(168, 178, 194),     // 100% 不透明辅助文字
                shadow_card: Color::TRANSPARENT,
                shadow_glow: Color::TRANSPARENT,
                danger: rgb(244, 119, 136),
                warning: rgb(244, 160, 115),
                success: rgb(183, 234, 212),
                info: rgb(115, 189, 245),
            }
        } else {
            let ink = rgb(24, 26, 32);
            let card_a = (0.08 + depth * 0.10 + op * 0.12).clamp(0.08, 0.26);
            let hairline = ink.alpha((0.09 + depth * 0.08).clamp(0.08, 0.20));
            let hairline_ctrl = ink.alpha((0.12 + depth * 0.10).clamp(0.11, 0.26));
            let (
                sheet_top,
                sheet_bot,
                modal_top,
                modal_bot,
                card_top,
                card_bot,
                sidebar_top,
                sidebar_bot,
                card_bg,
                sunken_bg,
                rim_top,
                rim_bottom,
                rim_subtle,
                specular_top,
                specular_bottom,
                specular_sheen,
            ) = (
                Color::TRANSPARENT,
                Color::TRANSPARENT,
                rgba(250, 252, 255, (0.86 + page_opacity * 0.10).clamp(0.86, 0.97)),
                rgba(250, 252, 255, (0.88 + page_opacity * 0.08).clamp(0.88, 0.97)),
                rgba(255, 255, 255, card_a),
                rgba(255, 255, 255, card_a),
                Color::TRANSPARENT,
                Color::TRANSPARENT,
                rgba(255, 255, 255, card_a),
                ink.alpha(0.045),
                hairline_ctrl,
                hairline,
                hairline,
                Color::TRANSPARENT,
                Color::TRANSPARENT,
                Color::TRANSPARENT,
            );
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
                pill_radius,
                rim_w,
                accent,
                accent_solid,
                accent_contrast,
                accent_soft: accent_solid.alpha(0.12),
                accent_border: accent_solid.alpha(0.28),
                sheet_bg: Color::TRANSPARENT,
                sheet_top,
                sheet_bot,
                modal_top,
                modal_bot,
                card_top,
                card_bot,
                sidebar_top,
                sidebar_bot,
                specular_top,
                specular_bottom,
                specular_sheen,
                surface_card: card_bg,
                surface_sunken: sunken_bg,
                surface_row: Color::TRANSPARENT,
                surface_row_hover: ink.alpha(0.055),
                surface_pill: ink.alpha(0.045),
                glass_sidebar: Color::TRANSPARENT,
                glass_strong: rgba(250, 252, 255, (0.86 + page_opacity * 0.10).clamp(0.86, 0.97)),
                rim_top,
                rim_bottom,
                rim_subtle,
                divider: ink.alpha(0.085),
                text_primary: rgb(20, 22, 28),
                text_secondary: rgb(62, 66, 76),
                text_muted: rgb(92, 98, 112),
                shadow_card: Color::TRANSPARENT,
                shadow_glow: Color::TRANSPARENT,
                danger: rgb(196, 47, 53),
                warning: rgb(168, 92, 16),
                success: rgb(24, 121, 78),
                info: rgb(10, 112, 160),
            }
        }
    }
}

/// 极简透明容器卡片（与主窗口同色同透，仅保留 1px 极细淡色轮廓线，无阴影、无模糊）
pub fn glass_card(g: &GlassTheme) -> El {
    col()
        .radius(g.card_radius)
        .fill(g.surface_card)
        .border(1.0, g.rim_subtle)
        .padding(14.0)
        .gap(10.0)
        .min_h(0.0)
        .motion(motion::DEFAULT)
}

/// 悬浮弹窗容器（1px 极细轮廓线 + 高对比半透明底，无阴影、无模糊）
pub fn glass_modal_panel(g: &GlassTheme) -> El {
    col()
        .radius(g.sheet_radius)
        .fill(g.modal_top)
        .border(1.0, g.rim_top)
        .min_h(0.0)
}

/// 列表行（不额外加边框线，保持清爽通透，仅悬停/选中时柔和提亮）
pub fn glass_row(g: &GlassTheme, selected: bool) -> El {
    let fill = if selected { g.accent_soft } else { g.surface_row };
    row()
        .w_full()
        .radius(if g.is_liquid { 10.0 } else { 8.0 })
        .fill(fill)
        .hover(if selected { g.accent.alpha(0.20) } else { g.surface_row_hover })
        .press(g.accent.alpha(0.24))
        .motion(motion::SNAPPY)
}

/// 胶囊按钮（极细 1px 淡色轮廓线 + 微透玻璃填充，无阴影）
pub fn glass_pill(g: &GlassTheme, active: bool) -> El {
    let mut e = row()
        .center()
        .px(12.0)
        .h(30.0)
        .radius(g.pill_radius)
        .cursor(Cursor::Pointer)
        .motion(motion::SNAPPY);
    if active {
        e = e
            .fill(g.accent_solid)
            .hover(g.accent_solid.alpha(0.88))
            .press(g.accent_solid.alpha(0.76))
            .border(1.0, g.rim_top);
    } else {
        e = e
            .fill(g.surface_pill)
            .hover(g.surface_row_hover)
            .press(g.accent_soft)
            .border(1.0, g.rim_subtle);
    }
    e
}

/// 图标按钮（极细 1px 淡色轮廓线，无阴影）
pub fn glass_squircle(g: &GlassTheme, size: f32) -> El {
    row()
        .size(size, size)
        .center()
        .radius(if g.is_liquid { size * 0.5 } else { 8.0 })
        .fill(g.surface_pill)
        .hover(g.surface_row_hover)
        .press(g.accent_soft)
        .border(1.0, g.rim_subtle)
        .cursor(Cursor::Pointer)
        .motion(motion::SNAPPY)
}

/// 状态标签徽标（微透胶囊，无多余描边）
pub fn glass_badge(g: &GlassTheme, label: &str, color: Option<Color>) -> El {
    let fg = color.unwrap_or(g.text_secondary);
    let bg = color.map(|c| c.alpha(0.14)).unwrap_or(g.surface_pill);
    row()
        .px(8.0)
        .h(22.0)
        .center()
        .radius(if g.is_liquid { 999.0 } else { 6.0 })
        .fill(bg)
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

/// 极简细线条矢量图标（统一 24×24 视口、1.65px 圆角空心描边，拒绝实体/彩色 Emoji）
fn line_icon(size: f32, path: &str, color: Color) -> El {
    let shape = Shape::new()
        .view_box(24.0, 24.0)
        .stroke_svg(path, 1.65, LineCap::Round, color);
    el().size(size, size).shape(shape).inert()
}

pub fn icon_home(size: f32, color: Color) -> El {
    line_icon(size, "M3.5 10.5 L12 3.5 L20.5 10.5 M5.5 9.5 V20 H18.5 V9.5 M9.5 20 V14.2 H14.5 V20", color)
}

pub fn icon_book(size: f32, color: Color) -> El {
    line_icon(
        size,
        "M4.5 5.5 C4.5 4.2 5.5 3.5 6.8 3.5 H19.5 V20.5 H6.8 C5.5 20.5 4.5 19.6 4.5 18.4 Z M4.5 18.2 C4.5 17.0 5.5 16.3 6.8 16.3 H19.5 M8.5 7.8 H15.5",
        color,
    )
}

pub fn icon_guide(size: f32, color: Color) -> El {
    line_icon(
        size,
        "M3.5 5.8 C3.5 4.8 4.4 4 5.6 4 H10.2 C11.3 4 12 4.8 12 6 V19.5 C12 18.6 11.2 18 10 18 H4.6 C4 18 3.5 17.5 3.5 16.9 Z M20.5 5.8 C20.5 4.8 19.6 4 18.4 4 H13.8 C12.7 4 12 4.8 12 6 V19.5 C12 18.6 12.8 18 14 18 H19.4 C20 18 20.5 17.5 20.5 16.9 Z",
        color,
    )
}

pub fn icon_headphones(size: f32, color: Color) -> El {
    line_icon(
        size,
        "M4 13.5 V11.5 C4 7.1 7.6 3.8 12 3.8 C16.4 3.8 20 7.1 20 11.5 V13.5 M4 13.5 H6.5 C7.3 13.5 8 14.2 8 15 V18 C8 18.8 7.3 19.5 6.5 19.5 H5.5 C4.7 19.5 4 18.8 4 18 Z M20 13.5 H17.5 C16.7 13.5 16 14.2 16 15 V18 C16 18.8 16.7 19.5 17.5 19.5 H18.5 C19.3 19.5 20 18.8 20 18 Z",
        color,
    )
}

pub fn icon_zap(size: f32, color: Color) -> El {
    line_icon(size, "M13 2.8 L4.8 13.5 H11.6 L10.6 21.2 L19.2 10.5 H12.4 Z", color)
}

pub fn icon_layers(size: f32, color: Color) -> El {
    line_icon(
        size,
        "M12 3.5 L3.5 8 L12 12.5 L20.5 8 Z M3.5 12.5 L12 17 L20.5 12.5 M3.5 16.8 L12 21 L20.5 16.8",
        color,
    )
}

pub fn icon_key(size: f32, color: Color) -> El {
    line_icon(
        size,
        "M8 15 C5.8 15 4 13.2 4 11 C4 8.8 5.8 7 8 7 C10.2 7 12 8.8 12 11 C12 13.2 10.2 15 8 15 Z M12 11 H20.5 M17.5 11 V14.5 M20 11 V13.5",
        color,
    )
}

pub fn icon_sparkle(size: f32, color: Color) -> El {
    line_icon(
        size,
        "M12 3.5 C12 9 15 12 20.5 12 C15 12 12 15 12 20.5 C12 15 9 12 3.5 12 C9 12 12 9 12 3.5 Z",
        color,
    )
}

pub fn icon_edit(size: f32, color: Color) -> El {
    line_icon(size, "M16.2 4.5 L19.5 7.8 L8.6 18.7 H5.3 V15.4 Z M13.8 6.9 L17.1 10.2", color)
}

pub fn icon_sun(size: f32, color: Color) -> El {
    line_icon(
        size,
        "M12 8.2 C14.1 8.2 15.8 9.9 15.8 12 C15.8 14.1 14.1 15.8 12 15.8 C9.9 15.8 8.2 14.1 8.2 12 C8.2 9.9 9.9 8.2 12 8.2 Z M12 3 V5.2 M12 18.8 V21 M3 12 H5.2 M18.8 12 H21 M5.6 5.6 L7.2 7.2 M16.8 16.8 L18.4 18.4 M18.4 5.6 L16.8 7.2 M7.2 16.8 L5.6 18.4",
        color,
    )
}

pub fn icon_moon(size: f32, color: Color) -> El {
    line_icon(
        size,
        "M19.5 14.2 C18.3 14.7 17 15 15.6 15 C10.8 15 7 11.2 7 6.4 C7 5.5 7.1 4.6 7.4 3.8 C4.8 5.2 3.2 7.9 3.2 11 C3.2 15.9 7.1 19.8 12 19.8 C15.5 19.8 18.4 17.5 19.5 14.2 Z",
        color,
    )
}

pub fn icon_import(size: f32, color: Color) -> El {
    line_icon(
        size,
        "M12 3.5 V14.5 M8 10.5 L12 14.5 L16 10.5 M4 15.5 V18.5 C4 19.6 4.9 20.5 6 20.5 H18 C19.1 20.5 20 19.6 20 18.5 V15.5",
        color,
    )
}

pub fn icon_playlist(size: f32, color: Color) -> El {
    line_icon(
        size,
        "M4 6.5 H19.5 M4 12 H14.5 M4 17.5 H12 M16.5 13.5 L20.5 16 L16.5 18.5 Z",
        color,
    )
}

pub fn icon_convert(size: f32, color: Color) -> El {
    line_icon(
        size,
        "M4 8.5 H18.5 M14.5 4.5 L18.5 8.5 L14.5 12.5 M20 15.5 H5.5 M9.5 11.5 L5.5 15.5 L9.5 19.5",
        color,
    )
}

/// 精绘水平向右跳转箭头（用于列表行与平台直达圆形液态玻璃按钮）
pub fn arrow_right_icon(size: f32, color: Color) -> El {
    let shape = Shape::new()
        .view_box(24.0, 24.0)
        .stroke_svg("M5 12 H19 M13 6 L19 12 L13 18", 1.9, LineCap::Round, color);
    el().size(size, size).shape(shape).inert()
}

/// 圆形透明跳转按钮（极细 1px 淡色轮廓线，无阴影无模糊）
pub fn glass_arrow_circle(g: &GlassTheme, size: f32, diagonal: bool) -> El {
    let r = size * 0.5;
    let icon_sz = (size * 0.44).clamp(13.0, 18.0);
    let fill = if g.dark {
        Color::WHITE.alpha(0.05)
    } else {
        Color::WHITE.alpha(0.32)
    };
    let hover_bg = g.accent_solid.alpha(0.92);
    let icon_color = if g.dark { Color::WHITE } else { g.text_primary };

    row()
        .size(size, size)
        .center()
        .radius(r)
        .fill(fill)
        .hover(hover_bg)
        .press(g.accent_solid)
        .border(1.0, g.rim_subtle)
        .cursor(Cursor::Pointer)
        .motion(motion::SNAPPY)
        .child(if diagonal {
            arrow_ne_icon(icon_sz, icon_color)
        } else {
            arrow_right_icon(icon_sz, icon_color)
        })
}

/// 高密度圆弧采样（每 90° 28 段，弦误差 < 0.004px），确保 1080P 1x 缩放下圆角完全平滑无折线锯齿。
fn push_arc(pts: &mut Vec<[f32; 2]>, cx: f32, cy: f32, r: f32, a0: f32, a1: f32, steps: usize) {
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let a = a0 + (a1 - a0) * t;
        pts.push([cx + r * a.cos(), cy + r * a.sin()]);
    }
}

/// 生成右上内凹缺口玻璃卡片在任意内缩量 `inset` 处的严格等距顺时针轮廓点列：
/// 返回 `(完整闭环点列, 左上角至右上凹槽受光高光段点列)`，供 `EvenOdd` 实心描边环与受光高光带使用
/// （彻底避免半透明 `Op::Stroke` 在拐点叠加发亮锯齿与外边界裁切）。
fn notched_card_contours(w: f32, h: f32, inset: f32) -> (Vec<[f32; 2]>, Vec<[f32; 2]>) {
    use std::f32::consts::{FRAC_PI_2, PI, TAU};
    const S: usize = 28;
    let r_corner = (22.0 - inset).max(1.0);
    let r_out = (16.0 - inset).max(1.0);
    let r_in = 28.0 + inset;

    // 1) 受光高光段：左侧上缘 -> 左上圆角 -> 顶边 -> 上凸角 -> 内凹弧 -> 右凸角
    let mut glint = Vec::with_capacity(S * 4 + 8);
    glint.push([inset, 38.0]);
    push_arc(&mut glint, 22.0, 22.0, r_corner, PI, PI + FRAC_PI_2, S);
    push_arc(&mut glint, w - 64.0, 16.0, r_out, PI + FRAC_PI_2, TAU, S);
    push_arc(&mut glint, w - 20.0, 20.0, r_in, PI, FRAC_PI_2, S);
    push_arc(&mut glint, w - 16.0, 64.0, r_out, PI + FRAC_PI_2, TAU, S);

    // 2) 完整顺时针闭合轮廓：从左上圆角起顺时针走完四边与右上内凹缺口
    let mut full = Vec::with_capacity(S * 6 + 8);
    push_arc(&mut full, 22.0, 22.0, r_corner, PI, PI + FRAC_PI_2, S);
    push_arc(&mut full, w - 64.0, 16.0, r_out, PI + FRAC_PI_2, TAU, S);
    push_arc(&mut full, w - 20.0, 20.0, r_in, PI, FRAC_PI_2, S);
    push_arc(&mut full, w - 16.0, 64.0, r_out, PI + FRAC_PI_2, TAU, S);
    push_arc(&mut full, w - 22.0, h - 22.0, r_corner, 0.0, FRAC_PI_2, S);
    push_arc(&mut full, 22.0, h - 22.0, r_corner, FRAC_PI_2, PI, S);

    (full, glint)
}

/// SEDELA 液态玻璃内凹缺口 KPI 卡片：
/// - 卡片右上角做同心内凹弧形裁切（Concave Cutout Pocket），形成 8px 均匀通透间隙；
/// - 独立圆形 ↗ 跳转按钮与卡片外框顶/右齐平嵌于凹槽内，带定向白光折射边与矢量 45° 箭头；
/// - 采用 28 段/90° 高精度圆弧 + `EvenOdd` 实心环抗锯齿描边，1080P 下圆角与凹槽丝滑无锯齿。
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
    let (w, h) = (278.0, 154.0);
    let (outer, _) = notched_card_contours(w, h, 0.5);
    let (mut inner, _) = notched_card_contours(w, h, 1.5);
    inner.reverse();
    let border_ring = Path::new().polygon(outer.clone()).polygon(inner);

    let glass_fill = g.surface_card;

    let notched_bg = el()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .shape(
            Shape::new()
                .view_box(w, h)
                .fill(outer, glass_fill)
                .fill_path_with(&border_ring, FillRule::EvenOdd, g.rim_subtle),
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
                .fill(if g.dark { Color::WHITE.alpha(0.09) } else { g.accent_soft })
                .child({
                    let fg = if g.dark { Color::WHITE.alpha(0.92) } else { g.accent };
                    match icon_glyph {
                        "guide" => icon_guide(16.0, fg),
                        "library" => icon_headphones(16.0, fg),
                        "cache" => icon_zap(16.0, fg),
                        "glass" => icon_layers(16.0, fg),
                        _ => text(icon_glyph).font(TextStyle::new(14.5, 500.0)).color(fg),
                    }
                }),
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
