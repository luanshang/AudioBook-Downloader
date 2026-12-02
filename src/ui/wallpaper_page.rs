//! 「壁纸与液态玻璃工坊」页面：自定义动态/静态壁纸、实时玻璃模糊/透光/遮罩与强调色调节。

use crate::ui::glass::{ACCENT_PRESETS, GlassTheme, glass_badge, glass_card, glass_pill, glass_row};
use crate::ui::scrollable_box;
use crate::ui::state::AppState;
use crate::ui::wallpaper::WALLPAPER_PRESETS;
use rune::tok::motion;
use rune::{Color, ColorScheme, Cursor, El, FileDialogOptions, TextStyle, Tx, col, el, row, text};
use rune_kit::{Kit, Slider};

pub fn view(s: &AppState, k: &Kit, g: &GlassTheme) -> El {
    // 左侧：内置动态壁纸画廊 + 自定义静态图片/动态视频壁纸
    let mut presets_grid = col().w_full().gap(10.0);
    for pair in WALLPAPER_PRESETS.chunks(2).enumerate() {
        let (row_idx, chunk) = pair;
        let mut r = row().w_full().gap(10.0);
        for (col_idx, (title, desc)) in chunk.iter().enumerate() {
            let idx = row_idx * 2 + col_idx;
            let active = s.config.wallpaper_mode == "dynamic" && s.config.wallpaper_preset == idx;
            let swatch = preset_swatch(idx, g.dark);
            r = r.child(
                glass_row(g, active)
                    .key(format!("wp-preset-{idx}"))
                    .grow(1.0)
                    .padding(10.0)
                    .gap(10.0)
                    .center_y()
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| s.set_wallpaper_preset(idx))
                    .child(swatch)
                    .child(
                        col()
                            .grow(1.0)
                            .gap(3.0)
                            .child(
                                row()
                                    .center_y()
                                    .gap(6.0)
                                    .child(
                                        text(*title)
                                            .font(TextStyle::new(13.5, 600.0))
                                            .color(g.text_primary),
                                    )
                                    .child(if active {
                                        glass_badge(g, "使用中", Some(g.accent))
                                    } else {
                                        el()
                                    }),
                            )
                            .child(
                                text(*desc)
                                    .font(TextStyle::new(11.0, 400.0))
                                    .color(g.text_secondary)
                                    .wrap()
                                    .w_full(),
                            ),
                    ),
            );
        }
        presets_grid = presets_grid.child(r);
    }

    let custom_card = glass_card(g)
        .key("wp-custom-card")
        .w_full()
        .gap(10.0)
        .child(
            text("自定义本地壁纸（静态图片 / 动态视频）")
                .font(TextStyle::new(14.5, 600.0))
                .color(g.text_primary),
        )
        .child(
            text("选择任意本地高清图片（PNG/JPG/WebP）或视频（MP4/MOV/WebM，自动静音循环）作为液态玻璃底层动态背景。")
                .font(TextStyle::new(12.0, 400.0))
                .color(g.text_secondary)
                .wrap()
                .w_full(),
        )
        .child(
            row()
                .w_full()
                .gap(10.0)
                .child(
                    glass_pill(g, s.config.wallpaper_mode == "image")
                        .key("wp-pick-image")
                        .grow(1.0)
                        .on_press_tx(|_: &mut AppState, tx: &mut Tx| {
                            let opts = FileDialogOptions {
                                title: "选择静态图片壁纸".into(),
                                ..Default::default()
                            }
                            .filter("图片文件", &["png", "jpg", "jpeg", "webp"]);
                            tx.open_file(opts, |s: &mut AppState, res, _| {
                                if let Ok(Some(path)) = res {
                                    s.load_custom_image_wallpaper(
                                        path.to_string_lossy().to_string(),
                                        true,
                                    );
                                }
                            });
                        })
                        .child(
                            text("导入静态图片壁纸")
                                .font(TextStyle::new(12.5, 600.0))
                                .color(if s.config.wallpaper_mode == "image" {
                                    Color::WHITE
                                } else {
                                    g.text_primary
                                }),
                        ),
                )
                .child(
                    glass_pill(g, s.config.wallpaper_mode == "video")
                        .key("wp-pick-video")
                        .grow(1.0)
                        .on_press_tx(|_: &mut AppState, tx: &mut Tx| {
                            let opts = FileDialogOptions {
                                title: "选择动态视频壁纸".into(),
                                ..Default::default()
                            }
                            .filter("视频文件", &["mp4", "mov", "webm"]);
                            tx.open_file(opts, |s: &mut AppState, res, _| {
                                if let Ok(Some(path)) = res {
                                    s.load_custom_video_wallpaper(
                                        path.to_string_lossy().to_string(),
                                        true,
                                    );
                                }
                            });
                        })
                        .child(
                            text("导入动态视频壁纸")
                                .font(TextStyle::new(12.5, 600.0))
                                .color(if s.config.wallpaper_mode == "video" {
                                    Color::WHITE
                                } else {
                                    g.text_primary
                                }),
                        ),
                ),
        )
        .child(
            text(if !s.wallpaper_status.is_empty() {
                s.wallpaper_status.clone()
            } else if s.config.wallpaper_mode == "image" {
                format!("当前图片：{}", s.config.wallpaper_image_path)
            } else if s.config.wallpaper_mode == "video" {
                format!("当前视频：{}", s.config.wallpaper_video_path)
            } else {
                "当前使用内置 GPU 流光壁纸".to_string()
            })
            .font(TextStyle::new(11.5, 400.0))
            .color(g.text_muted)
            .truncate()
            .w_full(),
        );

    let left_col = col()
        .grow(1.35)
        .h_full()
        .min_h(0.0)
        .gap(12.0)
        .child(
            glass_card(g)
                .w_full()
                .child(
                    text("内置动态流光壁纸")
                        .font(TextStyle::new(14.5, 600.0))
                        .color(g.text_primary),
                )
                .child(presets_grid),
        )
        .child(custom_card);

    // 右侧：液态玻璃实时参数调节 + 强调色 + 深浅背景切换
    let mut swatches = row().w_full().gap(10.0).center_y();
    for (idx, (name, color)) in ACCENT_PRESETS.iter().enumerate() {
        let active = s.config.accent_index == idx;
        swatches = swatches.child(
            col()
                .key(format!("accent-{idx}"))
                .center()
                .gap(4.0)
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| s.set_accent_index(idx))
                .child(
                    el().size(28.0, 28.0)
                        .radius(14.0)
                        .fill(*color)
                        .border(
                            if active { 2.5 } else { 1.0 },
                            if active { Color::WHITE } else { g.rim_top },
                        )
                        .shadow(3.0, 10.0, if active { color.alpha(0.5) } else { Color::TRANSPARENT })
                        .motion(motion::SNAPPY),
                )
                .child(
                    text(*name)
                        .font(TextStyle::new(10.5, if active { 600.0 } else { 400.0 }))
                        .color(if active { g.text_primary } else { g.text_muted }),
                ),
        );
    }

    let bg_mode_pills = row()
        .w_full()
        .gap(8.0)
        .child(
            glass_pill(g, s.appearance == ColorScheme::Dark)
                .grow(1.0)
                .on_press_tx(|s: &mut AppState, tx: &mut Tx| s.set_appearance(ColorScheme::Dark, tx))
                .child(
                    text("深色背景")
                        .font(TextStyle::new(12.5, 600.0))
                        .color(if s.appearance == ColorScheme::Dark { Color::WHITE } else { g.text_primary }),
                ),
        )
        .child(
            glass_pill(g, s.appearance == ColorScheme::Light)
                .grow(1.0)
                .on_press_tx(|s: &mut AppState, tx: &mut Tx| s.set_appearance(ColorScheme::Light, tx))
                .child(
                    text("浅色背景")
                        .font(TextStyle::new(12.5, 600.0))
                        .color(if s.appearance == ColorScheme::Light { Color::WHITE } else { g.text_primary }),
                ),
        )
        .child(
            glass_pill(g, s.appearance == ColorScheme::System)
                .grow(1.0)
                .on_press_tx(|s: &mut AppState, tx: &mut Tx| s.set_appearance(ColorScheme::System, tx))
                .child(
                    text("跟随系统")
                        .font(TextStyle::new(12.5, 600.0))
                        .color(if s.appearance == ColorScheme::System { Color::WHITE } else { g.text_primary }),
                ),
        );

    let controls_inner = col()
        .w_full()
        .gap(14.0)
        .child(
            text("深浅主题（改变背景氛围，保持玻璃组件通透）")
                .font(TextStyle::new(13.0, 600.0))
                .color(g.text_primary),
        )
        .child(bg_mode_pills)
        .child(
            slider_row(
                g,
                k,
                "玻璃模糊强度",
                &format!("{:.0} pt", s.config.glass_blur),
                Slider::new("glass-blur-slider", s.config.glass_blur)
                    .range(0.0..=36.0)
                    .width(240.0)
                    .label("玻璃模糊强度")
                    .hide_label()
                    .on_change(|s: &mut AppState, v, done| s.set_glass_blur(v, done))
                    .build(k),
            ),
        )
        .child(
            slider_row(
                g,
                k,
                "玻璃磨砂透光",
                &format!("{:.0}%", s.config.glass_opacity * 100.0),
                Slider::new("glass-opacity-slider", s.config.glass_opacity)
                    .range(0.04..=0.36)
                    .width(240.0)
                    .label("玻璃磨砂透光")
                    .hide_label()
                    .on_change(|s: &mut AppState, v, done| s.set_glass_opacity(v, done))
                    .build(k),
            ),
        )
        .child(
            slider_row(
                g,
                k,
                "壁纸柔光遮罩",
                &format!("{:.0}%", s.config.wallpaper_dim * 100.0),
                Slider::new("wp-dim-slider", s.config.wallpaper_dim)
                    .range(0.0..=0.65)
                    .width(240.0)
                    .label("壁纸柔光遮罩")
                    .hide_label()
                    .on_change(|s: &mut AppState, v, done| s.set_wallpaper_dim(v, done))
                    .build(k),
            ),
        )
        .child(
            col()
                .w_full()
                .gap(8.0)
                .child(
                    text("强调色点缀")
                        .font(TextStyle::new(13.0, 600.0))
                        .color(g.text_primary),
                )
                .child(swatches),
        );

    let right_col = glass_card(g)
        .key("wp-tuning-card")
        .grow(1.0)
        .h_full()
        .child(
            text("液态玻璃材质参数")
                .font(TextStyle::new(14.5, 600.0))
                .color(g.text_primary),
        )
        .child(scrollable_box("wp-tuning-scroll", k, controls_inner));

    col()
        .key("page-wallpaper")
        .w_full()
        .h_full()
        .min_h(0.0)
        .gap(12.0)
        .child(
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(12.0)
                .child(left_col)
                .child(right_col),
        )
}

fn slider_row(g: &GlassTheme, _k: &Kit, label: &str, value: &str, slider: El) -> El {
    col()
        .w_full()
        .gap(6.0)
        .child(
            row()
                .w_full()
                .justify_between()
                .child(text(label).font(TextStyle::new(12.5, 500.0)).color(g.text_primary))
                .child(text(value).font(TextStyle::new(12.0, 500.0)).color(g.accent)),
        )
        .child(slider)
}

fn preset_swatch(idx: usize, dark: bool) -> El {
    let (top, bot) = match (idx, dark) {
        (0, true) => (
            Color { r: 0.88, g: 0.42, b: 0.16, a: 1.0 },
            Color { r: 0.12, g: 0.10, b: 0.18, a: 1.0 },
        ),
        (0, false) => (
            Color { r: 1.00, g: 0.72, b: 0.52, a: 1.0 },
            Color { r: 0.68, g: 0.84, b: 0.96, a: 1.0 },
        ),
        (1, true) => (
            Color { r: 0.24, g: 0.48, b: 0.98, a: 1.0 },
            Color { r: 0.08, g: 0.22, b: 0.30, a: 1.0 },
        ),
        (1, false) => (
            Color { r: 0.56, g: 0.76, b: 1.00, a: 1.0 },
            Color { r: 0.62, g: 0.92, b: 0.88, a: 1.0 },
        ),
        (2, true) => (
            Color { r: 0.58, g: 0.30, b: 0.96, a: 1.0 },
            Color { r: 0.86, g: 0.28, b: 0.54, a: 1.0 },
        ),
        (2, false) => (
            Color { r: 0.78, g: 0.64, b: 0.98, a: 1.0 },
            Color { r: 0.98, g: 0.72, b: 0.84, a: 1.0 },
        ),
        (_, true) => (
            Color { r: 0.14, g: 0.16, b: 0.20, a: 1.0 },
            Color { r: 0.06, g: 0.07, b: 0.10, a: 1.0 },
        ),
        (_, false) => (
            Color { r: 0.94, g: 0.95, b: 0.97, a: 1.0 },
            Color { r: 0.84, g: 0.87, b: 0.92, a: 1.0 },
        ),
    };
    el().size(44.0, 44.0)
        .radius(12.0)
        .gradient(top, bot)
        .border(1.0, Color::WHITE.alpha(0.35))
}
