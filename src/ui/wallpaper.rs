//! 全屏动态/静态壁纸渲染层（置于所有液态玻璃面板底层，支持流光渐变、静态图片与循环静音视频）。

use crate::ui::state::AppState;
use rune::{Color, El, SurfaceFit, el};

pub const WALLPAPER_PRESETS: [(&str, &str); 4] = [
    ("液态流光", "SEDELA 风格琥珀与暗夜丝带光影"),
    ("深海极光", "RETRADE 风格电光蓝与极光雾面"),
    ("紫晶幻境", "深邃紫罗兰与玫瑰霓虹渐变"),
    ("极简纯色", "静谧低饱和径向渐变（零动态开销）"),
];

/// 构建全屏壁纸层（inert，不阻挡任何交互）。
pub fn view(s: &AppState, dark: bool) -> El {
    let mut root = el()
        .key("wallpaper-layer")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert();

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
                root = root.child(dynamic_preset(s.config.wallpaper_preset, s.bg_phase, dark));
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
                root = root.child(dynamic_preset(s.config.wallpaper_preset, s.bg_phase, dark));
            }
        }
        _ => {
            root = root.child(dynamic_preset(s.config.wallpaper_preset, s.bg_phase, dark));
        }
    }

    // 可调节背景暗化/提亮柔光遮罩，保证深浅模式下玻璃卡片文字始终清晰可读
    let dim = s.config.wallpaper_dim.clamp(0.0, 0.65);
    if dim > 0.005 {
        let veil = if dark {
            Color { r: 0.02, g: 0.03, b: 0.05, a: dim }
        } else {
            Color { r: 0.96, g: 0.97, b: 0.99, a: dim * 0.7 }
        };
        root = root.child(
            el().key("wp-dim-veil")
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .fill(veil),
        );
    }

    root
}

fn dynamic_preset(preset: usize, phase: f64, dark: bool) -> El {
    let t = (phase * 0.28) as f32;
    let (dx1, dy1) = (t.sin() * 0.08, (t * 0.7).cos() * 0.07);
    let (dx2, dy2) = ((t * 0.8 + 1.8).cos() * 0.09, (t * 0.6 + 0.9).sin() * 0.08);
    let (dx3, dy3) = ((t * 0.5 + 3.4).sin() * 0.07, (t * 0.9 + 2.1).cos() * 0.06);

    let (base_top, base_bot, orb1, orb2, orb3) = match (preset, dark) {
        // 0: 液态流光 (SEDELA 琥珀/玫瑰/深青丝带)
        (0, true) => (
            Color { r: 0.04, g: 0.04, b: 0.06, a: 1.0 },
            Color { r: 0.08, g: 0.05, b: 0.07, a: 1.0 },
            Color { r: 0.92, g: 0.42, b: 0.14, a: 0.72 }, // 温暖琥珀橘
            Color { r: 0.64, g: 0.22, b: 0.36, a: 0.56 }, // 丝绒酒红
            Color { r: 0.14, g: 0.42, b: 0.52, a: 0.48 }, // 静谧海青
        ),
        (0, false) => (
            Color { r: 0.96, g: 0.94, b: 0.92, a: 1.0 },
            Color { r: 0.90, g: 0.92, b: 0.96, a: 1.0 },
            Color { r: 1.00, g: 0.62, b: 0.36, a: 0.58 }, // 柔和蜜桃橘
            Color { r: 0.94, g: 0.58, b: 0.72, a: 0.46 }, // 浅樱花粉
            Color { r: 0.46, g: 0.74, b: 0.92, a: 0.48 }, // 晴空天蓝
        ),
        // 1: 深海极光 (RETRADE 电光蓝/青/青柠)
        (1, true) => (
            Color { r: 0.04, g: 0.05, b: 0.09, a: 1.0 },
            Color { r: 0.07, g: 0.09, b: 0.14, a: 1.0 },
            Color { r: 0.24, g: 0.48, b: 0.98, a: 0.68 }, // 电光蓝
            Color { r: 0.10, g: 0.72, b: 0.76, a: 0.50 }, // 极光青
            Color { r: 0.56, g: 0.88, b: 0.34, a: 0.30 }, // 荧光青柠点缀
        ),
        (1, false) => (
            Color { r: 0.92, g: 0.95, b: 0.99, a: 1.0 },
            Color { r: 0.87, g: 0.92, b: 0.97, a: 1.0 },
            Color { r: 0.44, g: 0.68, b: 1.00, a: 0.55 },
            Color { r: 0.36, g: 0.86, b: 0.84, a: 0.46 },
            Color { r: 0.76, g: 0.94, b: 0.54, a: 0.38 },
        ),
        // 2: 紫晶幻境 (Amethyst Flow)
        (2, true) => (
            Color { r: 0.05, g: 0.04, b: 0.10, a: 1.0 },
            Color { r: 0.09, g: 0.05, b: 0.13, a: 1.0 },
            Color { r: 0.58, g: 0.30, b: 0.96, a: 0.68 },
            Color { r: 0.92, g: 0.28, b: 0.56, a: 0.52 },
            Color { r: 0.22, g: 0.56, b: 0.92, a: 0.45 },
        ),
        (2, false) => (
            Color { r: 0.95, g: 0.93, b: 0.99, a: 1.0 },
            Color { r: 0.92, g: 0.90, b: 0.98, a: 1.0 },
            Color { r: 0.72, g: 0.54, b: 0.98, a: 0.52 },
            Color { r: 0.98, g: 0.56, b: 0.76, a: 0.48 },
            Color { r: 0.54, g: 0.74, b: 0.98, a: 0.45 },
        ),
        // 3: 极简纯色
        (_, true) => (
            Color { r: 0.08, g: 0.09, b: 0.12, a: 1.0 },
            Color { r: 0.04, g: 0.05, b: 0.07, a: 1.0 },
            Color::TRANSPARENT,
            Color::TRANSPARENT,
            Color::TRANSPARENT,
        ),
        (_, false) => (
            Color { r: 0.94, g: 0.95, b: 0.97, a: 1.0 },
            Color { r: 0.87, g: 0.90, b: 0.94, a: 1.0 },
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
        canvas = canvas
            .child(
                el().key("wp-orb-1")
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .radial_gradient(
                        [0.78 + dx1, 0.28 + dy1],
                        [560.0, 440.0],
                        &[(0.0, orb1), (0.55, orb1.alpha(orb1.a * 0.35)), (1.0, zero)],
                    ),
            )
            .child(
                el().key("wp-orb-2")
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .radial_gradient(
                        [0.20 + dx2, 0.72 + dy2],
                        [520.0, 420.0],
                        &[(0.0, orb2), (0.55, orb2.alpha(orb2.a * 0.32)), (1.0, zero)],
                    ),
            )
            .child(
                el().key("wp-orb-3")
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .radial_gradient(
                        [0.48 + dx3, 0.42 + dy3],
                        [460.0, 380.0],
                        &[(0.0, orb3), (0.55, orb3.alpha(orb3.a * 0.30)), (1.0, zero)],
                    ),
            );
    }

    canvas
}
