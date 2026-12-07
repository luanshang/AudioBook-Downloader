//! Prism 风格无边框主壳层（Direction A · Obsidian Glass / Porcelain Light）：
//! - 全屏环境光画布 / 自定义壁纸底层
//! - 左侧 224px 悬浮磨砂玻璃侧栏（品牌标题、分组导航与计数、实时播放状态卡、底部快捷工具）
//! - 右侧高对比实色内容 Sheet（顶部 48px 可拖拽工具栏 + Windows 窗口控件 + 主页面内容）
//! - 右下角自动消失且可复制的悬浮玻璃 Toast 提示
//! - 首次启动版权与免责声明弹窗

use crate::ui::glass::{GlassTheme, equalizer_bars, glass_badge, glass_squircle};
use crate::ui::state::{AppState, NavPage, SettingsCategory};
use crate::ui::{
    DISCLAIMER_SHORT, bookshelf, fmt_duration, lrts, overview, qidian, settings, svg_icon,
    wallpaper, ximalaya,
};
use rune::tok::motion;
use rune::{
    Color, ColorScheme, Cursor, Cx, El, Image, TextStyle, Transition, Tx, col, el, row, text,
};
use rune_kit::{Button, ButtonVariant, Dialog, Kit};

pub fn view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let dark = match s.appearance {
        ColorScheme::System => cx.system_dark(),
        ColorScheme::Light => false,
        ColorScheme::Dark => true,
    };
    let maximized = cx.is_maximized();
    cx.press_cursor(Cursor::Pointer);

    let g = GlassTheme::from_state(s, dark);
    let mut k = Kit::neutral(dark);
    k.c.bg_accent = g.accent_solid;
    k.c.border_focus = g.accent;

    let mut layer = Vec::new();
    let icons = s.icons.as_ref();

    // ===================================================================== //
    // 1. 左侧悬浮磨砂玻璃侧栏（Prism Sidebar）
    // ===================================================================== //
    let brand_icon = if let Some(icon) = icons.map(|i| &i.app_icon) {
        row()
            .size(30.0, 30.0)
            .center()
            .radius(8.0)
            .fill(crate::ui::glass::rgb(26, 28, 38))
            .border(1.0, Color::WHITE.alpha(0.16))
            .shadow(2.0, 8.0, g.shadow_card)
            .child(el().size(24.0, 24.0).radius(6.0).pixels(icon.pixels()))
    } else {
        el().size(28.0, 28.0)
            .radius(8.0)
            .center()
            .fill(g.accent_solid)
            .border(1.0, Color::WHITE.alpha(0.25))
            .child(text("♪").font(TextStyle::new(14.0, 700.0)).color(g.accent_contrast))
    };

    let brand = row()
        .key("brand")
        .w_full()
        .h(52.0)
        .px(14.0)
        .center_y()
        .gap(10.0)
        .window_drag()
        .child(brand_icon)
        .child(
            text("有声书下载器")
                .font(TextStyle::new(14.5, 650.0))
                .color(g.text_primary)
                .grow(1.0)
                .truncate(),
        )
        .child(
            text(concat!("v", env!("CARGO_PKG_VERSION")))
                .font(TextStyle::new(10.5, 500.0).features("'tnum' 1"))
                .color(g.text_muted),
        );

    let nav_col = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .px(8.0)
        .gap(2.0)
        .child(side_section(&g, "音频库"))
        .child(side_nav_item(
            s,
            &g,
            &k,
            NavPage::Overview,
            "概览",
            None,
            "✦",
            "nav-overview",
            (s.local_audio_count > 0).then_some(s.local_audio_count),
        ))
        .child(side_nav_item(
            s,
            &g,
            &k,
            NavPage::Bookshelf,
            "我的书架",
            None,
            "★",
            "nav-bookshelf",
            (!s.config.bookshelf.is_empty()).then_some(s.config.bookshelf.len()),
        ))
        .child(side_section(&g, "在线平台"))
        .child(side_nav_item(
            s,
            &g,
            &k,
            NavPage::Lrts,
            "懒人听书",
            icons.map(|i| &i.lrts),
            "懒",
            "nav-lrts",
            (!s.lrts_tracks.is_empty()).then_some(s.lrts_tracks.len()),
        ))
        .child(side_nav_item(
            s,
            &g,
            &k,
            NavPage::Ximalaya,
            "喜马拉雅",
            icons.map(|i| &i.ximalaya),
            "喜",
            "nav-ximalaya",
            (!s.xm_tracks.is_empty()).then_some(s.xm_tracks.len()),
        ))
        .child(side_nav_item(
            s,
            &g,
            &k,
            NavPage::Qidian,
            "起点听书",
            icons.map(|i| &i.qidian),
            "起",
            "nav-qidian",
            (!s.qd_chapters.is_empty()).then_some(s.qd_chapters.len()),
        ))
        .child(side_section(&g, "工具与外观"))
        .child(side_settings_shortcut(
            s,
            &g,
            SettingsCategory::Wallpaper,
            "◐",
            "壁纸与外观",
            "nav-wallpaper-shortcut",
        ))
        .child(side_nav_item(
            s,
            &g,
            &k,
            NavPage::Settings,
            "系统设置",
            icons.map(|i| &i.settings),
            "⚙",
            "nav-settings",
            None,
        ));

    // Prism 侧栏底部实时状态卡（.speedcard 风格）
    let status_card = build_sidebar_status_card(s, &g);

    // 侧栏底栏快捷按钮（主题切换 / 壁纸切换 / 打开下载目录）
    let side_foot = row()
        .w_full()
        .px(8.0)
        .pb(8.0)
        .gap(6.0)
        .center_y()
        .child(
            glass_squircle(&g, 30.0)
                .key("theme-toggle")
                .label(if dark { "切换瓷白浅色主题" } else { "切换黑曜石暗色主题" })
                .on_press_tx(move |s: &mut AppState, tx: &mut Tx| s.toggle_dark(dark, tx))
                .child(
                    text(if dark { "☀" } else { "☾" })
                        .font(TextStyle::new(13.0, 600.0))
                        .color(g.text_primary),
                ),
        )
        .child(
            glass_squircle(&g, 30.0)
                .key("quick-wp-cycle")
                .label("切换环境光预设")
                .on_press(|s: &mut AppState| s.cycle_wallpaper_preset())
                .child(text("✦").font(TextStyle::new(13.0, 600.0)).color(g.accent)),
        )
        .child(
            glass_squircle(&g, 30.0)
                .key("quick-open-dir")
                .label("打开下载目录")
                .on_press_tx(|s: &mut AppState, tx: &mut Tx| s.open_download_dir("", tx))
                .child(text("↗").font(TextStyle::new(13.0, 600.0)).color(g.text_primary)),
        )
        .child(el().grow(1.0))
        .child(
            text(if dark { "Obsidian" } else { "Porcelain" })
                .font(TextStyle::new(10.5, 500.0))
                .color(g.text_muted),
        );

    let sidebar = col()
        .key("prism-sidebar")
        .w(224.0)
        .h_full()
        .min_h(0.0)
        .radius(14.0)
        .backdrop_blur(g.blur)
        .fill(g.glass_sidebar)
        .border_gradient(1.0, g.rim_top, g.rim_bottom)
        .shadow(8.0, 26.0, g.shadow_card)
        .child(brand)
        .child(nav_col)
        .child(status_card)
        .child(side_foot);

    // ===================================================================== //
    // 2. 右侧高对比实色内容 Sheet（Prism Content Sheet）
    // ===================================================================== //
    let (page_title, page_sub) = match s.page {
        NavPage::Overview => (
            "概览仪表盘".to_string(),
            format!("本地 {} 个音频 · {} 条缓存", s.local_audio_count, s.cache_entries),
        ),
        NavPage::Bookshelf => (
            "我的书架".to_string(),
            format!("已收藏 {} 本有声专辑", s.config.bookshelf.len()),
        ),
        NavPage::Lrts => {
            let mode = if s.config.lrts_mode == "wechat" {
                "微信模式"
            } else {
                "App 模式"
            };
            (
                "懒人听书".to_string(),
                if s.lrts_tracks.is_empty() {
                    mode.to_string()
                } else {
                    format!("{mode} · 已加载 {} 集", s.lrts_tracks.len())
                },
            )
        }
        NavPage::Ximalaya => (
            "喜马拉雅".to_string(),
            if s.xm_tracks.is_empty() {
                "专辑链接或 ID 解析".into()
            } else {
                format!("已加载 {} 集", s.xm_tracks.len())
            },
        ),
        NavPage::Qidian => (
            "起点听书".to_string(),
            if s.qd_chapters.is_empty() {
                "书籍搜索与试听".into()
            } else {
                format!("已加载 {} 章", s.qd_chapters.len())
            },
        ),
        NavPage::Settings => (
            "设置".to_string(),
            match s.settings_cat {
                SettingsCategory::General => "通用设置与音频转码",
                SettingsCategory::Wallpaper => "主题、强调色与动态壁纸",
                SettingsCategory::Disclaimer => "版权与免责声明",
                SettingsCategory::About => "关于应用与架构",
            }
            .to_string(),
        ),
    };

    let win_controls = row()
        .key("win-controls")
        .center_y()
        .h_full()
        .gap(2.0)
        .child(win_btn(
            &g,
            "win-minimize",
            win_icon_minimize(&g),
            "最小化",
            false,
            |_, tx| tx.minimize(),
        ))
        .child(win_btn(
            &g,
            "win-maximize",
            win_icon_maximize(&g, maximized),
            if maximized { "还原" } else { "最大化" },
            false,
            |_, tx| tx.toggle_maximized(),
        ))
        .child(win_btn(
            &g,
            "win-close",
            win_icon_close(&g),
            "关闭窗口",
            true,
            |_, tx| tx.close_window(),
        ));

    let sheet_header = row()
        .key("frameless-titlebar")
        .w_full()
        .h(48.0)
        .pl(18.0)
        .pr(6.0)
        .center_y()
        .gap(10.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], g.divider)
        .window_drag()
        .child(
            text(&page_title)
                .font(TextStyle::new(15.5, 650.0))
                .color(g.text_primary),
        )
        .child(
            text("·")
                .font(TextStyle::new(14.0, 600.0))
                .color(g.text_muted),
        )
        .child(
            text(&page_sub)
                .font(TextStyle::new(12.0, 400.0))
                .color(g.text_muted)
                .truncate(),
        )
        .child(el().grow(1.0))
        .child(win_controls);

    let page_el = match s.page {
        NavPage::Overview => overview::view(s, &k, &g),
        NavPage::Bookshelf => bookshelf::view(s, &k, &g),
        NavPage::Lrts => lrts::view(s, &k, &g, &mut layer),
        NavPage::Ximalaya => ximalaya::view(s, &k, &g, &mut layer),
        NavPage::Qidian => qidian::view(s, &k, &g, &mut layer),
        NavPage::Settings => settings::view(s, &k, &g, &mut layer),
    }
    .transition(Transition::blur_replace());

    let content_sheet = col()
        .key("prism-sheet")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .radius(12.0)
        .fill(g.sheet_bg)
        .border(1.0, g.rim_subtle)
        .shadow(6.0, 22.0, g.shadow_card)
        .child(sheet_header)
        .child(
            col()
                .grow(1.0)
                .w_full()
                .min_h(0.0)
                .padding(12.0)
                .child(page_el),
        );

    // ===================================================================== //
    // 3. 首次启动免责声明弹窗
    // ===================================================================== //
    if s.show_disclaimer_modal {
        let body = col()
            .w_full()
            .px(20.0)
            .pb(20.0)
            .gap(16.0)
            .child(
                text(DISCLAIMER_SHORT)
                    .font(k.ty.ui)
                    .color(k.c.text_base)
                    .wrap()
                    .w_full(),
            )
            .child(
                row()
                    .w_full()
                    .justify_end()
                    .gap(8.0)
                    .child(
                        Button::new("退出")
                            .variant(ButtonVariant::Outline)
                            .on_press(|_: &mut AppState| std::process::exit(0))
                            .build(&k)
                            .key("disclaimer-exit"),
                    )
                    .child(
                        Button::new("我已阅读并同意")
                            .variant(ButtonVariant::Contrast)
                            .on_press(|s: &mut AppState| s.acknowledge_disclaimer())
                            .build(&k)
                            .key("disclaimer-accept"),
                    ),
            );

        Dialog::new("disclaimer", "版权与免责声明")
            .open(true)
            .width(520.0)
            .fit()
            .click_outside(false)
            .close_button(false)
            .child(body)
            .build(&k, &mut layer);
    }

    // ===================================================================== //
    // 4. Prism 右下角悬浮玻璃 Toast（自动消失 + 可选中/一键复制）
    // ===================================================================== //
    if let Some(toast) = &s.toast {
        let dot_color = if toast.is_error { g.danger } else { g.accent };
        let border_top = if toast.is_error {
            g.danger.alpha(0.55)
        } else {
            g.rim_top
        };
        let copy_label = if toast.copied { "✓ 已复制" } else { "复制" };
        let toast_el = row()
            .key(format!("toast-{}", toast.id))
            .pin(None, Some(22.0), None, Some(72.0))
            .w(400.0)
            .px(12.0)
            .py(10.0)
            .gap(10.0)
            .center_y()
            .radius(12.0)
            .backdrop_blur(g.blur)
            .fill(g.glass_strong)
            .border_gradient(1.0, border_top, g.rim_bottom)
            .shadow(8.0, 26.0, g.shadow_card)
            .transition(Transition::slide())
            .child(
                row()
                    .size(28.0, 28.0)
                    .center()
                    .radius(8.0)
                    .fill(dot_color.alpha(0.16))
                    .child(
                        text(if toast.is_error { "!" } else { "✓" })
                            .font(TextStyle::new(13.0, 700.0))
                            .color(dot_color),
                    ),
            )
            .child(
                text(&toast.message)
                    .font(TextStyle::new(12.5, 500.0))
                    .color(g.text_primary)
                    .selectable(true)
                    .wrap()
                    .grow(1.0)
                    .min_w(0.0),
            )
            .child(
                row()
                    .key("toast-copy")
                    .role("button")
                    .label("复制消息内容")
                    .h(26.0)
                    .px(9.0)
                    .center()
                    .radius(7.0)
                    .fill(if toast.copied { g.accent_solid } else { g.surface_pill })
                    .hover(if toast.copied { g.accent_solid } else { g.surface_row_hover })
                    .border(1.0, g.rim_subtle)
                    .cursor(Cursor::Pointer)
                    .motion(motion::SNAPPY)
                    .on_press_tx(|s: &mut AppState, tx: &mut Tx| s.copy_toast(tx))
                    .child(
                        text(copy_label)
                            .font(TextStyle::new(11.0, 600.0))
                            .color(if toast.copied { g.accent_contrast } else { g.text_primary }),
                    ),
            )
            .child(
                row()
                    .key("toast-close")
                    .role("button")
                    .label("关闭提示")
                    .size(24.0, 24.0)
                    .center()
                    .radius(7.0)
                    .fill(Color::TRANSPARENT)
                    .hover(g.surface_row_hover)
                    .cursor(Cursor::Pointer)
                    .motion(motion::SNAPPY)
                    .on_press(|s: &mut AppState| s.dismiss_toast())
                    .child(text("✕").font(TextStyle::new(11.0, 500.0)).color(g.text_muted)),
            );
        layer.push(toast_el);
    }

    // ===================================================================== //
    // 5. 组合：底层环境光画布 + 8px 间距双栏壳层
    // ===================================================================== //
    let foreground = row()
        .key("glass-shell")
        .w_full()
        .h_full()
        .min_h(0.0)
        .padding(8.0)
        .gap(8.0)
        .child(sidebar)
        .child(content_sheet);

    let root_canvas = el()
        .key("app-root")
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(wallpaper::view(s, dark))
        .child(foreground);

    rune_kit::root(root_canvas, layer)
}

fn side_section(g: &GlassTheme, label: &str) -> El {
    row()
        .w_full()
        .pt(12.0)
        .pb(4.0)
        .px(10.0)
        .child(
            text(label)
                .font(TextStyle::new(10.5, 600.0))
                .color(g.text_muted),
        )
}

#[allow(clippy::too_many_arguments)]
fn side_nav_item(
    s: &AppState,
    g: &GlassTheme,
    k: &Kit,
    page: NavPage,
    label: &str,
    icon: Option<&Image>,
    fallback: &str,
    key: &str,
    count: Option<usize>,
) -> El {
    let active = s.page == page
        && !(page == NavPage::Settings && s.settings_cat == SettingsCategory::Wallpaper);
    let bg = if active { g.accent_soft } else { Color::TRANSPARENT };
    let border = if active { g.accent_border } else { Color::TRANSPARENT };

    let mut item = row()
        .key(key)
        .role("tab")
        .label(label)
        .w_full()
        .h(34.0)
        .px(10.0)
        .gap(9.0)
        .center_y()
        .radius(8.0)
        .fill(bg)
        .hover(if active { g.accent_solid.alpha(0.22) } else { g.surface_row_hover })
        .border(1.0, border)
        .cursor(Cursor::Pointer)
        .motion(motion::SNAPPY)
        .on_press(move |s: &mut AppState| {
            s.page = page;
            if page == NavPage::Settings && s.settings_cat == SettingsCategory::Wallpaper {
                s.settings_cat = SettingsCategory::General;
            }
            s.open_select = None;
        });

    if let Some(img) = icon {
        item = item.child(svg_icon(Some(img), 15.0, fallback, k));
    } else {
        item = item.child(
            row()
                .size(16.0, 16.0)
                .center()
                .child(
                    text(fallback)
                        .font(TextStyle::new(12.5, 600.0))
                        .color(if active { g.accent } else { g.text_secondary }),
                ),
        );
    }

    item = item.child(
        text(label)
            .font(TextStyle::new(13.0, if active { 600.0 } else { 500.0 }))
            .color(if active { g.text_primary } else { g.text_secondary })
            .grow(1.0)
            .truncate(),
    );

    if let Some(n) = count {
        item = item.child(
            text(n.to_string())
                .font(TextStyle::new(11.0, 500.0).features("'tnum' 1"))
                .color(if active { g.accent } else { g.text_muted }),
        );
    }

    item
}

fn side_settings_shortcut(
    s: &AppState,
    g: &GlassTheme,
    cat: SettingsCategory,
    glyph: &str,
    label: &str,
    key: &str,
) -> El {
    let active = s.page == NavPage::Settings && s.settings_cat == cat;
    let bg = if active { g.accent_soft } else { Color::TRANSPARENT };
    let border = if active { g.accent_border } else { Color::TRANSPARENT };
    row()
        .key(key)
        .role("tab")
        .label(label)
        .w_full()
        .h(34.0)
        .px(10.0)
        .gap(9.0)
        .center_y()
        .radius(8.0)
        .fill(bg)
        .hover(if active { g.accent_solid.alpha(0.22) } else { g.surface_row_hover })
        .border(1.0, border)
        .cursor(Cursor::Pointer)
        .motion(motion::SNAPPY)
        .on_press(move |s: &mut AppState| {
            s.page = NavPage::Settings;
            s.settings_cat = cat;
            s.open_select = None;
        })
        .child(
            row()
                .size(16.0, 16.0)
                .center()
                .child(
                    text(glyph)
                        .font(TextStyle::new(13.0, 600.0))
                        .color(if active { g.accent } else { g.text_secondary }),
                ),
        )
        .child(
            text(label)
                .font(TextStyle::new(13.0, if active { 600.0 } else { 500.0 }))
                .color(if active { g.text_primary } else { g.text_secondary })
                .grow(1.0)
                .truncate(),
        )
}

fn build_sidebar_status_card(s: &AppState, g: &GlassTheme) -> El {
    let has_track = !s.player.title.is_empty();
    let header = row()
        .w_full()
        .center_y()
        .justify_between()
        .child(
            text(if s.player.is_playing {
                "正在播放"
            } else if has_track {
                "已暂停"
            } else {
                "本地有声库"
            })
            .font(TextStyle::new(11.0, 600.0))
            .color(if s.player.is_playing { g.accent } else { g.text_muted }),
        )
        .child(equalizer_bars(g, s.player.is_playing, s.bg_phase));

    let body = if has_track {
        col()
            .w_full()
            .gap(6.0)
            .child(
                text(&s.player.title)
                    .font(TextStyle::new(12.5, 600.0))
                    .color(g.text_primary)
                    .w_full()
                    .truncate(),
            )
            .child(
                row()
                    .w_full()
                    .center_y()
                    .justify_between()
                    .child(
                        text(format!(
                            "{} / {}",
                            fmt_duration(s.player.position_sec as u64),
                            fmt_duration(s.player.duration_sec as u64)
                        ))
                        .font(TextStyle::new(11.0, 500.0).features("'tnum' 1"))
                        .color(g.text_muted),
                    )
                    .child(glass_badge(g, &format!("{:.1}x", s.player.rate), Some(g.accent))),
            )
    } else {
        col()
            .w_full()
            .gap(4.0)
            .child(
                text(format!("{} 个音频", s.local_audio_count))
                    .font(TextStyle::new(18.0, 600.0).features("'tnum' 1"))
                    .color(g.text_primary),
            )
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .child(
                        text(format!("书架 {} 本", s.config.bookshelf.len()))
                            .font(TextStyle::new(11.0, 400.0))
                            .color(g.text_muted),
                    )
                    .child(
                        text(format!("缓存 {} 条", s.cache_entries))
                            .font(TextStyle::new(11.0, 400.0))
                            .color(g.text_muted),
                    ),
            )
    };

    col()
        .key("sidebar-status-card")
        .mx(8.0)
        .mb(8.0)
        .padding(11.0)
        .gap(8.0)
        .radius(11.0)
        .fill(g.surface_sunken)
        .border(1.0, g.rim_subtle)
        .child(header)
        .child(body)
}

fn win_icon_minimize(g: &GlassTheme) -> El {
    el().size(11.0, 1.4)
        .radius(0.7)
        .fill(g.text_secondary)
}

fn win_icon_maximize(g: &GlassTheme, maximized: bool) -> El {
    let stroke = g.text_secondary;
    if maximized {
        el().size(12.0, 12.0)
            .child(
                el().size(8.5, 8.5)
                    .pin(None, Some(0.0), Some(0.0), None)
                    .radius(2.0)
                    .border(1.25, stroke.alpha(0.75)),
            )
            .child(
                el().size(8.5, 8.5)
                    .pin(Some(0.0), None, None, Some(0.0))
                    .radius(2.0)
                    .fill(g.sheet_bg)
                    .border(1.3, stroke),
            )
    } else {
        el().size(10.0, 10.0)
            .radius(2.2)
            .border(1.35, stroke)
    }
}

fn win_icon_close(g: &GlassTheme) -> El {
    text("×")
        .font(TextStyle::new(17.0, 400.0))
        .color(g.text_secondary)
}

fn win_btn(
    g: &GlassTheme,
    key: &'static str,
    icon_el: El,
    label: &'static str,
    danger: bool,
    on_press: fn(&mut AppState, &mut Tx),
) -> El {
    let hover_bg = if danger {
        Color { r: 0.90, g: 0.16, b: 0.22, a: 0.92 }
    } else {
        g.surface_row_hover
    };
    let press_bg = if danger {
        Color { r: 0.78, g: 0.10, b: 0.15, a: 0.96 }
    } else {
        g.accent_soft
    };
    row()
        .key(key)
        .role("button")
        .label(label)
        .size(38.0, 32.0)
        .center()
        .radius(8.0)
        .fill(Color::TRANSPARENT)
        .hover(hover_bg)
        .press(press_bg)
        .cursor(Cursor::Pointer)
        .motion(motion::SNAPPY)
        .on_press_tx(on_press)
        .child(icon_el)
}
