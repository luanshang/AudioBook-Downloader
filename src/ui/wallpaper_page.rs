//! 「壁纸与液态玻璃工坊」页面：自定义动态/静态壁纸、实时玻璃模糊/透光/遮罩与强调色调节。

use crate::core::settings::THEME_PRESETS;
use crate::ui::glass::{ACCENT_PRESETS, GlassTheme, glass_badge, glass_card, glass_pill, glass_row};
use crate::ui::scrollable_box;
use crate::ui::state::AppState;
use crate::ui::wallpaper::WALLPAPER_PRESETS;
use rune::{Color, ColorScheme, Cursor, El, FileDialogOptions, TextStyle, Tx, col, el, row, text};
use rune_kit::{Kit, Slider};

pub fn view(s: &AppState, k: &Kit, g: &GlassTheme) -> El {
    // 顶部：主题预设一键切换画廊（默认「3D 液态玻璃」，复刻示例图视觉效果）
    let mut theme_preset_list = col().w_full().gap(8.0);
    for p in THEME_PRESETS.iter() {
        let active = s.config.theme_preset == p.id;
        let pid = p.id;
        theme_preset_list = theme_preset_list.child(
            glass_row(g, active)
                .key(format!("theme-preset-{pid}"))
                .w_full()
                .padding(10.0)
                .gap(10.0)
                .center_y()
                .cursor(Cursor::Pointer)
                .on_press_tx(move |s: &mut AppState, tx: &mut Tx| s.apply_theme_preset(pid, tx))
                .child(theme_preset_swatch(pid))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(3.0)
                        .child(
                            row()
                                .center_y()
                                .gap(6.0)
                                .child(
                                    text(p.name)
                                        .font(TextStyle::new(13.0, 600.0))
                                        .color(g.text_primary),
                                )
                                .child(if active {
                                    glass_badge(g, "使用中", Some(g.accent))
                                } else {
                                    el()
                                }),
                        )
                        .child(
                            text(p.desc)
                                .font(TextStyle::new(11.0, 400.0))
                                .color(g.text_secondary)
                                .wrap()
                                .w_full(),
                        ),
                ),
        );
    }

    let theme_presets_card = glass_card(g)
        .key("wp-theme-presets-card")
        .w_full()
        .gap(10.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    text("主题预设（一键切换风格）")
                        .font(TextStyle::new(14.5, 600.0))
                        .color(g.text_primary),
                )
                .child(if s.config.theme_preset == "custom" {
                    glass_badge(g, "自定义微调中", Some(g.warning))
                } else {
                    glass_badge(g, "已同步", Some(g.success))
                }),
        )
        .child(theme_preset_list);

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
                                    g.accent_contrast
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
                                    g.accent_contrast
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

    let left_content = col()
        .w_full()
        .gap(12.0)
        .pb(4.0)
        .child(theme_presets_card)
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

    let left_col = el()
        .grow(1.25)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .child(scrollable_box("wp-left-scroll", k, left_content));

    // 右侧：Prism 主题切换 + 6 套校准强调色 + 侧栏玻璃材质微调
    let mut swatches = col().w_full().gap(8.0);
    for (row_idx, chunk) in ACCENT_PRESETS.chunks(3).enumerate() {
        let mut r = row().w_full().gap(8.0);
        for (col_idx, (name, color)) in chunk.iter().enumerate() {
            let idx = row_idx * 3 + col_idx;
            let active = s.config.accent_index == idx;
            r = r.child(
                glass_row(g, active)
                    .key(format!("accent-{idx}"))
                    .grow(1.0)
                    .h(36.0)
                    .px(10.0)
                    .gap(8.0)
                    .center_y()
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| s.set_accent_index(idx))
                    .child(
                        el().size(16.0, 16.0)
                            .radius(8.0)
                            .fill(*color)
                            .border(
                                if active { 2.0 } else { 1.0 },
                                if active { Color::WHITE } else { g.rim_subtle },
                            ),
                    )
                    .child(
                        text(*name)
                            .font(TextStyle::new(11.5, if active { 600.0 } else { 500.0 }))
                            .color(if active { g.text_primary } else { g.text_secondary })
                            .truncate(),
                    ),
            );
        }
        swatches = swatches.child(r);
    }

    let bg_mode_pills = row()
        .w_full()
        .gap(8.0)
        .child(
            glass_pill(g, s.appearance == ColorScheme::Dark)
                .grow(1.0)
                .on_press_tx(|s: &mut AppState, tx: &mut Tx| s.set_appearance(ColorScheme::Dark, tx))
                .child(
                    text("Obsidian 暗色")
                        .font(TextStyle::new(12.0, 600.0))
                        .color(if s.appearance == ColorScheme::Dark { g.accent_contrast } else { g.text_primary }),
                ),
        )
        .child(
            glass_pill(g, s.appearance == ColorScheme::Light)
                .grow(1.0)
                .on_press_tx(|s: &mut AppState, tx: &mut Tx| s.set_appearance(ColorScheme::Light, tx))
                .child(
                    text("Porcelain 浅色")
                        .font(TextStyle::new(12.0, 600.0))
                        .color(if s.appearance == ColorScheme::Light { g.accent_contrast } else { g.text_primary }),
                ),
        )
        .child(
            glass_pill(g, s.appearance == ColorScheme::System)
                .grow(1.0)
                .on_press_tx(|s: &mut AppState, tx: &mut Tx| s.set_appearance(ColorScheme::System, tx))
                .child(
                    text("跟随系统")
                        .font(TextStyle::new(12.0, 600.0))
                        .color(if s.appearance == ColorScheme::System { g.accent_contrast } else { g.text_primary }),
                ),
        );

    let is_liquid = s.config.glass_material != "acrylic";
    let material_pills = row()
        .w_full()
        .gap(8.0)
        .child(
            glass_pill(g, is_liquid)
                .key("material-liquid-glass")
                .grow(1.0)
                .h(34.0)
                .on_press(|s: &mut AppState| s.set_glass_material("liquid_glass"))
                .child(
                    text("3D 液态玻璃")
                        .font(TextStyle::new(12.0, 600.0))
                        .color(if is_liquid { g.accent_contrast } else { g.text_primary }),
                ),
        )
        .child(
            glass_pill(g, !is_liquid)
                .key("material-acrylic")
                .grow(1.0)
                .h(34.0)
                .on_press(|s: &mut AppState| s.set_glass_material("acrylic"))
                .child(
                    text("亚克力磨砂")
                        .font(TextStyle::new(12.0, 600.0))
                        .color(if !is_liquid { g.accent_contrast } else { g.text_primary }),
                ),
        );

    let is_transparent_backdrop = s.config.glass_backdrop != "system";
    let backdrop_pills = row()
        .w_full()
        .gap(8.0)
        .child(
            glass_pill(g, !is_transparent_backdrop)
                .key("backdrop-system")
                .grow(1.0)
                .h(32.0)
                .on_press_tx(|s: &mut AppState, tx: &mut Tx| s.set_glass_backdrop("system", tx))
                .child(
                    text("系统")
                        .font(TextStyle::new(12.0, 600.0))
                        .color(if !is_transparent_backdrop { g.accent_contrast } else { g.text_primary }),
                ),
        )
        .child(
            glass_pill(g, is_transparent_backdrop)
                .key("backdrop-transparent")
                .grow(1.0)
                .h(32.0)
                .on_press_tx(|s: &mut AppState, tx: &mut Tx| s.set_glass_backdrop("transparent", tx))
                .child(
                    text("透明")
                        .font(TextStyle::new(12.0, 600.0))
                        .color(if is_transparent_backdrop { g.accent_contrast } else { g.text_primary }),
                ),
        );

    let win_styles: [(&str, &str, &str); 4] = [
        ("acrylic", "Acrylic (亚克力)", "Windows 11 原生亚克力半透明毛玻璃背景。"),
        (
            "accent",
            "Accent Blur (实验性)",
            "让背景保持通透模糊，即使窗口未聚焦也会持续显示。",
        ),
        ("mica", "Mica (云母)", "以桌面壁纸色彩着色的不透明背景。"),
        ("mica-alt", "Mica Alt (云母变体)", "以桌面壁纸色彩着色的不透明背景。"),
    ];
    let cur_win_style = s.config.windows_backdrop_style.as_str();
    let windows_style_block = if !is_transparent_backdrop {
        let mut style_list = col().w_full().gap(6.0);
        for (sid, sname, sdesc) in win_styles {
            let active = cur_win_style == sid
                || (sid == "acrylic" && !matches!(cur_win_style, "accent" | "mica" | "mica-alt"));
            style_list = style_list.child(
                glass_row(g, active)
                    .key(format!("win-style-{sid}"))
                    .w_full()
                    .px(10.0)
                    .py(8.0)
                    .gap(4.0)
                    .cursor(Cursor::Pointer)
                    .on_press_tx(move |s: &mut AppState, tx: &mut Tx| {
                        s.set_windows_backdrop_style(sid, tx);
                    })
                    .child(
                        col()
                            .w_full()
                            .gap(2.0)
                            .child(
                                row()
                                    .w_full()
                                    .center_y()
                                    .justify_between()
                                    .child(
                                        text(sname)
                                            .font(TextStyle::new(12.5, if active { 600.0 } else { 500.0 }))
                                            .color(g.text_primary),
                                    )
                                    .child(if active {
                                        glass_badge(g, "当前", Some(g.accent))
                                    } else {
                                        el()
                                    }),
                            )
                            .child(
                                text(sdesc)
                                    .font(TextStyle::new(11.0, 400.0))
                                    .color(g.text_muted)
                                    .wrap()
                                    .w_full(),
                            ),
                    ),
            );
        }
        col()
            .w_full()
            .gap(6.0)
            .child(
                text("Windows 玻璃样式")
                    .font(TextStyle::new(13.0, 600.0))
                    .color(g.text_primary),
            )
            .child(style_list)
    } else {
        el()
    };

    let bg_img_label = if s.config.wallpaper_mode == "image" && !s.config.wallpaper_image_path.is_empty() {
        std::path::Path::new(&s.config.wallpaper_image_path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&s.config.wallpaper_image_path)
            .to_string()
    } else {
        "尚未选择图片".to_string()
    };

    let bg_image_row = row()
        .w_full()
        .center_y()
        .gap(8.0)
        .child(
            text(bg_img_label)
                .font(TextStyle::new(12.0, 400.0))
                .color(if s.config.wallpaper_mode == "image" && !s.config.wallpaper_image_path.is_empty() {
                    g.text_primary
                } else {
                    g.text_muted
                })
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
        .child(
            glass_pill(g, false)
                .key("bg-glass-pick-image")
                .h(30.0)
                .px(12.0)
                .on_press_tx(|_: &mut AppState, tx: &mut Tx| {
                    let opts = FileDialogOptions {
                        title: "选择背景图片".into(),
                        ..Default::default()
                    }
                    .filter("图片文件", &["png", "jpg", "jpeg", "webp"]);
                    tx.open_file(opts, |s: &mut AppState, res, _| {
                        if let Ok(Some(path)) = res {
                            s.load_custom_image_wallpaper(path.to_string_lossy().to_string(), true);
                        }
                    });
                })
                .child(
                    text("选择图片...")
                        .font(TextStyle::new(12.0, 500.0))
                        .color(g.text_primary),
                ),
        )
        .child(if s.config.wallpaper_mode == "image" && !s.config.wallpaper_image_path.is_empty() {
            glass_pill(g, false)
                .key("bg-glass-clear-image")
                .h(30.0)
                .px(10.0)
                .on_press(|s: &mut AppState| s.clear_wallpaper_image())
                .child(
                    text("移除")
                        .font(TextStyle::new(11.5, 500.0))
                        .color(g.text_secondary),
                )
        } else {
            el()
        });

    let controls_inner = col()
        .w_full()
        .gap(14.0)
        .pb(6.0)
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(
                    text("玻璃背景")
                        .font(TextStyle::new(13.0, 600.0))
                        .color(g.text_primary),
                )
                .child(backdrop_pills)
                .child(
                    text(if is_transparent_backdrop {
                        "完全透明模式：直接透出桌面，通过下方「玻璃」滑动条调节暗色/浅色阴影浓度与文字可视度。"
                    } else {
                        "系统材质模式：由 Windows 原生提供毛玻璃或云母背景，可在下方切换 4 种 Windows 玻璃样式。"
                    })
                    .font(TextStyle::new(11.0, 400.0))
                    .color(g.text_muted)
                    .wrap()
                    .w_full(),
                ),
        )
        .child(windows_style_block)
        .child(
            slider_row(
                g,
                k,
                "玻璃",
                &format!("{:.0}", s.config.window_opacity * 100.0),
                Slider::new("window-opacity-slider", s.config.window_opacity * 100.0)
                    .range(0.0..=100.0)
                    .width(260.0)
                    .label("玻璃")
                    .hide_label()
                    .on_change(|s: &mut AppState, v, done| s.set_window_opacity(v / 100.0, done))
                    .build(k),
            ),
        )
        .child(
            slider_row(
                g,
                k,
                "深度",
                &format!("{:.0}", s.config.glass_blur),
                Slider::new("glass-blur-slider", s.config.glass_blur)
                    .range(0.0..=100.0)
                    .width(260.0)
                    .label("深度")
                    .hide_label()
                    .on_change(|s: &mut AppState, v, done| s.set_glass_blur(v, done))
                    .build(k),
            ),
        )
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(
                    text("背景图片")
                        .font(TextStyle::new(13.0, 600.0))
                        .color(g.text_primary),
                )
                .child(bg_image_row),
        )
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(
                    text("深浅主题")
                        .font(TextStyle::new(13.0, 600.0))
                        .color(g.text_primary),
                )
                .child(bg_mode_pills),
        )
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(
                    text("页面玻璃材质")
                        .font(TextStyle::new(13.0, 600.0))
                        .color(g.text_primary),
                )
                .child(material_pills),
        )
        .child(
            slider_row(
                g,
                k,
                "壁纸柔光遮罩",
                &format!("{:.0}%", s.config.wallpaper_dim * 100.0),
                Slider::new("wp-dim-slider", s.config.wallpaper_dim)
                    .range(0.0..=0.65)
                    .width(260.0)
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
        .min_w(0.0)
        .h_full()
        .child(
            text("背景和玻璃")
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
            Color { r: 76.0 / 255.0, g: 118.0 / 255.0, b: 162.0 / 255.0, a: 1.0 },
            Color { r: 160.0 / 255.0, g: 100.0 / 255.0, b: 70.0 / 255.0, a: 1.0 },
        ),
        (0, false) => (
            Color { r: 223.0 / 255.0, g: 173.0 / 255.0, b: 140.0 / 255.0, a: 1.0 },
            Color { r: 239.0 / 255.0, g: 233.0 / 255.0, b: 228.0 / 255.0, a: 1.0 },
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

fn theme_preset_swatch(id: &str) -> El {
    let (top, bot, dot) = match id {
        "liquid_glass_3d" => (
            Color { r: 0.18, g: 0.34, b: 0.56, a: 1.0 },
            Color { r: 0.24, g: 0.18, b: 0.18, a: 1.0 },
            Color { r: 183.0 / 255.0, g: 234.0 / 255.0, b: 212.0 / 255.0, a: 1.0 },
        ),
        "obsidian_prism" => (
            Color { r: 0.34, g: 0.24, b: 0.72, a: 1.0 },
            Color { r: 0.14, g: 0.10, b: 0.26, a: 1.0 },
            Color { r: 142.0 / 255.0, g: 140.0 / 255.0, b: 1.0, a: 1.0 },
        ),
        "aurora_ocean" => (
            Color { r: 0.14, g: 0.44, b: 0.78, a: 1.0 },
            Color { r: 0.06, g: 0.20, b: 0.28, a: 1.0 },
            Color { r: 79.0 / 255.0, g: 211.0 / 255.0, b: 238.0 / 255.0, a: 1.0 },
        ),
        "porcelain_light" => (
            Color { r: 0.88, g: 0.92, b: 0.97, a: 1.0 },
            Color { r: 0.94, g: 0.89, b: 0.86, a: 1.0 },
            Color { r: 0.15, g: 0.15, b: 0.17, a: 1.0 },
        ),
        _ => (
            Color { r: 0.18, g: 0.20, b: 0.24, a: 1.0 },
            Color { r: 0.10, g: 0.12, b: 0.16, a: 1.0 },
            Color { r: 47.0 / 255.0, g: 196.0 / 255.0, b: 137.0 / 255.0, a: 1.0 },
        ),
    };
    row()
        .size(40.0, 40.0)
        .center()
        .radius(12.0)
        .gradient(top, bot)
        .border_gradient(1.25, Color::WHITE.alpha(0.55), Color::WHITE.alpha(0.15))
        .child(
            el().size(12.0, 12.0)
                .radius(6.0)
                .fill(dot)
                .border(1.0, Color::WHITE.alpha(0.65)),
        )
}
