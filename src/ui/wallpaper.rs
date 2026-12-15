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
    ("液态暮光", "参考示例液态磨砂通透画布：冷调钢蓝 + 暖琥珀暮光柔晕"),
    ("深海极光", "电光蓝与极光青雾面流光"),
    ("紫晶幻境", "深邃紫罗兰与玫瑰霓虹渐变"),
    ("纯净通透", "无叠加光斑，最大化透出桌面毛玻璃质感"),
];

/// 构建全屏壁纸 / 窗口底层通透层（inert，不阻挡任何交互）。
///
/// 当系统激活 Windows 11 DWM 原生透明毛玻璃（`backdrop_active == true`）时，
/// 底层画布按 `window_opacity`（默认 20%）缩放不透明度，让真实桌面内容直接透过整个软件窗口呈现；
/// 在无系统毛玻璃的环境（如无头截图或旧版系统）下，渲染参考示例级的液态暮光弥散渐变作为底层画布。
pub fn view(s: &AppState, dark: bool, backdrop_active: bool) -> El {
    let mut root = el()
        .key("wallpaper-layer")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert();

    let win_op = s.config.window_opacity.clamp(0.0, 1.0);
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
                let img_op = if backdrop_active {
                    (0.16 + win_op * 0.84).clamp(0.15, 1.0)
                } else {
                    1.0
                };
                root = root.child(
                    el().key("wp-custom-image")
                        .w_full()
                        .h_full()
                        .opacity(img_op)
                        .pixels_fit(img.pixels(), SurfaceFit::Fill),
                );
            } else {
                root = root.child(dynamic_preset(
                    s.config.wallpaper_preset,
                    s.bg_phase,
                    dark,
                    accent_orb,
                    win_op,
                    backdrop_active,
                ));
            }
        }
        "video" => {
            if let Some(player) = &s.custom_bg_video {
                let vid_op = if backdrop_active {
                    (0.16 + win_op * 0.84).clamp(0.15, 1.0)
                } else {
                    1.0
                };
                root = root.child(
                    el().key("wp-custom-video")
                        .w_full()
                        .h_full()
                        .opacity(vid_op)
                        .video(player, SurfaceFit::Fill),
                );
            } else {
                root = root.child(dynamic_preset(
                    s.config.wallpaper_preset,
                    s.bg_phase,
                    dark,
                    accent_orb,
                    win_op,
                    backdrop_active,
                ));
            }
        }
        _ => {
            root = root.child(dynamic_preset(
                s.config.wallpaper_preset,
                s.bg_phase,
                dark,
                accent_orb,
                win_op,
                backdrop_active,
            ));
        }
    }

    let dim = s.config.wallpaper_dim.clamp(0.0, 0.65);
    if dim > 0.005 {
        // 透明毛玻璃模式下同步缩放柔光遮罩，避免旧配置把通透窗口压暗
        let dim_scale = if backdrop_active && s.config.wallpaper_mode == "dynamic" {
            win_op * 0.55
        } else {
            1.0
        };
        let veil = if dark {
            Color { r: 0.02, g: 0.03, b: 0.05, a: dim * 0.7 * dim_scale }
        } else {
            Color { r: 0.96, g: 0.97, b: 0.99, a: dim * 0.5 * dim_scale }
        };
        root = root.child(
            el().key("wp-dim-veil")
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .fill(veil),
        );
    }

    root
}

fn dynamic_preset(
    preset: usize,
    phase: f64,
    dark: bool,
    accent_orb: Color,
    win_op: f32,
    backdrop_active: bool,
) -> El {
    let t = (phase * 0.22) as f32;
    let (dx1, dy1) = (t.sin() * 0.04, (t * 0.7).cos() * 0.04);
    let (dx2, dy2) = ((t * 0.8 + 1.8).cos() * 0.05, (t * 0.6 + 0.9).sin() * 0.05);
    let (dx3, dy3) = ((t * 0.5 + 3.4).sin() * 0.04, (t * 0.9 + 2.1).cos() * 0.04);

    let (base_top, base_bot, orb1, orb2, orb3) = match (preset, dark) {
        // 0: 液态暮光（复刻 token-monitor README 示例图：深邃午夜蓝黑基底 + 皇家钴蓝 + 暖古铜琥珀 + 冰川青弥散光池）
        (0, true) => (
            rgb(7, 11, 22),     // #070b16 深午夜蓝黑
            rgb(12, 18, 32),    // #0c1220
            rgb(44, 118, 236).alpha(0.68),  // 左上皇家钴蓝流光
            rgb(212, 126, 72).alpha(0.48),  // 右上暖古铜琥珀光晕
            rgb(54, 154, 182).alpha(0.44),  // 底部冰川青雾光
        ),
        (0, false) => (
            rgb(220, 229, 242), // #dce5f2 冰川瓷白蓝
            rgb(232, 228, 238),
            rgb(148, 186, 238).alpha(0.52), // 冰川浅蓝柔晕
            rgb(236, 194, 166).alpha(0.46), // 暖桃金柔晕
            rgb(172, 218, 206).alpha(0.38), // 薄荷冰雾
        ),
        // 1: 深海极光
        (1, true) => (
            Color { r: 0.03, g: 0.04, b: 0.08, a: 1.0 },
            Color { r: 0.06, g: 0.08, b: 0.13, a: 1.0 },
            Color { r: 0.24, g: 0.48, b: 0.98, a: 0.52 },
            Color { r: 0.10, g: 0.72, b: 0.76, a: 0.36 },
            accent_orb.alpha(0.28),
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
        // 3: 纯净通透（复刻 token-monitor：深色 rgb(48, 52, 56) / 浅色 rgb(246, 248, 252) 均匀烟熏玻璃底）
        (_, true) => (
            rgb(48, 52, 56),
            rgb(48, 52, 56),
            Color::TRANSPARENT,
            Color::TRANSPARENT,
            Color::TRANSPARENT,
        ),
        (_, false) => (
            rgb(246, 248, 252),
            rgb(246, 248, 252),
            Color::TRANSPARENT,
            Color::TRANSPARENT,
            Color::TRANSPARENT,
        ),
    };

    // 核心（1:1 复刻 token-monitor）：
    // - 玻璃背景 =「透明」(WindowBackdrop::None)：窗口完全透明，直接用「玻璃」(win_op 0..100%)
    //   控制烟熏着色深度（0% = 完全透明，100% = 不透明），调节前景文字可视度；
    // - 玻璃背景 =「系统」(Acrylic / Accent Blur / Mica / Mica Alt)：由 Windows 系统提供毛玻璃/云母背景，
    //   「玻璃」滑块在系统材质之上柔和叠加着色浓度。
    let (top_c, bot_c, orb_scale) = if backdrop_active {
        let base_a = (win_op * 0.72).clamp(0.0, 0.92);
        let o_scale = (win_op * 0.45).clamp(0.08, 0.55);
        (base_top.alpha(base_a), base_bot.alpha(base_a), o_scale)
    } else {
        let base_a = win_op.clamp(0.0, 1.0);
        let o_scale = (0.25 + win_op * 0.75).clamp(0.0, 1.0);
        (base_top.alpha(base_a), base_bot.alpha(base_a), o_scale)
    };

    let mut canvas = el()
        .key("wp-dynamic-base")
        .w_full()
        .h_full()
        .gradient(top_c, bot_c);

    if preset < 3 {
        let zero = Color { r: 0.0, g: 0.0, b: 0.0, a: 0.0 };
        let o1 = orb1.alpha(orb1.a * orb_scale);
        let o2 = orb2.alpha(orb2.a * orb_scale);
        let o3 = orb3.alpha(orb3.a * orb_scale);
        // 还原参考示例三处弥散光池：左上(15%,15%)冷蓝雾、右上(85%,25%)暖琥珀、中下(50%,85%)暮光托底
        canvas = canvas
            .child(
                el().key("wp-orb-1")
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .radial_gradient(
                        [0.14 + dx1, 0.14 + dy1],
                        [560.0, 440.0],
                        &[(0.0, o1), (0.50, o1.alpha(o1.a * 0.42)), (1.0, zero)],
                    ),
            )
            .child(
                el().key("wp-orb-2")
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .radial_gradient(
                        [0.84 + dx2, 0.24 + dy2],
                        [520.0, 400.0],
                        &[(0.0, o2), (0.50, o2.alpha(o2.a * 0.40)), (1.0, zero)],
                    ),
            )
            .child(
                el().key("wp-orb-3")
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .radial_gradient(
                        [0.48 + dx3, 0.88 + dy3],
                        [540.0, 380.0],
                        &[(0.0, o3), (0.50, o3.alpha(o3.a * 0.38)), (1.0, zero)],
                    ),
            );
    }

    canvas
}
