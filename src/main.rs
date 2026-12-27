#![deny(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod core;
mod player;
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
        .resizable(true);
    if let Err(e) = cpui::run(options, Desktop { state, start: None }) {
        rfd::MessageDialog::new()
            .set_description(e.to_string())
            .show();
    }
}
struct Desktop {
    state: AppState,
    start: Option<std::time::Instant>,
}
impl App for Desktop {
    fn ui(&mut self, ui: &mut Ui) {
        let s = &mut self.state;
        let start = self.start.get_or_insert_with(|| {
            s.setup(ui.waker());
            std::time::Instant::now()
        });
        s.poll(start.elapsed().as_secs_f64(), ui);
        ui.column().fill().p(16).gap(14).children(|ui| draw(ui, s));
    }
}
fn draw(ui: &mut Ui, s: &mut AppState) {
    ui.row()
        .w_fill()
        .h(40)
        .items_center()
        .gap(8)
        .children(|ui| {
            ui.column().fill().drag_window().children(|ui| {
                ui.text("有声书下载器").font_bold().text_size(18);
            });
            if ui.button("最小化").ghost().clicked() {
                ui.minimize_window()
            }
            if ui.button("最大化").ghost().clicked() {
                ui.set_window_maximized(!ui.window_maximized())
            }
            if ui.button("关闭").ghost().clicked() {
                s.save_current_playback_progress(true);
                ui.close_window()
            }
        });
    if s.show_disclaimer_modal {
        ui.text("使用声明").font_bold().text_size(22);
        ui.text("仅限个人学习和合法授权的音频。请尊重版权和平台协议，禁止传播或用于商业用途。登录信息将保存在本地配置目录，请妥善保管。");
        if ui.button("我已阅读并同意").primary().clicked() {
            s.acknowledge_disclaimer()
        }
        return;
    }
    ui.row().fill().gap(24).children(|ui| {
        ui.column().w(168).h_fill().gap(8).children(|ui| {
            for (page, label) in [
                (Overview, "概览"),
                (Bookshelf, "我的书架"),
                (Lrts, "懒人听书"),
                (Ximalaya, "喜马拉雅"),
                (Qidian, "起点听书"),
                (Downloads, "下载任务"),
                (Convert, "音频转码"),
                (LoginConfig, "登录配置"),
                (Guide, "使用说明"),
                (Settings, "设置"),
            ] {
                let b = ui.button(label).w_fill();
                if (if page == s.page {
                    b.primary()
                } else {
                    b.ghost()
                })
                .clicked()
                {
                    if page == LoginConfig {
                        s.open_login_config(None)
                    } else {
                        s.navigate_to(page)
                    }
                }
            }
        });
        ui.scroll().fill().gap(12).children(|ui| {
            ui::content(ui, s);
        });
    });
    if let Some(t) = &s.toast {
        ui.text(&t.message);
    }
    ui.row()
        .w_fill()
        .h(40)
        .items_center()
        .gap(8)
        .children(|ui| {
            if ui.button("上一集").clicked() {
                s.step_active_track(-1)
            }
            if ui
                .button(if s.player.is_playing {
                    "暂停"
                } else {
                    "播放"
                })
                .primary()
                .clicked()
            {
                s.player.toggle()
            }
            if ui.button("下一集").clicked() {
                s.step_active_track(1)
            }
            let p = &mut s.player;
            if ui.button("−15s").clicked() {
                p.seek(p.position_sec - 15.)
            }
            ui.text(format!(
                "{} / {}",
                player::format_seconds(p.position_sec),
                player::format_seconds(p.duration_sec)
            ));
            if ui.button("+15s").clicked() {
                p.seek(p.position_sec + 15.)
            }
            if ui.button(format!("{}×", p.rate)).clicked() {
                p.cycle_rate();
                s.config.playback_rate = p.rate;
                s.worker.save_config_async(s.config.clone());
            }
            if ui.button("音量 −").clicked() {
                p.set_volume(p.volume - 0.1)
            }
            if ui.button("音量 +").clicked() {
                p.set_volume(p.volume + 0.1)
            }
            ui.text(&p.title);
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use cpui_test::{Harness, Role, Setup};
    #[test]
    fn navigation_and_frame() {
        let mut state = AppState::new();
        state.show_disclaimer_modal = false;
        let mut h = Harness::with(
            Setup::new().size(1100, 660),
            Desktop {
                state,
                start: Some(std::time::Instant::now()),
            },
        );
        h.settle();
        for (page, label) in [
            (Bookshelf, "我的书架"),
            (Lrts, "懒人听书"),
            (Ximalaya, "喜马拉雅"),
            (Qidian, "起点听书"),
            (Downloads, "下载任务"),
            (Convert, "音频转码"),
            (LoginConfig, "登录配置"),
            (Guide, "使用说明"),
            (Settings, "设置"),
            (Overview, "概览"),
        ] {
            h.click(Role::Button, label);
            h.settle();
            assert_eq!(h.app.state.page, page);
        }
        assert!(h.click(Role::Button, "最小化").minimize_window);
        assert_eq!(h.click(Role::Button, "最大化").window_maximized, Some(true));
        assert!(h.click(Role::Button, "关闭").close_window);
    }
}
