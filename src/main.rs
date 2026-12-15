#![deny(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod core;
mod player;
mod ui;
mod worker;

use crate::core::logger;
use crate::ui::{FONT_MONO_STACK, FONT_SANS_STACK, apply_chinese_fonts};
use crate::ui::shell;
use crate::ui::state::{AppState, NavPage, SettingsCategory};
use rune::{App, AppSpec, ColorScheme, Titlebar, Tx, WindowBackdrop, WindowOptions};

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
        ("guide", |s| {
            s.show_disclaimer_modal = false;
            s.page = NavPage::Guide;
            s.guide_doc = crate::ui::state::GuideDoc::LrtsManualSniff;
            s.appearance = ColorScheme::Dark;
        }),
        ("onboarding", |s| {
            s.show_disclaimer_modal = false;
            s.appearance = ColorScheme::Dark;
            s.start_onboarding();
        }),
    ];

    // 无边框透明 GPU 窗口 + Windows 11 原生 DWM Acrylic 实时背景模糊：
    // 整个软件窗口通透呈现桌面磨砂质感，保留 Windows 边缘缩放、圆角与 Aero Snap
    let win_opts = WindowOptions {
        transparent: true,
        ..Default::default()
    };
    let app = App::new(spec)
        .titlebar(Titlebar::new(54.0).controls(false))
        .window_options(win_opts)
        .window_backdrop(WindowBackdrop::Acrylic)
        .on_focus(|s, focused, _| s.window_focused = focused);
    let handle = app.handle();
    app.on_ready(move |_| {
        handle.update(move |s, tx| {
            apply_chinese_fonts(tx);
            tx.set_color_scheme(s.appearance);
            let bd = if s.config.glass_backdrop == "system" {
                WindowBackdrop::Mica
            } else {
                WindowBackdrop::Acrylic
            };
            tx.set_window_backdrop(bd);
            if s.config.disclaimer_acked && !s.config.onboarding_done {
                s.start_onboarding();
            }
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
        // 设置右侧的快捷打开目录按钮已移除，改由概览「本地有声书库」内凹右上角箭头按钮跳转
        assert!(rt.find("quick-open-dir").is_none());
        assert!(rt.find("kpi-downloads-go").is_some());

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

    #[test]
    fn bookshelf_drag_reorders_items_and_editor_window_drags() {
        let mut state = AppState::new();
        state.show_disclaimer_modal = false;
        state.page = NavPage::Bookshelf;
        state.config.bookshelf_settings.view_mode = "realistic".into();
        state.config.bookshelf.clear();
        for (id, title) in [("b0", "书零"), ("b1", "书一"), ("b2", "书二")] {
            state.config.bookshelf.push(crate::core::settings::BookshelfItem {
                platform: "lrts".into(),
                album_id: id.into(),
                title: title.into(),
                subtitle: String::new(),
                added_at: "2026-12-09".into(),
                pose: "upright".into(),
                cover_url: String::new(),
                cover_local_path: String::new(),
                spine_url: String::new(),
                spine_local_path: String::new(),
                spine_style: "auto".into(),
                custom_width: Some(40.0),
                custom_cover_width: None,
                custom_height: Some(170.0),
            });
        }

        // 默认深色 3D 液态玻璃主题预设、35% 整窗透明度（复刻示例图效果）与关闭「隐藏旋转按钮」检查
        let mut default_cfg = crate::core::settings::AppConfig::default();
        assert_eq!(default_cfg.theme_preset, "liquid_glass_3d");
        assert_eq!(default_cfg.dark_mode, 2);
        assert_eq!(default_cfg.glass_material, "liquid_glass");
        assert!((default_cfg.window_opacity - 0.25).abs() < 0.001);
        assert!(!default_cfg.bookshelf_settings.hide_rotate_button);
        assert!(default_cfg.apply_theme_preset("porcelain_light"));
        assert_eq!(default_cfg.dark_mode, 1);
        assert!(default_cfg.apply_theme_preset("liquid_glass_3d"));
        assert_eq!(default_cfg.dark_mode, 2);

        let mut rt = Runtime::new(state, shell::view, (1420.0, 860.0), Env::new(true, 1.0));
        rt.frame(0.0);

        // 顶部摆放姿态控制条已移除，改为右键/旋转钮弹出菜单
        assert!(rt.find("shelf-pose-bar").is_none());

        // 拖拽第 0 本书到第 2 本书位置
        let (x0, y0) = rt.find("spine-face-0").unwrap();
        let (x2, y2) = rt.find("spine-face-2").unwrap();
        rt.pointer_down(x0, y0);
        rt.pointer_move(x2, y2);
        rt.frame(0.016);
        assert!(rt.state.bookshelf_drag.as_ref().is_some_and(|d| d.active && d.to_idx == 2));
        rt.pointer_up(x2, y2);
        rt.frame(0.032);
        assert_eq!(rt.state.config.bookshelf[0].album_id, "b1");
        assert_eq!(rt.state.config.bookshelf[2].album_id, "b0");

        // 点击书脊顶部姿态按钮 -> 弹出右键摆放姿态菜单 -> 切换姿态 -> 点击「编辑书籍信息」打开可拖动悬浮窗
        let (rx, ry) = rt.find("spine-pose-trigger-0").unwrap();
        rt.pointer_down(rx, ry);
        rt.pointer_up(rx, ry);
        rt.frame(0.048);
        assert_eq!(rt.state.page, NavPage::Bookshelf);
        assert_eq!(rt.state.bookshelf_pose_target, Some(0));
        assert!(rt.state.bookshelf_context_menu.is_some());
        assert!(rt.find("shelf-context-menu").is_some());
        assert!(rt.find("shelf-pose-bar").is_none());

        let (px, py) = rt.find("pose-btn-flat").unwrap();
        rt.pointer_down(px, py);
        rt.pointer_up(px, py);
        rt.frame(0.056);
        assert_eq!(rt.state.config.bookshelf[0].pose, "flat");

        let (ex, ey) = rt.find("pose-edit-book").unwrap();
        rt.pointer_down(ex, ey);
        rt.pointer_up(ex, ey);
        rt.frame(0.064);
        assert_eq!(rt.state.book_edit_index, Some(0));
        assert!(rt.state.bookshelf_context_menu.is_none());

        let orig_pos = rt.state.book_editor_pos;
        let (hx, hy) = rt.find("book-editor-drag-handle").unwrap();
        rt.pointer_down(hx, hy);
        rt.pointer_move(hx - 140.0, hy + 45.0);
        rt.pointer_up(hx - 140.0, hy + 45.0);
        rt.frame(0.080);
        assert!((rt.state.book_editor_pos[0] - (orig_pos[0] - 140.0)).abs() < 1.5);
        assert!((rt.state.book_editor_pos[1] - (orig_pos[1] + 45.0)).abs() < 1.5);
    }

    #[test]
    fn guide_page_and_onboarding_flow_work() {
        let mut state = AppState::new();
        state.show_disclaimer_modal = false;
        state.config.onboarding_done = false;
        let mut rt = Runtime::new(state, shell::view, (1420.0, 860.0), Env::new(true, 1.0));
        rt.frame(0.0);

        // 点击侧栏「使用说明」（本地有声库上方）
        let (gx, gy) = rt.find("nav-guide").unwrap();
        rt.pointer_down(gx, gy);
        rt.pointer_up(gx, gy);
        rt.frame(0.016);
        assert_eq!(rt.state.page, NavPage::Guide);
        assert!(rt.find("page-guide").is_some());

        // 默认所有分组展开：点击「懒人听书 · 手动抓包」与「喜马拉雅 · AI 辅助抓包」
        let (mx, my) = rt.find("guide-doc-lrts-manual").unwrap();
        rt.pointer_down(mx, my);
        rt.pointer_up(mx, my);
        rt.frame(0.032);
        assert_eq!(rt.state.guide_doc, crate::ui::state::GuideDoc::LrtsManualSniff);

        let (ax, ay) = rt.find("guide-doc-xm-ai").unwrap();
        rt.pointer_down(ax, ay);
        rt.pointer_up(ax, ay);
        rt.frame(0.048);
        assert_eq!(rt.state.guide_doc, crate::ui::state::GuideDoc::XmAiSniff);
        assert!(rt.find("md-copy-1").is_some());

        // 验证左侧子菜单折叠与重新展开
        let (cx, cy) = rt.find("guide-group-sniff-ai").unwrap();
        rt.pointer_down(cx, cy);
        rt.pointer_up(cx, cy);
        rt.frame(0.060);
        assert!(rt.find("guide-doc-xm-ai").is_none());
        rt.pointer_down(cx, cy);
        rt.pointer_up(cx, cy);
        rt.frame(0.072);
        assert!(rt.find("guide-doc-xm-ai").is_some());

        // 点击「启动新手引导」并逐步走完 7 步
        let (rx, ry) = rt.find("guide-replay-onboarding").unwrap();
        rt.pointer_down(rx, ry);
        rt.pointer_up(rx, ry);
        rt.frame(0.088);
        assert!(rt.state.show_onboarding);
        assert_eq!(rt.state.onboarding_step, 0);
        assert_eq!(rt.state.page, NavPage::Overview);

        for step in 1..crate::ui::guide::ONBOARDING_TOTAL_STEPS {
            let (nx, ny) = rt.find("onboarding-next").unwrap();
            rt.pointer_down(nx, ny);
            rt.pointer_up(nx, ny);
            rt.frame(0.088 + step as f64 * 0.016);
            assert_eq!(rt.state.onboarding_step, step);
        }
        // 最后一步点击「完成引导，开始使用」
        let (nx, ny) = rt.find("onboarding-next").unwrap();
        rt.pointer_down(nx, ny);
        rt.pointer_up(nx, ny);
        rt.frame(0.240);
        assert!(!rt.state.show_onboarding);
        assert!(rt.state.config.onboarding_done);
    }

    #[test]
    fn track_list_column_header_resizes_and_prevents_window_overflow() {
        let mut state = AppState::new();
        state.show_disclaimer_modal = false;
        state.page = NavPage::Lrts;
        state.lrts_album_title = "这是一部标题非常非常长用于验证绝不撑破窗口边缘的测试有声小说专辑名称合集".into();
        state.lrts_tracks.push(crate::core::lrts_api::LrtsTrack {
            section: 1,
            track_id: "t1".into(),
            res_id: "r1".into(),
            title: "第001集 较长时长曲目测试".into(),
            duration_sec: 1234,
            size: 0,
            checked: false,
            status: "已完成".into(),
        });
        state.lrts_tracks.push(crate::core::lrts_api::LrtsTrack {
            section: 2,
            track_id: "t2".into(),
            res_id: "r2".into(),
            title: "第002集 较短时长曲目测试".into(),
            duration_sec: 320,
            size: 0,
            checked: false,
            status: String::new(),
        });
        let mut rt = Runtime::new(state, shell::view, (1420.0, 860.0), Env::new(true, 1.0));
        rt.frame(0.0);

        // 点击「序号」表头：默认升序 -> 切换为逆序；再次点击 -> 恢复顺序
        assert_eq!(rt.state.lrts_sorted_indices(), vec![0, 1]);
        let (ix, iy) = rt.find("lrts-sort-index").unwrap();
        rt.pointer_down(ix, iy);
        rt.pointer_up(ix, iy);
        rt.frame(0.016);
        assert_eq!(rt.state.lrts_sorted_indices(), vec![1, 0]);
        rt.pointer_down(ix, iy);
        rt.pointer_up(ix, iy);
        rt.frame(0.032);
        assert_eq!(rt.state.lrts_sorted_indices(), vec![0, 1]);

        // 点击「时长」表头：升序（短->长）-> 再次点击切换为降序（长->短）
        let (dx, dy) = rt.find("lrts-sort-duration").unwrap();
        rt.pointer_down(dx, dy);
        rt.pointer_up(dx, dy);
        rt.frame(0.048);
        assert_eq!(rt.state.lrts_sorted_indices(), vec![1, 0]);
        rt.pointer_down(dx, dy);
        rt.pointer_up(dx, dy);
        rt.frame(0.064);
        assert_eq!(rt.state.lrts_sorted_indices(), vec![0, 1]);

        let orig_w = rt.state.track_title_col_w;
        let (rx, ry) = rt.find("lrts-col-resize-title").unwrap();
        // 拖动标题列右侧分隔线向右拉伸 220px
        rt.pointer_down(rx, ry);
        rt.pointer_move(rx + 220.0, ry);
        rt.pointer_up(rx + 220.0, ry);
        rt.frame(0.080);
        assert!((rt.state.track_title_col_w - (orig_w + 220.0)).abs() < 1.5);
    }

    #[test]
    fn home_kpi_guide_first_and_navigates_to_guide() {
        let mut state = AppState::new();
        state.show_disclaimer_modal = false;
        state.show_onboarding = false;
        state.local_audio_count = 12;
        state.page = crate::ui::state::NavPage::Overview;
        let mut rt = Runtime::new(state, shell::view, (1420.0, 860.0), Env::new(true, 1.0));
        rt.frame(0.0);

        // 「使用说明」卡片应位于「本地有声书库」之前（x 更靠左），且「当前加载曲目」已移除
        let (gx, gy) = rt.find("kpi-guide").expect("kpi-guide card should exist");
        let (dx, _dy) = rt.find("kpi-downloads").expect("kpi-downloads card should exist");
        assert!(gx < dx, "kpi-guide ({gx}) should appear before kpi-downloads ({dx})");
        assert!(rt.find("kpi-tracks").is_none(), "kpi-tracks should be replaced by kpi-guide");

        // 点击「使用说明」卡片跳转至使用说明页
        rt.pointer_down(gx, gy);
        rt.pointer_up(gx, gy);
        rt.frame(0.016);
        assert_eq!(rt.state.page, crate::ui::state::NavPage::Guide);
    }

    #[test]
    fn login_config_smart_parse_and_modal_flow() {
        use crate::ui::login_config::{LoginConfigPlatform, smart_parse_login_input};

        // 1. 测试 cURL 智能解析（Query + Headers + ClientVersion）
        let curl = r#"curl 'https://gzapi.mting.info/yyting/bookclient/ClientGetBookInfo.action?token=TOK_ABC&imei=IMEI_123&lrid=8888&duId=DU_9&sc=SIG_XYZ&ts=1760000000000' \
            -H 'ClientVersion: 8.8.29' \
            -H 'User-Agent: Android15/yyting/vivo/V2284A' \
            -H 'shield_token: SH_TOK_77' \
            -H 'model: V2284A'"#;
        let parsed = smart_parse_login_input(LoginConfigPlatform::LrtsApp, curl);
        assert_eq!(parsed.get("token").map(String::as_str), Some("TOK_ABC"));
        assert_eq!(parsed.get("ClientVersion").map(String::as_str), Some("8.8.29"));
        assert_eq!(parsed.get("Host").map(String::as_str), Some("gzapi.mting.info"));
        assert_eq!(parsed.get("shield_token").map(String::as_str), Some("SH_TOK_77"));
        assert_eq!(parsed.get("model").map(String::as_str), Some("V2284A"));

        // 2. 测试 JSON 智能解析（含别名 timestamp -> ts、clientversion -> ClientVersion）
        let json_raw = "```json\n{\"token\":\"T2\",\"clientversion\":\"8.9.1\",\"timestamp\":\"1770000000000\"}\n```";
        let parsed_json = smart_parse_login_input(LoginConfigPlatform::LrtsApp, json_raw);
        assert_eq!(parsed_json.get("token").map(String::as_str), Some("T2"));
        assert_eq!(parsed_json.get("ClientVersion").map(String::as_str), Some("8.9.1"));
        assert_eq!(parsed_json.get("ts").map(String::as_str), Some("1770000000000"));

        // 3. 测试 Cookie 平台智能解析（喜马拉雅）
        let xm_raw = "Cookie: 1&_token=xm_secret_1; _xmLog=h5&abc";
        let parsed_xm = smart_parse_login_input(LoginConfigPlatform::Ximalaya, xm_raw);
        assert_eq!(
            parsed_xm.get("ximalaya_cookie").map(String::as_str),
            Some("1&_token=xm_secret_1; _xmLog=h5&abc")
        );

        // 4. UI 交互流：从「使用说明」点击「登录配置」按钮 -> 弹窗打开 -> 智能解析填充字段
        let mut state = AppState::new();
        state.show_disclaimer_modal = false;
        state.show_onboarding = false;
        state.page = crate::ui::state::NavPage::Guide;
        let mut rt = Runtime::new(state, shell::view, (1420.0, 860.0), Env::new(true, 1.0));
        rt.frame(0.0);

        let (bx, by) = rt.find("guide-open-login-config").expect("guide login config button");
        rt.pointer_down(bx, by);
        rt.pointer_up(bx, by);
        rt.frame(0.016);
        assert_eq!(rt.state.page, crate::ui::state::NavPage::LoginConfig);
        assert!(rt.find("page-login-config").is_some());

        // 填入智能解析文本框并点击「智能解析」按钮
        rt.state.login_cfg_smart_input = rune::TextEdit::new(curl);
        rt.frame(0.032);
        let (px, py) = rt.find("login-cfg-smart-parse-btn").expect("smart parse btn");
        rt.pointer_down(px, py);
        rt.pointer_up(px, py);
        rt.frame(0.048);

        let cv_idx = LoginConfigPlatform::LrtsApp
            .fields()
            .iter()
            .position(|f| f.key == "ClientVersion")
            .unwrap();
        assert_eq!(rt.state.login_cfg_fields[cv_idx].text, "8.8.29");
        assert_eq!(
            LoginConfigPlatform::LrtsApp.fields()[cv_idx].display_label(),
            "ClientVersion（客户端版本）"
        );
    }

    #[test]
    fn global_hotkeys_default_empty_and_bookshelf_remove_confirms() {
        use crate::core::global_hotkey::parse_win32_hotkey;
        use crate::core::settings::ShortcutSettings;

        // 1. 全局快捷键默认留空供用户自定义，解析器正确解析组合键
        let sc = ShortcutSettings::default();
        assert!(sc.global_play_pause.is_empty());
        assert!(sc.global_prev_track.is_empty());
        assert!(sc.global_next_track.is_empty());
        assert!(parse_win32_hotkey("Ctrl+Alt+Space").is_some());
        assert!(parse_win32_hotkey("Ctrl+Shift+Left").is_some());
        assert!(parse_win32_hotkey("MouseBack").is_none());

        // 2. 书架点击移除弹出「是否一并删除本地已下载文件？」确认框，并存在导入与播放列表按钮
        let mut state = AppState::new();
        state.show_disclaimer_modal = false;
        state.show_onboarding = false;
        state.page = crate::ui::state::NavPage::Bookshelf;
        state.config.bookshelf_settings.view_mode = "list".into();
        state.config.bookshelf = vec![crate::core::settings::BookshelfItem {
            platform: "local".into(),
            album_id: "C:\\nonexistent_test_book".into(),
            title: "本地测试有声书".into(),
            subtitle: "本地导入 · 3 集".into(),
            added_at: "2026-12-13".into(),
            pose: "upright".into(),
            cover_url: String::new(),
            cover_local_path: String::new(),
            spine_url: String::new(),
            spine_local_path: String::new(),
            spine_style: "auto".into(),
            custom_width: None,
            custom_cover_width: None,
            custom_height: None,
        }];
        state.local_tracks.push(crate::ui::state::LocalAudioTrack {
            title: "第01集".into(),
            path: std::path::PathBuf::from("C:\\nonexistent_test_book\\01.mp3"),
        });
        let mut rt = Runtime::new(state, shell::view, (1420.0, 860.0), Env::new(true, 1.0));
        rt.frame(0.0);

        assert!(rt.find("shelf-import-btn").is_some(), "bookshelf import button should exist");
        let (px, py) = rt.find("player-playlist-btn").expect("playlist button should exist");
        rt.pointer_down(px, py);
        rt.pointer_up(px, py);
        rt.frame(0.016);
        assert!(rt.state.playlist_open);
        assert!(rt.find("playlist-drawer").is_some());

        // 关闭播放列表并点击真实「移除」按钮触发确认弹窗
        let (cx, cy) = rt.find("playlist-close").expect("playlist close button");
        rt.pointer_down(cx, cy);
        rt.pointer_up(cx, cy);
        rt.frame(0.032);
        assert!(!rt.state.playlist_open);

        let (rx, ry) = rt.find("shelf-remove-0").expect("bookshelf list remove button");
        rt.pointer_down(rx, ry);
        rt.pointer_up(rx, ry);
        rt.frame(0.048);
        assert!(rt.state.bookshelf_remove_confirm.is_some());
        let (kx, ky) = rt.find("shelf-remove-only").expect("remove-only button in confirm dialog");
        rt.pointer_down(kx, ky);
        rt.pointer_up(kx, ky);
        rt.frame(0.064);
        assert!(rt.state.bookshelf_remove_confirm.is_none());
        assert!(rt.state.config.bookshelf.is_empty());
    }

    #[test]
    fn convert_page_drop_zone_accepts_dropped_files() {
        let mut state = AppState::new();
        state.show_disclaimer_modal = false;
        state.page = NavPage::Convert;
        let mut rt = Runtime::new(state, shell::view, (1420.0, 860.0), Env::new(true, 1.0));
        rt.frame(0.0);

        let at = rt.find("convert-drop-zone").expect("convert drop zone should exist");
        let sample = vec![std::path::PathBuf::from(r"E:\Music\demo.mgg")];
        rt.drag_files(sample.clone(), Some(at));
        rt.frame(0.016);
        assert!(rt.state.convert_drop_hover, "drop hover should activate over drop zone");

        rt.drop_files(sample, Some(at));
        rt.frame(0.032);
        assert!(!rt.state.convert_drop_hover);
        assert_eq!(rt.state.convert_dir_edit.text, r"E:\Music\demo.mgg");
    }
}
