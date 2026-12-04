//! 无边框液态玻璃主壳层：
//! - 全屏动态/静态壁纸底层
//! - 左侧品牌徽标 + 中央弹簧滑块悬浮液态玻璃导航条 + 右侧快捷工具与 Windows 风格窗口控件
//! - 页面切换使用 SwiftUI 风格 `Transition::blur_replace()` 动效
//! - 首次启动版权与免责声明弹窗

use crate::ui::glass::{GlassTheme, glass_squircle};
use crate::ui::state::{AppState, NavPage};
use crate::ui::{
    DISCLAIMER_SHORT, bookshelf, lrts, overview, qidian, settings, svg_icon, wallpaper, ximalaya,
};
use rune::tok::motion;
use rune::{
    Color, ColorScheme, Cursor, Cx, El, Image, TextStyle, Transition, Tx, col, el, row, text,
};
use rune_kit::{Button, ButtonVariant, Dialog, Kit};

const NAV_SEG_W: f32 = 86.0;
const NAV_PAD: f32 = 4.0;
const NAV_H: f32 = 34.0;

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
    k.c.bg_accent = g.accent;
    k.c.border_focus = g.accent;

    let mut layer = Vec::new();
    let icons = s.icons.as_ref();

    // 1. 左侧品牌徽标（使用与安装程序一致的应用图标）
    let brand_icon = if let Some(icon) = icons.map(|i| &i.app_icon) {
        el().size(30.0, 30.0)
            .radius(8.0)
            .shadow(3.0, 10.0, g.shadow_card)
            .motion(motion::SNAPPY)
            .pixels(icon.pixels())
    } else {
        el().size(30.0, 30.0)
            .radius(8.0)
            .center()
            .fill(g.accent)
            .border_gradient(1.0, Color::WHITE.alpha(0.45), g.accent.alpha(0.25))
            .shadow(3.0, 12.0, g.shadow_glow)
            .motion(motion::SNAPPY)
            .child(text("♪").font(TextStyle::new(15.0, 700.0)).color(Color::WHITE))
    };

    let brand = row()
        .key("brand")
        .center_y()
        .gap(10.0)
        .child(brand_icon)
        .child(
            text("有声书下载器")
                .font(TextStyle::new(14.5, 600.0))
                .color(g.text_primary),
        );

    // 2. 中央悬浮液态玻璃导航条（带物理弹簧滑行选中胶囊）
    let active_idx = match s.page {
        NavPage::Overview => 0,
        NavPage::Bookshelf => 1,
        NavPage::Lrts => 2,
        NavPage::Ximalaya => 3,
        NavPage::Qidian => 4,
        NavPage::Settings => 5,
    };

    let sliding_pill = el()
        .key("nav-active-pill")
        .size(NAV_SEG_W, NAV_H)
        .absolute(NAV_PAD + active_idx as f32 * NAV_SEG_W, NAV_PAD)
        .radius(NAV_H * 0.5)
        .fill(g.accent)
        .border_gradient(1.0, Color::WHITE.alpha(0.48), g.accent.alpha(0.30))
        .shadow(4.0, 14.0, g.shadow_glow)
        .lead(motion::LEAD, motion::DEFAULT)
        .a11y_hidden();

    let nav_items = row()
        .center_y()
        .child(nav_seg(s, &g, &k, NavPage::Overview, "概览", None, "✦", "nav-overview"))
        .child(nav_seg(s, &g, &k, NavPage::Bookshelf, "书架", None, "★", "nav-bookshelf"))
        .child(nav_seg(
            s,
            &g,
            &k,
            NavPage::Lrts,
            "懒人听书",
            icons.map(|i| &i.lrts),
            "懒",
            "nav-lrts",
        ))
        .child(nav_seg(
            s,
            &g,
            &k,
            NavPage::Ximalaya,
            "喜马拉雅",
            icons.map(|i| &i.ximalaya),
            "喜",
            "nav-ximalaya",
        ))
        .child(nav_seg(
            s,
            &g,
            &k,
            NavPage::Qidian,
            "起点",
            icons.map(|i| &i.qidian),
            "起",
            "nav-qidian",
        ))
        .child(nav_seg(
            s,
            &g,
            &k,
            NavPage::Settings,
            "设置",
            icons.map(|i| &i.settings),
            "⚙",
            "nav-settings",
        ));

    let nav_bar = el()
        .key("glass-nav-pills")
        .padding(NAV_PAD)
        .radius((NAV_H + NAV_PAD * 2.0) * 0.5)
        .backdrop_blur(g.blur)
        .fill(g.surface_card)
        .border_gradient(1.0, g.rim_top, g.rim_bottom)
        .shadow(6.0, 18.0, g.shadow_card)
        .motion(motion::SNAPPY)
        .child(sliding_pill)
        .child(nav_items);

    // 3. 右侧快捷工具 + Windows 窗口控制按钮（最小化 / 最大化 / 关闭）
    let quick_tools = row()
        .center_y()
        .gap(6.0)
        .child(
            glass_squircle(&g, 32.0)
                .key("quick-wp-cycle")
                .label("切换内置流光壁纸")
                .on_press(|s: &mut AppState| s.cycle_wallpaper_preset())
                .child(text("✦").font(TextStyle::new(13.5, 600.0)).color(g.accent)),
        )
        .child(
            glass_squircle(&g, 32.0)
                .key("theme-toggle")
                .label(if dark { "切换浅色背景" } else { "切换深色背景" })
                .on_press_tx(move |s: &mut AppState, tx: &mut Tx| s.toggle_dark(dark, tx))
                .child(
                    text(if dark { "☀" } else { "☾" })
                        .font(TextStyle::new(13.5, 600.0))
                        .color(g.text_primary),
                ),
        )
        .child(
            glass_squircle(&g, 32.0)
                .key("quick-open-dir")
                .label("打开下载目录")
                .on_press_tx(|s: &mut AppState, tx: &mut Tx| s.open_download_dir("", tx))
                .child(text("↗").font(TextStyle::new(13.5, 600.0)).color(g.text_primary)),
        );

    let win_controls = row()
        .key("win-controls")
        .center_y()
        .padding(3.0)
        .gap(2.0)
        .radius(15.0)
        .backdrop_blur(g.blur)
        .fill(g.surface_card)
        .border_gradient(1.0, g.rim_top, g.rim_bottom)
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

    let titlebar = row()
        .key("frameless-titlebar")
        .w_full()
        .h(56.0)
        .px(16.0)
        .center_y()
        .justify_between()
        .window_drag()
        .child(brand)
        .child(nav_bar)
        .child(row().center_y().gap(10.0).child(quick_tools).child(win_controls));

    // 4. 当前页面内容（带 macOS 模糊缩放切换动效）
    let page_el = match s.page {
        NavPage::Overview => overview::view(s, &k, &g),
        NavPage::Bookshelf => bookshelf::view(s, &k, &g),
        NavPage::Lrts => lrts::view(s, &k, &g, &mut layer),
        NavPage::Ximalaya => ximalaya::view(s, &k, &g, &mut layer),
        NavPage::Qidian => qidian::view(s, &k, &g, &mut layer),
        NavPage::Settings => settings::view(s, &k, &g, &mut layer),
    }
    .transition(Transition::blur_replace());

    // 5. 首次启动免责声明弹窗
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

    // 5.5 左下角自动消失且可复制的液态玻璃消息弹窗
    if let Some(toast) = &s.toast {
        let dot_color = if toast.is_error { g.danger } else { g.accent };
        let bg = if dark {
            Color { r: 0.11, g: 0.12, b: 0.15, a: 0.86 }
        } else {
            Color { r: 1.0, g: 1.0, b: 1.0, a: 0.88 }
        };
        let border_top = if toast.is_error {
            g.danger.alpha(0.65)
        } else {
            g.rim_top
        };
        let copy_label = if toast.copied { "✓ 已复制" } else { "复制" };
        let toast_el = row()
            .key(format!("toast-{}", toast.id))
            .pin(Some(20.0), None, None, Some(72.0))
            .w(460.0)
            .px(14.0)
            .py(10.0)
            .gap(10.0)
            .center_y()
            .radius(14.0)
            .backdrop_blur(g.blur)
            .fill(bg)
            .border_gradient(1.0, border_top, g.rim_bottom)
            .shadow(8.0, 24.0, g.shadow_card)
            .transition(Transition::slide())
            .child(el().size(8.0, 8.0).radius(4.0).fill(dot_color))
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
                    .px(10.0)
                    .center()
                    .radius(13.0)
                    .fill(if toast.copied { g.accent } else { g.surface_row })
                    .hover(if toast.copied { g.accent } else { g.surface_row_hover })
                    .border(1.0, g.rim_subtle)
                    .cursor(Cursor::Pointer)
                    .motion(motion::SNAPPY)
                    .on_press_tx(|s: &mut AppState, tx: &mut Tx| s.copy_toast(tx))
                    .child(
                        text(copy_label)
                            .font(TextStyle::new(11.5, 600.0))
                            .color(if toast.copied { Color::WHITE } else { g.text_primary }),
                    ),
            )
            .child(
                row()
                    .key("toast-close")
                    .role("button")
                    .label("关闭提示")
                    .size(24.0, 24.0)
                    .center()
                    .radius(12.0)
                    .fill(Color::TRANSPARENT)
                    .hover(g.surface_row_hover)
                    .cursor(Cursor::Pointer)
                    .motion(motion::SNAPPY)
                    .on_press(|s: &mut AppState| s.dismiss_toast())
                    .child(text("✕").font(TextStyle::new(11.0, 500.0)).color(g.text_muted)),
            );
        layer.push(toast_el);
    }

    // 6. 组合：底层全屏动态/静态壁纸 + 顶层无边框液态玻璃内容壳
    let foreground = col()
        .key("glass-shell")
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(titlebar)
        .child(
            col()
                .grow(1.0)
                .w_full()
                .min_h(0.0)
                .px(16.0)
                .pb(14.0)
                .pt(2.0)
                .child(page_el),
        );

    let root_canvas = el()
        .key("app-root")
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(wallpaper::view(s, dark))
        .child(foreground);

    rune_kit::root(root_canvas, layer)
}

fn win_icon_minimize(g: &GlassTheme) -> El {
    el().size(11.0, 1.5)
        .radius(0.75)
        .fill(g.text_primary.alpha(0.88))
}

fn win_icon_maximize(g: &GlassTheme, maximized: bool) -> El {
    let stroke = g.text_primary.alpha(0.88);
    if maximized {
        el().size(12.0, 12.0)
            .child(
                el().size(8.5, 8.5)
                    .pin(None, Some(0.0), Some(0.0), None)
                    .radius(2.2)
                    .border(1.3, stroke.alpha(0.72)),
            )
            .child(
                el().size(8.5, 8.5)
                    .pin(Some(0.0), None, None, Some(0.0))
                    .radius(2.2)
                    .fill(g.surface_card)
                    .border(1.35, stroke),
            )
    } else {
        el().size(10.0, 10.0)
            .radius(2.5)
            .border(1.4, stroke)
    }
}

fn win_icon_close(g: &GlassTheme) -> El {
    text("×")
        .font(TextStyle::new(17.0, 400.0))
        .color(g.text_primary.alpha(0.90))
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
        Color { r: 0.91, g: 0.14, b: 0.20, a: 0.92 }
    } else {
        g.surface_row_hover
    };
    let press_bg = if danger {
        Color { r: 0.78, g: 0.09, b: 0.14, a: 0.96 }
    } else {
        g.accent.alpha(0.25)
    };
    row()
        .key(key)
        .role("button")
        .label(label)
        .size(32.0, 26.0)
        .center()
        .radius(12.0)
        .fill(Color::TRANSPARENT)
        .hover(hover_bg)
        .press(press_bg)
        .cursor(Cursor::Pointer)
        .motion(motion::SNAPPY)
        .on_press_tx(on_press)
        .child(icon_el)
}

#[allow(clippy::too_many_arguments)]
fn nav_seg(
    s: &AppState,
    g: &GlassTheme,
    k: &Kit,
    page: NavPage,
    label: &str,
    icon: Option<&Image>,
    fallback: &str,
    key: &str,
) -> El {
    let active = s.page == page;
    let mut seg = row()
        .key(key)
        .role("tab")
        .label(label)
        .size(NAV_SEG_W, NAV_H)
        .center()
        .gap(5.0)
        .radius(NAV_H * 0.5)
        .hover(if active { Color::TRANSPARENT } else { g.surface_row_hover })
        .cursor(Cursor::Pointer)
        .motion(motion::SNAPPY)
        .on_press(move |s: &mut AppState| {
            s.page = page;
            s.open_select = None;
        });

    if let Some(img) = icon {
        seg = seg.child(svg_icon(Some(img), 15.0, fallback, k));
    } else {
        seg = seg.child(
            text(fallback)
                .font(TextStyle::new(12.0, 600.0))
                .color(if active { Color::WHITE } else { g.accent }),
        );
    }

    seg.child(
        text(label)
            .font(TextStyle::new(12.5, if active { 600.0 } else { 500.0 }))
            .color(if active { Color::WHITE } else { g.text_primary }),
    )
}
