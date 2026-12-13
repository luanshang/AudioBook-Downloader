//! Prism 风格无边框主壳层（Direction A · Obsidian Glass / Porcelain Light）：
//! - 全屏环境光画布 / 自定义壁纸底层
//! - 左侧 224px 悬浮磨砂玻璃侧栏（品牌标题、分组导航与计数、实时播放状态卡、底部快捷工具）
//! - 右侧高对比实色内容 Sheet（顶部 48px 可拖拽工具栏 + Windows 窗口控件 + 主页面内容）
//! - 右下角自动消失且可复制的悬浮玻璃 Toast 提示
//! - 首次启动版权与免责声明弹窗

use crate::ui::glass::{
    GlassTheme, equalizer_bars, glass_badge, glass_modal_panel, glass_squircle, icon_book,
    icon_convert, icon_guide, icon_home, icon_import, icon_key, icon_moon, icon_sun,
};
use crate::ui::state::{AppState, NavPage};
use crate::ui::{
    DISCLAIMER_SHORT, bookshelf, convert, downloads, fmt_duration, guide, login_config, lrts,
    overview, qidian, scrollable_box, settings, svg_icon, wallpaper, ximalaya,
};
use rune::tok::motion;
use rune::{
    Color, ColorScheme, Cursor, Cx, El, Image, KeyEvent, PointerButton, TextStyle, Transition, Tx,
    col, el, row, text,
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
            .size(28.0, 28.0)
            .center()
            .child(el().size(26.0, 26.0).pixels(icon.pixels()))
    } else {
        row()
            .size(28.0, 28.0)
            .center()
            .child(text("♪").font(TextStyle::new(15.0, 700.0)).color(g.text_primary))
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
            "首页",
            None,
            "home",
            "nav-overview",
            None,
        ))
        .child(side_nav_item(
            s,
            &g,
            &k,
            NavPage::Bookshelf,
            "我的书架",
            None,
            "book",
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
        ));

    // Prism 侧栏底部实时状态卡（.speedcard 风格）
    let status_card = build_sidebar_status_card(s, &g);

    // 侧栏左下角（「下载进度」正上方）：「音频转码」独立页面入口
    let convert_active = s.page == NavPage::Convert;
    let side_convert = row()
        .w_full()
        .px(8.0)
        .pb(6.0)
        .child(
            row()
                .key("nav-convert")
                .role("tab")
                .label("音频转码")
                .w_full()
                .h(32.0)
                .px(10.0)
                .gap(8.0)
                .center_y()
                .radius(if g.is_liquid { 10.0 } else { 8.0 })
                .fill(if convert_active { g.accent_soft } else { g.surface_pill })
                .hover(g.surface_row_hover)
                .border(1.0, if convert_active { g.accent_border } else { g.rim_subtle })
                .cursor(Cursor::Pointer)
                .motion(motion::SNAPPY)
                .on_press(|s: &mut AppState| {
                    s.settings_open = false;
                    s.navigate_to(NavPage::Convert);
                })
                .child(icon_convert(
                    15.0,
                    if convert_active { g.accent } else { g.text_secondary },
                ))
                .child(
                    text("音频转码")
                        .font(TextStyle::new(12.5, if convert_active { 600.0 } else { 500.0 }))
                        .color(g.text_primary)
                        .grow(1.0),
                )
                .child(
                    text(if s.convert_running { "转换中" } else { "多格式" })
                        .font(TextStyle::new(10.0, 500.0))
                        .color(if s.convert_running { g.warning } else { g.text_muted }),
                ),
        );

    // 侧栏左下角（「登录配置」正上方）：「下载进度」独立页面入口
    let downloads_active = s.page == NavPage::Downloads;
    let active_dl_cnt = s
        .download_tasks
        .iter()
        .filter(|t| t.status == "下载中" || t.status.starts_with("转码"))
        .count();
    let failed_dl_cnt = s
        .download_tasks
        .iter()
        .filter(|t| t.status == "失败")
        .count();
    let dl_hint = if active_dl_cnt > 0 {
        format!("{active_dl_cnt} 进行中")
    } else if failed_dl_cnt > 0 {
        format!("{failed_dl_cnt} 失败")
    } else if !s.download_tasks.is_empty() {
        format!("{} 条", s.download_tasks.len())
    } else {
        "队列 · 报错".to_string()
    };
    let side_downloads = row()
        .w_full()
        .px(8.0)
        .pb(6.0)
        .child(
            row()
                .key("nav-downloads")
                .role("tab")
                .label("下载进度")
                .w_full()
                .h(32.0)
                .px(10.0)
                .gap(8.0)
                .center_y()
                .radius(if g.is_liquid { 10.0 } else { 8.0 })
                .fill(if downloads_active { g.accent_soft } else { g.surface_pill })
                .hover(g.surface_row_hover)
                .border(1.0, if downloads_active { g.accent_border } else { g.rim_subtle })
                .cursor(Cursor::Pointer)
                .motion(motion::SNAPPY)
                .on_press(|s: &mut AppState| {
                    s.settings_open = false;
                    s.navigate_to(NavPage::Downloads);
                })
                .child(icon_import(
                    15.0,
                    if downloads_active { g.accent } else { g.text_secondary },
                ))
                .child(
                    text("下载进度")
                        .font(TextStyle::new(12.5, if downloads_active { 600.0 } else { 500.0 }))
                        .color(g.text_primary)
                        .grow(1.0),
                )
                .child(
                    text(dl_hint)
                        .font(TextStyle::new(10.0, 500.0))
                        .color(if failed_dl_cnt > 0 {
                            g.danger
                        } else if active_dl_cnt > 0 {
                            g.warning
                        } else {
                            g.text_muted
                        }),
                ),
        );

    // 侧栏左下角（「使用说明」正上方）：「登录配置」快捷入口（智能解析 + 手动 JSON 键值对）
    let login_cfg_active = s.login_cfg_open;
    let side_login_cfg = row()
        .w_full()
        .px(8.0)
        .pb(6.0)
        .child(
            row()
                .key("nav-login-config")
                .role("button")
                .label("登录配置")
                .w_full()
                .h(32.0)
                .px(10.0)
                .gap(8.0)
                .center_y()
                .radius(if g.is_liquid { 10.0 } else { 8.0 })
                .fill(if login_cfg_active { g.accent_soft } else { g.surface_pill })
                .hover(g.surface_row_hover)
                .border(1.0, if login_cfg_active { g.accent_border } else { g.rim_subtle })
                .cursor(Cursor::Pointer)
                .motion(motion::SNAPPY)
                .on_press(|s: &mut AppState| {
                    s.settings_open = false;
                    s.open_login_config(None);
                })
                .child(icon_key(
                    15.0,
                    if login_cfg_active { g.accent } else { g.text_secondary },
                ))
                .child(
                    text("登录配置")
                        .font(TextStyle::new(12.5, if login_cfg_active { 600.0 } else { 500.0 }))
                        .color(g.text_primary)
                        .grow(1.0),
                )
                .child(
                    text("智能解析")
                        .font(TextStyle::new(10.0, 500.0))
                        .color(g.text_muted),
                ),
        );

    // 侧栏左下角（设置上方）：「使用说明」快捷入口（含手动抓包、AI 玩法与新手引导）
    let guide_active = s.page == NavPage::Guide;
    let side_guide = row()
        .w_full()
        .px(8.0)
        .pb(6.0)
        .child(
            row()
                .key("nav-guide")
                .role("tab")
                .label("使用说明")
                .w_full()
                .h(32.0)
                .px(10.0)
                .gap(8.0)
                .center_y()
                .radius(if g.is_liquid { 10.0 } else { 8.0 })
                .fill(if guide_active { g.accent_soft } else { g.surface_pill })
                .hover(g.surface_row_hover)
                .border(1.0, if guide_active { g.accent_border } else { g.rim_subtle })
                .cursor(Cursor::Pointer)
                .motion(motion::SNAPPY)
                .on_press(|s: &mut AppState| {
                    s.settings_open = false;
                    s.navigate_to(NavPage::Guide);
                })
                .child(icon_guide(
                    15.0,
                    if guide_active { g.accent } else { g.text_secondary },
                ))
                .child(
                    text("使用说明")
                        .font(TextStyle::new(12.5, if guide_active { 600.0 } else { 500.0 }))
                        .color(g.text_primary)
                        .grow(1.0),
                )
                .child(
                    text("抓包 · AI")
                        .font(TextStyle::new(10.0, 500.0))
                        .color(g.text_muted),
                ),
        );

    // 侧栏左下角：弹出式设置按钮 + 快捷主题切换
    let side_foot = row()
        .w_full()
        .px(8.0)
        .pb(8.0)
        .gap(6.0)
        .center_y()
        .child(
            row()
                .key("nav-settings")
                .role("button")
                .label("设置")
                .h(30.0)
                .px(10.0)
                .gap(6.0)
                .center_y()
                .radius(8.0)
                .fill(if s.settings_open { g.accent_soft } else { g.surface_pill })
                .hover(g.surface_row_hover)
                .border(1.0, if s.settings_open { g.accent_border } else { g.rim_subtle })
                .cursor(Cursor::Pointer)
                .motion(motion::SNAPPY)
                .on_press(|s: &mut AppState| {
                    s.settings_open = true;
                    s.open_select = None;
                })
                .child(svg_icon(icons.map(|i| &i.settings), 14.0, "⚙", &k))
                .child(
                    text("设置")
                        .font(TextStyle::new(12.0, 500.0))
                        .color(g.text_primary),
                ),
        )
        .child(el().grow(1.0))
        .child(
            glass_squircle(&g, 30.0)
                .key("theme-toggle")
                .label(if dark { "切换瓷白浅色主题" } else { "切换黑曜石暗色主题" })
                .on_press_tx(move |s: &mut AppState, tx: &mut Tx| s.toggle_dark(dark, tx))
                .child(if dark {
                    icon_sun(14.5, g.text_primary)
                } else {
                    icon_moon(14.5, g.text_primary)
                }),
        );

    let mut sidebar = col()
        .key("prism-sidebar")
        .w(224.0)
        .h_full()
        .min_h(0.0)
        .radius(g.sheet_radius)
        .backdrop_blur(g.sheet_blur)
        .fill(g.glass_sidebar)
        .border_gradient(g.rim_w, g.rim_top, g.rim_bottom)
        .shadow(8.0, 26.0, g.shadow_card);
    if g.is_liquid {
        sidebar = sidebar.child(
            el().pin(Some(18.0), Some(0.0), Some(18.0), None)
                .h(1.0)
                .fill(Color::WHITE.alpha(if g.dark { 0.36 } else { 0.92 })),
        );
    }
    let sidebar = sidebar
        .child(brand)
        .child(nav_col)
        .child(side_convert)
        .child(side_downloads)
        .child(side_login_cfg)
        .child(side_guide)
        .child(status_card)
        .child(side_foot);

    // ===================================================================== //
    // 2. 右侧高对比实色内容 Sheet（Prism Content Sheet）
    // ===================================================================== //
    let (page_title, page_sub) = match s.page {
        NavPage::Overview => (
            "首页".to_string(),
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
        NavPage::Convert => (
            "音频转码".to_string(),
            "MP3 / M4A / FLAC / WAV / WMA / AAC / OGG / OPUS 批量转换".to_string(),
        ),
        NavPage::Downloads => (
            "下载进度".to_string(),
            format!("实时队列与错误详情 · 共 {} 条记录", s.download_tasks.len()),
        ),
        NavPage::Guide => (
            "使用说明".to_string(),
            "快速上手 · 手动抓包步骤 · AI 协作提示词 · 新手引导".to_string(),
        ),
        NavPage::Settings => (
            "首页".to_string(),
            format!("本地 {} 个音频 · {} 条缓存", s.local_audio_count, s.cache_entries),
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
        NavPage::Bookshelf => bookshelf::view(s, &k, &g, &mut layer),
        NavPage::Lrts => lrts::view(s, &k, &g, &mut layer),
        NavPage::Ximalaya => ximalaya::view(s, &k, &g, &mut layer),
        NavPage::Qidian => qidian::view(s, &k, &g, &mut layer),
        NavPage::Convert => convert::view(s, &k, &g, &mut layer),
        NavPage::Downloads => downloads::view(s, &k, &g),
        NavPage::Guide => guide::view(s, &k, &g),
        NavPage::Settings => overview::view(s, &k, &g),
    }
    .transition(Transition::blur_replace());

    // 右侧主内容区直接与透明背景融合（无独立外框颜色、无边框线、无顶部分割横线，仅保留左侧边栏作为独立玻璃色块）
    let content_sheet = col()
        .key("prism-sheet")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .child(sheet_header)
        .child(
            col()
                .grow(1.0)
                .w_full()
                .min_h(0.0)
                .px(12.0)
                .pb(12.0)
                .pt(4.0)
                .child(page_el),
        );

    // ===================================================================== //
    // 2.5 弹出式设置窗口（加大至 1140×680 液态玻璃/亚克力半透明浮层，彻底避免内容溢出）
    // ===================================================================== //
    if s.settings_open {
        let mut settings_dropdowns = Vec::new();
        let settings_header = row()
            .w_full()
            .h(46.0)
            .px(20.0)
            .center_y()
            .justify_between()
            .child(
                row()
                    .center_y()
                    .gap(8.0)
                    .child(
                        text("系统设置")
                            .font(TextStyle::new(15.5, 650.0))
                            .color(g.text_primary),
                    )
                    .child(glass_badge(
                        &g,
                        if g.is_liquid { "iOS 液态玻璃" } else { "亚克力磨砂" },
                        Some(g.accent),
                    )),
            )
            .child(
                row()
                    .key("settings-modal-close")
                    .role("button")
                    .label("关闭设置")
                    .size(28.0, 28.0)
                    .center()
                    .radius(8.0)
                    .fill(g.surface_pill)
                    .hover(g.surface_row_hover)
                    .cursor(Cursor::Pointer)
                    .on_press(|s: &mut AppState| {
                        s.settings_open = false;
                        s.open_select = None;
                        s.recording_shortcut = None;
                    })
                    .child(text("✕").font(TextStyle::new(12.0, 600.0)).color(g.text_secondary)),
            );

        let settings_panel = glass_modal_panel(&g)
            .key("settings-modal")
            .w(1140.0)
            .h(680.0)
            .child(settings_header)
            .child(
                el().w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .padding(16.0)
                    .child(settings::view(s, &k, &g, &mut settings_dropdowns)),
            );

        let backdrop = row()
            .key("settings-modal-backdrop")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .center()
            .fill(Color::BLACK.alpha(if g.dark { 0.34 } else { 0.18 }))
            .on_press(|s: &mut AppState| {
                s.settings_open = false;
                s.open_select = None;
                s.recording_shortcut = None;
            })
            .child(
                el().on_press(|_: &mut AppState| {})
                    .child(settings_panel),
            );

        layer.push(backdrop);

        // 下拉菜单浮层置于设置弹窗之上，避免被模态框遮挡
        layer.extend(settings_dropdowns);
    }

    // 平台登录配置弹窗（从「使用说明」或侧栏点击「登录配置」打开）
    if s.login_cfg_open {
        layer.push(login_config::modal_overlay(s, &k, &g));
    }

    // 底部播放控件「播放列表」悬浮抽屉
    if s.playlist_open {
        layer.push(build_playlist_overlay(s, &k, &g));
    }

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
    } else if let Some(onboarding_el) = guide::onboarding_overlay(s, &g) {
        layer.push(onboarding_el);
    }

    // ===================================================================== //
    // 4. Prism 右下角悬浮玻璃 Toast（自适应高度 + 宽幅自动换行 + 文字可直接选中复制）
    // ===================================================================== //
    if let Some(toast) = &s.toast {
        let dot_color = if toast.is_error { g.danger } else { g.accent };
        let border_top = if toast.is_error {
            g.danger.alpha(0.55)
        } else {
            g.rim_top
        };
        let toast_el = row()
            .key(format!("toast-{}", toast.id))
            // pin(left, top, right, bottom): top=None 保证高度严格贴合文字，不再竖向撑满窗口
            .pin(None, None, Some(22.0), Some(76.0))
            .w(560.0)
            .px(12.0)
            .py(9.0)
            .gap(10.0)
            .center_y()
            .radius(10.0)
            .backdrop_blur(g.blur)
            .fill(g.glass_strong)
            .border_gradient(1.0, border_top, g.rim_bottom)
            .shadow(6.0, 22.0, g.shadow_card)
            .transition(Transition::slide())
            .child(
                row()
                    .size(22.0, 22.0)
                    .center()
                    .radius(6.0)
                    .fill(dot_color.alpha(0.16))
                    .child(
                        text(if toast.is_error { "!" } else { "✓" })
                            .font(TextStyle::new(11.5, 700.0))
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
                    .key("toast-close")
                    .role("button")
                    .label("关闭提示")
                    .size(22.0, 22.0)
                    .center()
                    .radius(6.0)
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

    let backdrop_active = cx.window_backdrop().is_active();
    let root_canvas = el()
        .key("app-root")
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(wallpaper::view(s, dark, backdrop_active))
        .child(foreground);

    rune_kit::root(root_canvas, layer)
        .on_any_press(|s: &mut AppState, btn: PointerButton, _p, tx: &mut Tx| {
            s.handle_global_mouse_button(btn, tx);
        })
        .on_key_preview(|s: &mut AppState, ev: &KeyEvent, tx: &mut Tx| {
            s.handle_global_key(ev, tx)
        })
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
    let active = s.page == page;
    let mut item = row()
        .key(key)
        .role("tab")
        .label(label)
        .w_full()
        .h(34.0)
        .px(10.0)
        .gap(9.0)
        .center_y()
        .radius(if g.is_liquid { 11.0 } else { 8.0 })
        .cursor(Cursor::Pointer)
        .motion(motion::SNAPPY)
        .on_press(move |s: &mut AppState| {
            s.navigate_to(page);
        });

    if active && g.is_liquid {
        // 参考示例 .dark-pill-active / .glass-pill-active 液态高光胶囊
        let (pill_a, pill_b, pill_rim) = if g.dark {
            (Color::WHITE.alpha(0.18), Color::WHITE.alpha(0.06), Color::WHITE.alpha(0.32))
        } else {
            (Color::WHITE.alpha(0.76), Color::WHITE.alpha(0.42), Color::WHITE.alpha(0.95))
        };
        item = item
            .gradient(pill_a, pill_b)
            .hover(if g.dark { Color::WHITE.alpha(0.22) } else { Color::WHITE.alpha(0.84) })
            .border(1.0, pill_rim);
    } else {
        let bg = if active { g.accent_soft } else { Color::TRANSPARENT };
        let border = if active { g.accent_border } else { Color::TRANSPARENT };
        item = item
            .fill(bg)
            .hover(if active { g.accent_solid.alpha(0.22) } else { g.surface_row_hover })
            .border(1.0, border);
    }

    if let Some(img) = icon {
        item = item.child(svg_icon(Some(img), 15.0, fallback, k));
    } else {
        let fg = if active { g.accent } else { g.text_secondary };
        let glyph = match fallback {
            "home" => icon_home(15.5, fg),
            "book" => icon_book(15.5, fg),
            _ => text(fallback)
                .font(TextStyle::new(12.5, 600.0))
                .color(fg),
        };
        item = item.child(row().size(16.0, 16.0).center().child(glyph));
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

/// 底部播放控件「播放列表」悬浮玻璃抽屉（支持本地导入、懒人、喜马拉雅、起点四端当前队列一键切集）。
fn build_playlist_overlay(s: &AppState, k: &Kit, g: &GlassTheme) -> El {
    use crate::worker::Platform;

    let active_platform = s.player.platform.or_else(|| {
        if !s.local_tracks.is_empty() {
            Some(Platform::Local)
        } else if !s.lrts_tracks.is_empty() {
            Some(Platform::Lrts)
        } else if !s.xm_tracks.is_empty() {
            Some(Platform::Ximalaya)
        } else if !s.qd_chapters.is_empty() {
            Some(Platform::Qidian)
        } else {
            None
        }
    });

    let (source_label, album_name, total_len): (&str, String, usize) = match active_platform {
        Some(Platform::Local) => ("本地导入", s.local_album_title.clone(), s.local_tracks.len()),
        Some(Platform::Lrts) => ("懒人听书", s.lrts_album_title.clone(), s.lrts_tracks.len()),
        Some(Platform::Ximalaya) => ("喜马拉雅", s.xm_album_title.clone(), s.xm_tracks.len()),
        Some(Platform::Qidian) => ("起点听书", s.qd_current_title.clone(), s.qd_chapters.len()),
        None => ("暂无队列", "请先加载专辑或从书架导入本地有声书".into(), 0),
    };

    let mut list_col = col().w_full().gap(4.0).pb(6.0);
    if total_len == 0 {
        list_col = list_col.child(
            row()
                .w_full()
                .padding(16.0)
                .center()
                .child(
                    text("当前播放列表为空")
                        .font(TextStyle::new(12.5, 400.0))
                        .color(g.text_muted),
                ),
        );
    } else {
        let cur_idx = s.player.track_index;
        match active_platform {
            Some(Platform::Local) => {
                for (i, t) in s.local_tracks.iter().enumerate() {
                    let is_cur = s.player.platform == Some(Platform::Local) && cur_idx == Some(i);
                    list_col = list_col.child(playlist_row(
                        g,
                        format!("pl-local-{i}"),
                        i + 1,
                        &t.title,
                        "",
                        is_cur,
                        move |s| s.local_play_track(i),
                    ));
                }
            }
            Some(Platform::Lrts) => {
                for (i, t) in s.lrts_tracks.iter().enumerate() {
                    let is_cur = s.player.platform == Some(Platform::Lrts) && cur_idx == Some(i);
                    let dur = fmt_duration(t.duration_sec);
                    list_col = list_col.child(playlist_row(
                        g,
                        format!("pl-lrts-{i}"),
                        t.section.max(0) as usize,
                        &t.title,
                        &dur,
                        is_cur,
                        move |s| {
                            s.lrts_page = (i / s.lrts_page_size) + 1;
                            s.lrts_play_track(i);
                        },
                    ));
                }
            }
            Some(Platform::Ximalaya) => {
                for (i, t) in s.xm_tracks.iter().enumerate() {
                    let is_cur = s.player.platform == Some(Platform::Ximalaya) && cur_idx == Some(i);
                    let dur = fmt_duration(t.duration_sec);
                    list_col = list_col.child(playlist_row(
                        g,
                        format!("pl-xm-{i}"),
                        i + 1,
                        &t.title,
                        &dur,
                        is_cur,
                        move |s| s.xm_play_track(i),
                    ));
                }
            }
            Some(Platform::Qidian) => {
                for (i, ch) in s.qd_chapters.iter().enumerate() {
                    let is_cur = s.player.platform == Some(Platform::Qidian) && cur_idx == Some(i);
                    list_col = list_col.child(playlist_row(
                        g,
                        format!("pl-qd-{i}"),
                        i + 1,
                        &ch.title,
                        "",
                        is_cur,
                        move |s| s.qd_play_chapter(i),
                    ));
                }
            }
            None => {}
        }
    }

    let header = row()
        .w_full()
        .px(14.0)
        .py(11.0)
        .center_y()
        .justify_between()
        .gap(8.0)
        .child(
            row()
                .grow(1.0)
                .min_w(0.0)
                .center_y()
                .gap(8.0)
                .child(
                    text("播放列表")
                        .font(TextStyle::new(14.0, 650.0))
                        .color(g.text_primary),
                )
                .child(glass_badge(g, source_label, Some(g.accent)))
                .child(glass_badge(g, &format!("{total_len} 集"), None)),
        )
        .child(
            row()
                .key("playlist-close")
                .role("button")
                .label("关闭播放列表")
                .size(26.0, 26.0)
                .center()
                .radius(7.0)
                .fill(g.surface_pill)
                .hover(g.surface_row_hover)
                .cursor(Cursor::Pointer)
                .on_press(|s: &mut AppState| s.playlist_open = false)
                .child(text("✕").font(TextStyle::new(11.5, 600.0)).color(g.text_secondary)),
        );

    let panel = glass_modal_panel(g)
        .key("playlist-drawer")
        .pin(None, None, Some(22.0), Some(88.0))
        .w(420.0)
        .h(460.0)
        .on_press(|_: &mut AppState| {})
        .child(header)
        .child(
            text(if album_name.is_empty() {
                "当前播放队列".to_string()
            } else {
                album_name
            })
            .font(TextStyle::new(11.5, 500.0))
            .color(g.text_muted)
            .px(14.0)
            .pb(6.0)
            .w_full()
            .truncate(),
        )
        .child(
            el().w_full()
                .grow(1.0)
                .min_h(0.0)
                .px(10.0)
                .pb(10.0)
                .child(scrollable_box("playlist-scroll", k, list_col)),
        );

    el().key("playlist-backdrop")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .on_press(|s: &mut AppState| s.playlist_open = false)
        .child(panel)
}

fn playlist_row(
    g: &GlassTheme,
    key: String,
    num: usize,
    title: &str,
    dur: &str,
    active: bool,
    on_play: impl Fn(&mut AppState) + 'static,
) -> El {
    let mut r = row()
        .key(key)
        .role("button")
        .w_full()
        .px(10.0)
        .py(7.0)
        .gap(8.0)
        .center_y()
        .radius(8.0)
        .fill(if active { g.accent_soft } else { Color::TRANSPARENT })
        .hover(if active { g.accent_solid.alpha(0.24) } else { g.surface_row_hover })
        .border(1.0, if active { g.accent_border } else { Color::TRANSPARENT })
        .cursor(Cursor::Pointer)
        .motion(motion::SNAPPY)
        .on_press(on_play)
        .child(
            text(format!("{num:>3}"))
                .font(TextStyle::new(11.0, 500.0).features("'tnum' 1"))
                .color(if active { g.accent } else { g.text_muted })
                .w(28.0),
        )
        .child(
            text(title)
                .font(TextStyle::new(12.0, if active { 600.0 } else { 400.0 }))
                .color(if active { g.text_primary } else { g.text_secondary })
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        );
    if !dur.is_empty() {
        r = r.child(
            text(dur)
                .font(TextStyle::new(11.0, 400.0).features("'tnum' 1"))
                .color(g.text_muted),
        );
    }
    r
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
