#![deny(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod core;
mod player;
mod studio;
mod ui;
mod worker;
use cpui::{App, Bitmap, Options, Ui};
use ui::state::{AppState, NavPage::*};
fn main() {
    core::logger::init();
    let state = AppState::new();
    let pixels = image::load_from_memory(include_bytes!("../assets/app_icon.png"))
        .unwrap()
        .to_rgba8();
    let icon = Bitmap::from_rgba(pixels.width(), pixels.height(), pixels.into_raw()).unwrap();
    let options = Options::new("有声书下载器")
        .size(1420, 860)
        .min_size(1100, 660)
        .icon(icon)
        .appearance(state.appearance)
        .decorations(false)
        .transparent(true)
        .resizable(true);
    if let Err(e) = cpui::run(
        options,
        Desktop {
            scene: Default::default(),
            state,
            start: None,
        },
    ) {
        rfd::MessageDialog::new()
            .set_description(e.to_string())
            .show();
    }
}
struct Desktop {
    scene: studio::Scene,
    state: AppState,
    start: Option<std::time::Instant>,
}
impl Drop for Desktop {
    fn drop(&mut self) {
        self.state.flush_appearance();
    }
}
impl App for Desktop {
    fn ui(&mut self, ui: &mut Ui) {
        let s = &mut self.state;
        let start = self.start.get_or_insert_with(|| {
            s.setup(ui.waker());
            std::time::Instant::now()
        });
        s.poll(start.elapsed().as_secs_f64(), ui);
        self.scene.draw(ui, s);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use cpui_test::{Harness, Role, Setup};
    #[test]
    fn navigation_and_frame() {
        check_frame(1420, 860, true, 1.0);
        check_frame(1100, 660, false, 1.0);
        if std::env::var_os("AUDIOBOOK_PREVIEW").is_some()
            && std::env::var_os("SHELF_BENCH").is_none()
        {
            check_frame(1100, 660, false, 1.25);
            check_frame(1100, 660, false, 1.5);
        }
    }
    #[test]
    fn side_buttons_follow_history_and_capture_without_navigation() {
        use ui::state::{SettingsCategory, ShortcutAction};
        let mut state = AppState::new();
        state.show_disclaimer_modal = false;
        state.show_onboarding = false;
        state.config.shortcuts = Default::default();
        state.page = Overview;
        state.navigate_to(Downloads);
        let mut h = Harness::with(
            Setup::new().size(1100, 660),
            Desktop {
                scene: Default::default(),
                state,
                start: Some(std::time::Instant::now()),
            },
        );
        h.settle();
        h.ctx.input.back = true;
        h.frame();
        assert_eq!(h.app.state.page, Overview);
        h.ctx.input.forward = true;
        h.frame();
        assert_eq!(h.app.state.page, Downloads);
        h.app.state.settings_open = true;
        h.app.state.settings_cat = SettingsCategory::Shortcuts;
        h.settle();
        assert!(h.find(Role::Button, "鼠标后退键 (侧键1)").is_some());
        assert!(h.find(Role::Button, "鼠标前进键 (侧键2)").is_some());
        h.app.state.recording_shortcut = Some(ShortcutAction::NavBack);
        h.ctx.input.forward = true;
        h.frame();
        assert_eq!(h.app.state.shortcut_draft, "MouseForward");
        assert!(h.app.state.settings_open);
        h.app.state.recording_shortcut = None;
        h.ctx.input.back = true;
        h.frame();
        assert!(!h.app.state.settings_open);
        assert_eq!(h.app.state.page, Downloads);
        h.app.state.config.shortcuts.nav_back.clear();
        h.ctx.input.back = true;
        h.frame();
        assert_eq!(h.app.state.page, Downloads);
    }

    #[test]
    fn material_blur_round_trip() {
        let mut c = core::settings::AppConfig::default();
        for (i, key) in ["transparent", "acrylic", "mica", "liquid_glass"]
            .iter()
            .enumerate()
        {
            c.set_material(key);
            c.set_material_blur(10. + i as f32);
        }
        let mut loaded: core::settings::AppConfig =
            serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        for (i, key) in ["transparent", "acrylic", "mica-alt", "liquid_glass"]
            .iter()
            .enumerate()
        {
            loaded.set_material(key);
            assert_eq!(loaded.material_blur(), 10. + i as f32);
        }
    }

    #[test]
    fn first_launch_dialog() {
        let mut state = AppState::new();
        state.show_disclaimer_modal = true;
        state.config.onboarding_done = false;
        let mut h = Harness::with(
            Setup::new().size(1100, 660),
            Desktop {
                scene: Default::default(),
                state,
                start: Some(std::time::Instant::now()),
            },
        );
        h.settle();
        h.click(Role::Button, "我已阅读并同意");
        h.settle();
        assert!(!h.app.state.show_disclaimer_modal);
        assert!(h.app.state.show_onboarding);
        h.click(Role::Button, "结束引导");
        h.settle();
        assert!(!h.app.state.show_onboarding);
    }
    #[test]
    fn blur_slider_covers_desktop_at_maximum() {
        let mut state = AppState::new();
        state.show_disclaimer_modal = false;
        state.show_onboarding = false;
        state.config.wallpaper_mode = "dynamic".into();
        state.config.wallpaper_preset = 3;
        state.config.window_opacity = 0.;
        state.config.wallpaper_dim = 0.;
        state.config.set_material("transparent");
        let mut app = Desktop {
            state,
            scene: Default::default(),
            start: Some(std::time::Instant::now()),
        };
        let mut screen = cpui::Offscreen::new_transparent(1100., 660., 1.).unwrap();
        let mut ctx = cpui::Context::new(cpui::Theme::dark());
        let mut frames = Vec::new();
        let mut samples = Vec::new();
        for radius in 0..=60 {
            app.state.config.set_material_blur(radius as f32);
            let start = std::time::Instant::now();
            ctx.frame(&mut screen, &mut app);
            frames.push(start.elapsed());
            if radius % 30 == 0 {
                samples.push(screen.snapshot().pixels[330 * 1100 + 90] >> 24);
            }
        }
        frames.sort_unstable();
        eprintln!(
            "Blur sweep: alpha {samples:?}, median {:?}, p95 {:?}",
            frames[30], frames[57]
        );
        assert!(samples[0] < samples[1] && samples[1] < samples[2]);
        assert_eq!(samples[2], 255);
    }

    #[test]
    fn sidebar_inherits_wallpaper() {
        let mut state = AppState::new();
        state.show_disclaimer_modal = false;
        state.config.wallpaper_mode = "image".into();
        state.config.wallpaper_dim = 0.;
        state.config.window_opacity = 1.;
        state.config.glass_blur = 0.;
        state.config.glass_material = "liquid_glass".into();
        state.config.glass_backdrop = "transparent".into();
        state.custom_bg_image = Bitmap::from_rgba(1, 1, vec![62, 114, 168, 255]);
        let mut h = Harness::with(
            Setup::new().size(1100, 660),
            Desktop {
                scene: Default::default(),
                state,
                start: Some(std::time::Instant::now()),
            },
        );
        h.settle();
        let im = h.snapshot();
        let at = |x: usize| im.pixels[330 * im.width as usize + x];
        for y in [0, im.height as usize - 1] {
            for x in [0, im.width as usize - 1] {
                assert_ne!(im.pixels[y * im.width as usize + x] & 0xffffff, 0x3e72a8);
            }
        }
        assert_eq!(at(90), at(239));
        assert_eq!(at(90) & 0xffffff, 0x3e72a8);
    }
    fn check_frame(width: u32, height: u32, dark: bool, scale: f32) {
        let mut state = AppState::new();
        state.show_disclaimer_modal = false;
        if std::env::var_os("AUDIOBOOK_PREVIEW").is_some() {
            let s = &mut state;
            s.config.bookshelf.clear();
            s.config.bookshelf_settings = Default::default();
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
                s.config
                    .bookshelf
                    .push(crate::core::settings::BookshelfItem {
                        platform: (*plat).to_string(),
                        album_id: format!("demo_{i}"),
                        title: (*title).to_string(),
                        subtitle: "精品有声书".to_string(),
                        added_at: "2026-12-09".to_string(),
                        pose: match i {
                            5 => "lean_left",
                            6 if !dark => "flat",
                            2 if !dark => "display",
                            8 => "lean_right",
                            _ => "upright",
                        }
                        .to_string(),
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

        let mut h = Harness::with(
            Setup::new()
                .theme(cpui::Theme::dark())
                .size(width, height)
                .scale(scale),
            Desktop {
                scene: Default::default(),
                state,
                start: Some(std::time::Instant::now()),
            },
        );
        h.settle();
        if dark {
            h.click(Role::Button, "切换主题");
        }
        h.settle();
        for (page, label) in [
            (Bookshelf, "我的书架"),
            (Lrts, "懒人听书"),
            (Ximalaya, "喜马拉雅"),
            (Qidian, "起点听书"),
            (Downloads, "下载进度"),
            (Convert, "音频转码"),
            (Guide, "使用说明"),
            (Settings, "设置"),
            (Overview, "首页"),
        ] {
            h.click(Role::Button, label);
            h.settle();
            if page == Settings {
                assert!(h.app.state.settings_open)
            } else {
                assert_eq!(h.app.state.page, page);
                if matches!(page, Lrts | Ximalaya | Qidian | Guide) {
                    h.click(Role::Button, "用户登录");
                    h.settle();
                    assert!(h.app.state.login_cfg_open);
                    assert_eq!(h.app.state.page, page);
                    if page == Lrts {
                        h.click(Role::Button, "懒人听书 (App)");
                        h.settle();
                    }
                    let sample = match page {
                        Lrts => r#"{"model":"demo-phone"}"#,
                        Ximalaya => r#"{"User-Agent":"demo-client"}"#,
                        Qidian => r#"{"YWGuid":"123456"}"#,
                        _ => "",
                    };
                    h.app.state.login_cfg_smart_input = sample.into();
                    h.click(Role::Button, "智能解析");
                    h.settle();
                    assert!(!h.app.state.login_cfg_status.is_empty());
                    if page != Guide {
                        assert!(h.app.state.login_cfg_status.starts_with("智能解析成功"));
                    }
                    if matches!(page, Lrts | Qidian) {
                        let tab = if page == Lrts { "懒人听书 (微信)" } else { "起点听书 (网页)" };
                        h.click(Role::Button, tab);
                        h.settle();
                        assert_eq!(h.app.state.login_cfg_platform.label(), tab);
                        assert!(h.app.state.login_cfg_smart_input.is_empty());
                    }
                    h.click(Role::Button, "关闭登录");
                    h.settle();
                    assert!(!h.app.state.login_cfg_open);
                    assert_eq!(h.app.state.page, page);
                }
            }
            if std::env::var_os("AUDIOBOOK_PREVIEW").is_some() {
                if page == Bookshelf && dark {
                    let idle = h.snapshot().pixels.to_vec();
                    let bytes: Vec<_> = idle
                        .iter()
                        .flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8, 255])
                        .collect();
                    image::save_buffer(
                        "target/rest.png",
                        &bytes,
                        width,
                        height,
                        image::ColorType::Rgba8,
                    )
                    .unwrap();
                    let started = std::time::Instant::now();
                    h.move_to((820., 355.));
                    for ms in [100, 200, 350, 500, 650, 800] {
                        h.app.start = Some(
                            std::time::Instant::now() - std::time::Duration::from_millis(ms + 5000),
                        );
                        h.frame();
                    }
                    eprintln!("Bookshelf hover (6 frames): {:?}", started.elapsed());
                    assert_eq!(h.app.state.bookshelf_hovered, Some(2));
                    let shot = h.snapshot();
                    let bytes: Vec<u8> = shot
                        .pixels
                        .iter()
                        .flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8, 255])
                        .collect();
                    image::save_buffer(
                        "target/pulled.png",
                        &bytes,
                        width,
                        height,
                        image::ColorType::Rgba8,
                    )
                    .unwrap();
                    let mut changed = 0;
                    for y in 146..430 {
                        for x in 278..1050 {
                            let n = y * width as usize + x;
                            if idle[n] != shot.pixels[n] {
                                assert!((740..940).contains(&x), "unexpected movement at {x},{y}");

                                changed += 1;
                            }
                        }
                    }
                    assert!(changed > 1000);
                    h.move_to((1000., 220.));
                    h.settle();
                }
                let im = h.snapshot();
                let rgba: Vec<u8> = im
                    .pixels
                    .iter()
                    .flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8, 255])
                    .collect();
                image::save_buffer(
                    format!(
                        "target/{}{page:?}.png",
                        if dark {
                            ""
                        } else if scale == 1.5 {
                            "scaled150-"
                        } else if scale > 1. {
                            "scaled-"
                        } else {
                            "small-"
                        }
                    ),
                    &rgba,
                    im.width as u32,
                    im.height as u32,
                    image::ColorType::Rgba8,
                )
                .unwrap();
                if page == Bookshelf {
                    let seed = h.app.state.config.bookshelf.clone();
                    h.app.state.config.bookshelf = (0..1000)
                        .map(|i| {
                            let mut b = seed[i % seed.len()].clone();
                            b.album_id = format!("volume_{i}");
                            b
                        })
                        .collect();
                    h.move_to((320., 150.));
                    h.frame();
                    h.settle();
                    if std::env::var_os("SHELF_BENCH").is_some() {
                        let mut frames = Vec::new();
                        for _ in 0..120 {
                            let start = std::time::Instant::now();
                            h.scroll_at((820., 350.), 0., 16.);
                            frames.push(start.elapsed());
                        }
                        assert_eq!(h.app.state.bookshelf_hovered, None);
                        frames.sort_unstable();
                        eprintln!(
                            "Scroll {width}px median {:?}, p95 {:?}, max {:?}",
                            frames[60], frames[113], frames[119]
                        );
                        return;
                    }
                    for (name, delta) in [("wood", 0.), ("middle", 3200.), ("end", 50000.)] {
                        if delta > 0. {
                            h.scroll_at((400., 300.), 0., delta);
                        }
                        h.frame();
                        h.settle();
                        let im = h.snapshot();
                        let rgba: Vec<_> = im
                            .pixels
                            .iter()
                            .flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8, 255])
                            .collect();
                        image::save_buffer(
                            format!(
                                "target/{name}-{}.png",
                                if dark {
                                    "dark"
                                } else if scale == 1.5 {
                                    "scaled150"
                                } else if scale > 1. {
                                    "scaled"
                                } else {
                                    "light"
                                }
                            ),
                            &rgba,
                            im.width as u32,
                            im.height as u32,
                            image::ColorType::Rgba8,
                        )
                        .unwrap();
                    }
                    h.advance(std::time::Duration::from_millis(110));
                    // Let the background tier finish before testing the transition to live hover.
                    for _ in 0..8 {
                        std::thread::sleep(std::time::Duration::from_millis(15));
                        h.frame();
                    }
                    let resting = h.snapshot().pixels.to_vec();
                    h.move_to(if dark { (1002., 650.) } else { (820., 445.) });
                    h.frame();
                    assert!(
                        matches!(h.app.state.bookshelf_hovered, Some(999)),
                        "last shelf {:?}",
                        h.app.state.bookshelf_hovered
                    );
                    if !dark {
                        for pull in [0.35, 1.0, 0.4, 0.0] {
                            if pull == 0.0 {
                                h.move_to((320., 150.));
                                h.app.state.bookshelf_hover_t.remove(&999);
                            } else {
                                h.app.state.bookshelf_hover_t.insert(999, pull);
                            }
                            h.frame();
                            let current = h.snapshot();
                            let changed = |x: usize, y: usize| {
                                let idx = y * current.width as usize + x;
                                current.pixels[idx] != resting[idx]
                            };
                            let px = |n: usize| (n as f32 * scale) as usize;
                            let shift = (px(330)..px(520))
                                .flat_map(|y| (px(400)..px(730)).map(move |x| (x, y)))
                                .filter(|&(x, y)| changed(x, y))
                                .count();
                            assert_eq!(shift, 0, "stationary books and board moved at pull {pull}");
                            if pull == 1.0 {
                                assert!(
                                    (px(390)..px(520))
                                        .any(|y| (px(780)..px(855)).any(|x| changed(x, y)))
                                );
                            }
                        }
                    }
                    if scale > 1. {
                        return;
                    }
                    h.app.state.config.bookshelf = seed;
                    h.scroll_at((400., 300.), 0., -50000.);
                    h.settle();
                }
            }
            if page == Settings {
                h.click(Role::Button, "壁纸与外观");
                h.settle();
                assert_eq!(
                    h.app.state.settings_cat,
                    ui::state::SettingsCategory::Wallpaper
                );
                if !dark {
                    let original = h.app.state.config.clone();
                    for key in [
                        "liquid_glass",
                        "acrylic",
                        "mica",
                        "mica-alt",
                        "transparent",
                        "solid",
                        "frosted",
                    ] {
                        h.app.state.config.set_material(key);
                        h.settle();
                        let glass = matches!(key, "liquid_glass" | "frosted");
                        assert_eq!(h.find(Role::Button, "磨砂玻璃").is_some(), glass, "{key}");
                        assert_eq!(h.find(Role::Button, "透明底色").is_some(), glass, "{key}");
                        assert!(h.find(Role::Button, "亚克力").is_some());
                        if std::env::var_os("AUDIOBOOK_PREVIEW").is_some()
                            && matches!(key, "liquid_glass" | "acrylic")
                        {
                            let frame = h.snapshot();
                            let rgba: Vec<_> = frame
                                .pixels
                                .iter()
                                .flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8, 255])
                                .collect();
                            image::save_buffer(
                                format!("target/material-{key}.png"),
                                &rgba,
                                frame.width as u32,
                                frame.height as u32,
                                image::ColorType::Rgba8,
                            )
                            .unwrap();
                        }
                    }
                    h.app.state.config = original;
                }
                h.click(Role::Button, "关闭设置");
                h.settle();
            }
        }
        assert!(h.click(Role::Button, "最小化").minimize_window);
        assert_eq!(h.click(Role::Button, "最大化").window_maximized, Some(true));
        assert!(h.click(Role::Button, "关闭").close_window);
    }
}
