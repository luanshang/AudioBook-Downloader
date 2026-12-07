//! Prism 风格全屏环境光画布与自定义壁纸渲染层。
//!
//! 预设 0 默认采用 Prism Direction A 的「暗夜棱镜 / 瓷白极光」环境光场：
//! 在深黑曜石 (#07080B) 或瓷白 (#E6E8EE) 基底上铺设 3 处柔和径向光池
//! （左上跟随当前强调色、左下极光青 #2FCBE6、底部玫瑰粉 #FF7F8F），
//! 让左侧悬浮玻璃侧栏呈现真实折射通透感。

use crate::ui::glass::{ACCENT_SPECS, rgb};
use crate::ui::state::AppState;
use rune::{Color, El, SurfaceFit, el};

pub const WALLPAPER_PRESETS: [(&str, &str); 4] = [
    ("棱镜暗夜", "Prism 风格黑曜石 / 瓷白画布 + 强调色环境光池"),
    ("深海极光", "电光蓝与极光青雾面流光"),
    ("紫晶幻境", "深邃紫罗兰与玫瑰霓虹渐变"),
    ("极简纯色", "静谧低饱和纯色画布（零动态开销）"),
];

/// 构建全屏壁纸层（inert，不阻挡任何交互）。
pub fn view(s: &AppState, dark: bool) -> El {
    let mut root = el()
        .key("wallpaper-layer")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert();

    let accent_spec = ACCENT_SPECS
        .get(s.config.accent_index)
        .unwrap_or(&ACCENT_SPECS[0]);
    let accent_orb = if dark {
        accent_spec.dark_solid
    } else {
        accent_spec.light_solid
    };

    match s.config.wallpaper_mode.as_str() {
        "image" => {
            if let Some(img) = &s.custom_bg_image {
                root = root.child(
                    el().key("wp-custom-image")
                        .w_full()
                        .h_full()
                        .pixels_fit(img.pixels(), SurfaceFit::Fill),
                );
            } else {
                root = root.child(dynamic_preset(s.config.wallpaper_preset, s.bg_phase, dark, accent_orb));
            }
        }
        "video" => {
            if let Some(player) = &s.custom_bg_video {
                root = root.child(
                    el().key("wp-custom-video")
                        .w_full()
                        .h_full()
                        .video(player, SurfaceFit::Fill),
                );
            } else {
                root = root.child(dynamic_preset(s.config.wallpaper_preset, s.bg_phase, dark, accent_orb));
            }
        }
        _ => {
            root = root.child(dynamic_preset(s.config.wallpaper_preset, s.bg_phase, dark, accent_orb));
        }
    }

    let dim = s.config.wallpaper_dim.clamp(0.0, 0.65);
    if dim > 0.005 {
        let veil = if dark {
            Color { r: 0.02, g: 0.03, b: 0.05, a: dim * 0.7 }
        } else {
            Color { r: 0.96, g: 0.97, b: 0.99, a: dim * 0.5 }
        };
        root = root.child(
            el().key("wp-dim-veil")
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .fill(veil),
        );
    }

    root
}

fn dynamic_preset(preset: usize, phase: f64, dark: bool, accent_orb: Color) -> El {
    let t = (phase * 0.22) as f32;
    let (dx1, dy1) = (t.sin() * 0.04, (t * 0.7).cos() * 0.04);
    let (dx2, dy2) = ((t * 0.8 + 1.8).cos() * 0.05, (t * 0.6 + 0.9).sin() * 0.05);
    let (dx3, dy3) = ((t * 0.5 + 3.4).sin() * 0.04, (t * 0.9 + 2.1).cos() * 0.04);

    let (base_top, base_bot, orb1, orb2, orb3) = match (preset, dark) {
        // 0: Prism 棱镜暗夜 / 瓷白极光（tokens.css 原生配色，线性 RGB 校准）
        (0, true) => (
            rgb(7, 8, 11),      // #07080b
            rgb(9, 10, 15),
            accent_orb.alpha(0.42),
            rgb(47, 203, 230).alpha(0.24),
            rgb(255, 127, 143).alpha(0.12),
        ),
        (0, false) => (
            rgb(230, 232, 238), // #e6e8ee
            rgb(220, 224, 234),
            accent_orb.alpha(0.24),
            rgb(47, 203, 230).alpha(0.18),
            rgb(255, 127, 143).alpha(0.12),
        ),
        // 1: 深海极光
        (1, true) => (
            Color { r: 0.03, g: 0.04, b: 0.08, a: 1.0 },
            Color { r: 0.06, g: 0.08, b: 0.13, a: 1.0 },
            Color { r: 0.24, g: 0.48, b: 0.98, a: 0.52 },
            Color { r: 0.10, g: 0.72, b: 0.76, a: 0.36 },
            Color { r: 0.28, g: 0.82, b: 0.66, a: 0.22 },
        ),
        (1, false) => (
            Color { r: 0.91, g: 0.94, b: 0.98, a: 1.0 },
            Color { r: 0.86, g: 0.90, b: 0.96, a: 1.0 },
            Color { r: 0.38, g: 0.62, b: 0.98, a: 0.36 },
            Color { r: 0.26, g: 0.80, b: 0.82, a: 0.30 },
            Color { r: 0.48, g: 0.88, b: 0.72, a: 0.24 },
        ),
        // 2: 紫晶幻境
        (2, true) => (
            Color { r: 0.04, g: 0.03, b: 0.09, a: 1.0 },
            Color { r: 0.08, g: 0.04, b: 0.12, a: 1.0 },
            Color { r: 0.56, g: 0.32, b: 0.96, a: 0.52 },
            Color { r: 0.90, g: 0.30, b: 0.56, a: 0.36 },
            Color { r: 0.22, g: 0.56, b: 0.92, a: 0.30 },
        ),
        (2, false) => (
            Color { r: 0.94, g: 0.92, b: 0.98, a: 1.0 },
            Color { r: 0.90, g: 0.89, b: 0.96, a: 1.0 },
            Color { r: 0.68, g: 0.50, b: 0.96, a: 0.34 },
            Color { r: 0.94, g: 0.54, b: 0.74, a: 0.30 },
            Color { r: 0.50, g: 0.72, b: 0.96, a: 0.28 },
        ),
        // 3: 极简纯色
        (_, true) => (
            Color { r: 7.0 / 255.0, g: 8.0 / 255.0, b: 11.0 / 255.0, a: 1.0 },
            Color { r: 10.0 / 255.0, g: 11.0 / 255.0, b: 16.0 / 255.0, a: 1.0 },
            Color::TRANSPARENT,
            Color::TRANSPARENT,
            Color::TRANSPARENT,
        ),
        (_, false) => (
            Color { r: 230.0 / 255.0, g: 232.0 / 255.0, b: 238.0 / 255.0, a: 1.0 },
            Color { r: 222.0 / 255.0, g: 225.0 / 255.0, b: 233.0 / 255.0, a: 1.0 },
            Color::TRANSPARENT,
            Color::TRANSPARENT,
            Color::TRANSPARENT,
        ),
    };

    let mut canvas = el()
        .key("wp-dynamic-base")
        .w_full()
        .h_full()
        .gradient(base_top, base_bot);

    if preset < 3 {
        let zero = Color { r: 0.0, g: 0.0, b: 0.0, a: 0.0 };
        // Prism 环境光池定位：左上(0%,0%) 折射侧栏顶部，左下(0%,100%) 折射侧栏底部，中下(55%,100%) 柔和托底
        canvas = canvas
            .child(
                el().key("wp-orb-1")
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .radial_gradient(
                        [0.06 + dx1, 0.06 + dy1],
                        [560.0, 480.0],
                        &[(0.0, orb1), (0.55, orb1.alpha(orb1.a * 0.35)), (1.0, zero)],
                    ),
            )
            .child(
                el().key("wp-orb-2")
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .radial_gradient(
                        [0.05 + dx2, 0.94 + dy2],
                        [500.0, 440.0],
                        &[(0.0, orb2), (0.55, orb2.alpha(orb2.a * 0.32)), (1.0, zero)],
                    ),
            )
            .child(
                el().key("wp-orb-3")
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .radial_gradient(
                        [0.55 + dx3, 1.02 + dy3],
                        [460.0, 360.0],
                        &[(0.0, orb3), (0.55, orb3.alpha(orb3.a * 0.30)), (1.0, zero)],
                    ),
            );
    }

    canvas
}
