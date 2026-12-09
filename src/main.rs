#![forbid(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod core;
mod player;
mod ui;
mod worker;

use crate::core::logger;
use crate::ui::{FONT_MONO_STACK, FONT_SANS_STACK, apply_chinese_fonts};
use crate::ui::shell;
use crate::ui::state::{AppState, NavPage, SettingsCategory};
use rune::{App, AppSpec, ColorScheme, Titlebar, Tx};

const APP_FONTS: &[&[u8]] = &[include_bytes!("../assets/fonts/LeonSans[wght].ttf")];
const APP_ICON_PNG: &[u8] = include_bytes!("../assets/app_icon.png");

fn main() {
    logger::init();
    logger::info("main", "========== 有声书下载器（Rust + Rune 液态玻璃版）启动 ==========");
    let _ = rune::set_app_icon(APP_ICON_PNG);

    let mut spec = AppSpec::new("有声书下载器", (1420.0, 860.0), AppState::new, shell::view);
    spec.fonts = APP_FONTS;
    spec.families = (FONT_SANS_STACK, FONT_MONO_STACK);
    spec.min_size = Some((1160.0, 660.0));
    spec.setup = Some(|s: &mut AppState, waker| s.setup(waker));
    spec.poll = Some(|s: &mut AppState, now: f64, tx: &mut Tx| s.poll(now, tx));
    spec.scenes = &[
        ("overview", |s| {
            s.show_disclaimer_modal = false;
            s.page = NavPage::Overview;
            s.appearance = ColorScheme::Dark;
        }),
        ("overview-light", |s| {
            s.show_disclaimer_modal = false;
            s.page = NavPage::Overview;
            s.appearance = ColorScheme::Light;
        }),
        ("bookshelf", |s| {
            s.show_disclaimer_modal = false;
            s.page = NavPage::Bookshelf;
            s.appearance = ColorScheme::Dark;
            s.config.bookshelf_settings.view_mode = "realistic".to_string();
            if s.config.bookshelf.is_empty() {
                for (i, (plat, title, style)) in [
                    ("lrts", "深空彼岸", "bunko"),
                    ("lrts", "仙逆", "minimal_foil"),
                    ("ximalaya", "牧神记", "oriental_gold"),
                    ("qidian", "斗罗大陆外传", "colorblock"),
                    ("lrts", "凡人修仙传", "avant_garde"),
                    ("ximalaya", "诡秘之主", "oriental_gold"),
                    ("qidian", "剑来", "bunko"),
                    ("lrts", "雪中悍刀行", "colorblock"),
                    ("ximalaya", "大奉打更人", "minimal_foil"),
                    ("qidian", "庆余年", "avant_garde"),
                ]
                .iter()
                .enumerate()
                {
                    s.config.bookshelf.push(crate::core::settings::BookshelfItem {
                        platform: (*plat).to_string(),
                        album_id: format!("demo_{i}"),
                        title: (*title).to_string(),
                        subtitle: "精品有声书".to_string(),
                        added_at: "2026-12-09".to_string(),
                        pose: "upright".to_string(),
                        cover_url: String::new(),
                        cover_local_path: String::new(),
                        spine_url: String::new(),
                        spine_local_path: String::new(),
                        spine_style: (*style).to_string(),
                        custom_width: None,
                        custom_cover_width: None,
                        custom_height: if i == 2 { Some(238.0) } else { None },
                    });
                }
            }
            s.bookshelf_hovered = Some(1);
            s.bookshelf_hover_t.insert(1, 1.0);
        }),
        ("bookshelf-edit", |s| {
            s.show_disclaimer_modal = false;
            s.page = NavPage::Bookshelf;
            s.appearance = ColorScheme::Dark;
            s.config.bookshelf_settings.view_mode = "realistic".to_string();
            if s.config.bookshelf.is_empty() {
                s.config.bookshelf.push(crate::core::settings::BookshelfItem {
                    platform: "lrts".to_string(),
                    album_id: "demo_edit".to_string(),
                    title: "仙逆".to_string(),
                    subtitle: "耳根 · 共 1200 集".to_string(),
                    added_at: "2026-12-09".to_string(),
                    pose: "upright".to_string(),
                    cover_url: String::new(),
                    cover_local_path: String::new(),
                    spine_url: String::new(),
                    spine_local_path: String::new(),
                    spine_style: "oriental_gold".to_string(),
                    custom_width: Some(42.0),
                    custom_cover_width: Some(132.0),
                    custom_height: Some(186.0),
                });
            }
            s.open_book_editor(0);
        }),
        ("lrts", |s| {
            s.show_disclaimer_modal = false;
            s.page = NavPage::Lrts;
            s.appearance = ColorScheme::Dark;
        }),
        ("lrts-light", |s| {
            s.show_disclaimer_modal = false;
            s.page = NavPage::Lrts;
            s.appearance = ColorScheme::Light;
        }),
        ("ximalaya", |s| {
            s.show_disclaimer_modal = false;
            s.page = NavPage::Ximalaya;
        }),
        ("qidian", |s| {
            s.show_disclaimer_modal = false;
            s.page = NavPage::Qidian;
        }),
        ("wallpaper", |s| {
            s.show_disclaimer_modal = false;
            s.settings_open = true;
            s.settings_cat = SettingsCategory::Wallpaper;
            s.appearance = ColorScheme::Dark;
        }),
        ("settings", |s| {
            s.show_disclaimer_modal = false;
            s.settings_open = true;
            s.settings_cat = SettingsCategory::General;
        }),
    ];

    // 无边框自定义标题栏：去除系统原生标题栏，保留 Windows 边缘缩放、圆角与 Aero Snap
    let app = App::new(spec).titlebar(Titlebar::new(54.0).controls(false));
    let handle = app.handle();
    app.on_ready(move |_| {
        handle.update(move |s, tx| {
            apply_chinese_fonts(tx);
            tx.set_color_scheme(s.appearance);
            tx.instant();
        });
    })
    .run();
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    #[test]
    fn app_renders_all_pages_and_switches_navigation() {
        let mut state = AppState::new();
        state.show_disclaimer_modal = false;
        let mut rt = Runtime::new(state, shell::view, (1420.0, 860.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(rt.find("page-overview").is_some());

        for (nav_key, expected_page, page_key) in [
            ("nav-bookshelf", NavPage::Bookshelf, "page-bookshelf"),
            ("nav-lrts", NavPage::Lrts, "page-lrts"),
            ("nav-ximalaya", NavPage::Ximalaya, "page-ximalaya"),
            ("nav-qidian", NavPage::Qidian, "page-qidian"),
        ] {
            let (x, y) = rt.find(nav_key).unwrap();
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
            rt.frame(0.016);
            assert_eq!(rt.state.page, expected_page);
            assert!(rt.find(page_key).is_some());
        }

        // 左下角弹出式设置按钮
        let (sx, sy) = rt.find("nav-settings").unwrap();
        rt.pointer_down(sx, sy);
        rt.pointer_up(sx, sy);
        rt.frame(0.016);
        assert!(rt.state.settings_open);
        assert!(rt.find("page-settings").is_some());

        let (wx, wy) = rt.find("cat-wallpaper").unwrap();
        rt.pointer_down(wx, wy);
        rt.pointer_up(wx, wy);
        rt.frame(0.016);
        assert_eq!(rt.state.settings_cat, SettingsCategory::Wallpaper);
        assert!(rt.find("page-wallpaper").is_some());
    }

    #[test]
    fn disclaimer_modal_can_be_acknowledged() {
        let mut state = AppState::new();
        state.show_disclaimer_modal = true;
        let mut rt = Runtime::new(state, shell::view, (1180.0, 760.0), Env::new(false, 1.0));
        rt.frame(0.0);
        assert!(rt.find("disclaimer-dialog").is_some());

        let (x, y) = rt.find("disclaimer-accept").unwrap();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.016);
        assert!(!rt.state.show_disclaimer_modal);
        assert!(rt.state.config.disclaimer_acked);
    }

    #[test]
    fn bookshelf_hover_pull_animates_smoothly() {
        let mut state = AppState::new();
        state.show_disclaimer_modal = false;
        state.page = NavPage::Bookshelf;
        state.config.bookshelf.push(crate::core::settings::BookshelfItem {
            platform: "lrts".into(),
            album_id: "1001".into(),
            title: "仙逆".into(),
            subtitle: "测试".into(),
            added_at: "2026-12-09".into(),
            pose: "upright".into(),
            cover_url: String::new(),
            cover_local_path: String::new(),
            spine_url: String::new(),
            spine_local_path: String::new(),
            spine_style: "auto".into(),
            custom_width: None,
            custom_cover_width: None,
            custom_height: None,
        });
        let mut rt = Runtime::new(state, shell::view, (1420.0, 860.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert_eq!(rt.state.bookshelf_pull_progress(0), 0.0);

        // 模拟悬停并步进几帧，验证从 0 -> 中间态 -> 1 的平滑动画
        rt.state.bookshelf_hovered = Some(0);
        let mut tx = Tx::default();
        rt.state.poll(0.016, &mut tx);
        let mid = rt.state.bookshelf_pull_progress(0);
        assert!(mid > 0.05 && mid < 0.95, "expected smooth intermediate t, got {mid}");
        for step in 2..40 {
            rt.state.poll(step as f64 * 0.016, &mut tx);
        }
        assert!((rt.state.bookshelf_pull_progress(0) - 1.0).abs() < 0.01);

        // 取消悬停后平滑收回至 0
        rt.state.bookshelf_hovered = None;
        rt.state.poll(40.0 * 0.016, &mut tx);
        let back_mid = rt.state.bookshelf_pull_progress(0);
        assert!(back_mid > 0.05 && back_mid < 0.95, "expected smooth retract t, got {back_mid}");
        for step in 41..85 {
            rt.state.poll(step as f64 * 0.016, &mut tx);
        }
        assert_eq!(rt.state.bookshelf_pull_progress(0), 0.0);
    }

    #[test]
    fn mouse_side_buttons_navigate_back_and_forward_and_rebind() {
        use crate::ui::state::ShortcutAction;
        use rune::PointerButton;

        let mut state = AppState::new();
        state.show_disclaimer_modal = false;
        let mut tx = Tx::default();

        assert_eq!(state.page, NavPage::Overview);
        state.navigate_to(NavPage::Bookshelf);
        state.navigate_to(NavPage::Lrts);
        assert_eq!(state.page, NavPage::Lrts);

        // 鼠标后退侧键 -> 回到书架
        state.handle_global_mouse_button(PointerButton::Back, &mut tx);
        assert_eq!(state.page, NavPage::Bookshelf);
        // 再次后退 -> 回到概览
        state.handle_global_mouse_button(PointerButton::Back, &mut tx);
        assert_eq!(state.page, NavPage::Overview);
        // 鼠标前进侧键 -> 前进到书架
        state.handle_global_mouse_button(PointerButton::Forward, &mut tx);
        assert_eq!(state.page, NavPage::Bookshelf);

        // 录制自定义快捷键（将“切换外观”绑定到鼠标中键）
        state.recording_shortcut = Some(ShortcutAction::ToggleTheme);
        state.handle_global_mouse_button(PointerButton::Middle, &mut tx);
        assert_eq!(state.recording_shortcut, None);
        assert_eq!(state.shortcut_code(ShortcutAction::ToggleTheme), "MouseMiddle");
    }
}
