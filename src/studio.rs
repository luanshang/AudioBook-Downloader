use cpui::{Bitmap, Color, Gradient, Theme};

pub fn palette(dark: bool) -> Theme {
    let base = if dark { Theme::dark() } else { Theme::light() };
    let col = |l, d| Color::hex(if dark { d } else { l });
    let mut t = base.with_accent(col(0x116b68, 0x65e1cc)).with_font_size(14);
    t.background = col(0xeaf3f5, 0x101929);
    t.foreground = col(0x152844, 0xfffdfa);
    t.surface = col(0xfffdf9, 0x203146).alpha(if dark { 0.48 } else { 0.68 });
    t.muted = col(0xffffff, 0xffffff).alpha(if dark { 0.085 } else { 0.48 });
    t.muted_foreground = col(0x4a6176, 0xb8cbdc);
    t.border = col(0x315575, 0xffffff).alpha(if dark { 0.20 } else { 0.19 });
    t.border_strong = col(0x715d51, 0xffffff).alpha(0.45);
    t.secondary = t.muted;
    t.secondary_foreground = t.foreground;
    t.ring = col(0x147572, 0x86eddd);
    t.radius = 10.;
    t.radius_lg = 14.;
    t.radius_sm = 7.;
    t.control_height = 32.;
    t.control_height_lg = 40.;
    t.font_size_heading = 18.;
    t
}
pub fn film(dark: bool) -> Gradient {
    let c = Color::hex(0xffffff);
    if dark {
        Gradient::linear(135., c.alpha(0.082), c.alpha(0.04)).via(c.alpha(0.065))
    } else {
        Gradient::linear(135., c.alpha(0.72), c.alpha(0.39))
    }
}
pub fn rim(dark: bool) -> Color {
    Color::hex(0xffffff).alpha(if dark { 0.25 } else { 0.82 })
}

// Smooth lattice noise creates a continuous backdrop behind all panes.
fn hash(x: u32, y: u32) -> f32 {
    let n = x
        .wrapping_mul(374761393)
        .wrapping_add(y.wrapping_mul(668265263));
    let n = (n ^ (n >> 13)).wrapping_mul(1274126177);
    ((n ^ (n >> 16)) & 65535) as f32 / 65535. - 0.5
}
fn noise(x: f32, y: f32) -> f32 {
    let (i, j) = (x as u32, y as u32);
    let ease = |a: f32| a * a * (3. - 2. * a);
    let (u, v) = (ease(x.fract()), ease(y.fract()));
    let sample = |k| hash(i, k) * (1. - u) + hash(i + 1, k) * u;
    sample(j) * (1. - v) + sample(j + 1) * v
}
#[derive(Default)]
pub struct Scene(Option<(bool, Bitmap)>);
impl Scene {
    pub fn image(&mut self, dark: bool) -> Bitmap {
        if let Some((d, b)) = &self.0 {
            if *d == dark {
                return b.clone();
            }
        }
        let (w, h) = (900, 600);
        let mut data = Vec::with_capacity(w * h * 4);
        for j in 0..h {
            for i in 0..w {
                let (x, y) = (i as f32 / w as f32, j as f32 / h as f32);
                let cloud = noise(8. * x, 6. * y)
                    + 0.52 * noise(19. * x, 12. * y)
                    + 0.26 * noise(45. * x, 30. * y)
                    + 0.16 * noise(92. * x, 61. * y);
                let grain = hash(i as u32, j as u32) * 3.;
                let spot = |cx: f32, cy: f32, rx: f32, ry: f32| {
                    (-((x - cx) / rx).powi(2) - ((y - cy) / ry).powi(2)).exp()
                };
                let warm = spot(0.87, 0.47, 0.27, 0.32);
                let green = spot(0.75, 0.1, 0.16, 0.19);
                let rose = spot(0.26, 0.15, 0.28, 0.26);
                let blue = spot(0.16, 0.64, 0.24, 0.26);
                let haze = spot(0.64, 0.36, 0.32, 0.5);
                let factor = 1. + cloud * 0.44;
                let mut rgb = [9., 15., 29.];
                for (a, p) in [
                    (rose, [9., 57., 59.]),
                    (blue, [20., 22., 62.]),
                    (green, [21., 48., 29.]),
                    (warm, [27., 28., 80.]),
                    (haze, [6., 21., 31.]),
                ] {
                    for k in 0..3 {
                        rgb[k] += p[k] * a * factor;
                    }
                }
                for (k, c) in rgb.into_iter().enumerate() {
                    let v = if dark {
                        c + grain
                    } else {
                        [218., 228., 236.][k] + (c - 40.) * 0.41 + grain
                    };
                    data.push(v.clamp(0., 255.) as u8);
                }
                data.push(255);
            }
        }
        let b = Bitmap::from_rgba(w as u32, h as u32, data).unwrap();
        self.0 = Some((dark, b.clone()));
        b
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn backdrop_follows_theme() {
        let mut scene = Scene::default();
        let a = scene.image(true);
        let b = scene.image(false);
        assert!(a.rgba()[0] < b.rgba()[0]);
        assert_eq!(a.size(), b.size());
    }
}
use crate::{
    player::format_seconds,
    ui::{
        self,
        state::{AppState, NavPage::*},
    },
};
use cpui::{Appearance, IconName as I, Ui};
fn tool(ui: &mut Ui, name: &str, icon: I) -> bool {
    ui.button(name)
        .icon(icon)
        .icon_only()
        .ghost()
        .tooltip(name)
        .clicked()
}
impl Scene {
    pub fn draw(&mut self, ui: &mut Ui, s: &mut AppState) {
        ui.set_themes(palette(false), palette(true));
        let t = ui.theme();
        let dark = t.is_dark();
        let (w, h) = ui.window_size();
        let bg = self.image(dark);
        ui.stack().fill().children(|ui|{
 ui.image(&bg).w(w).h(h);
 ui.column().fill().px(16).pb(16).pt(5).gap(10).children(|ui|{
 ui.row().w_fill().h(42).items_center().gap(5).children(|ui|{
 ui.row().fill().items_center().drag_window().gap(10).children(|ui|{
 ui.icon(I::Headphones).size(25).text_color(t.accent);
 ui.text("有声书下载器").font_bold().text_size(17);
 ui.text(concat!("v",env!("CARGO_PKG_VERSION"))).muted().text_size(12);
 });
 if tool(ui,"切换主题",if dark{I::Sun}else{I::Moon}){s.set_appearance(if dark{Appearance::Light}else{Appearance::Dark},ui)}
 if tool(ui,"最小化",I::Minus){ui.minimize_window()}
 let max=ui.window_maximized();
 if tool(ui,if max{"还原"}else{"最大化"},if max{I::WindowRestore}else{I::WindowMaximize}){ui.set_window_maximized(!max)}
 if tool(ui,"关闭",I::Close){s.save_current_playback_progress(true);ui.close_window()}
 });
 if s.show_disclaimer_modal{
 ui.column().fill().center().children(|ui|{
 ui.column().w(520).rounded(24).border(1,rim(dark)).bg_gradient(film(dark)).p(36).gap(18).children(|ui|{
 ui.icon(I::Headphones).size(44).text_color(t.accent);
 ui.text("欢迎使用有声书下载器").font_bold().text_size(26);
 ui.text("使用声明").font_bold();
 ui.text("请仅在个人学习和合法授权范围内使用音频，尊重版权与平台协议。请勿传播或用于商业用途。");
 ui.text("登录信息将保存在本地配置目录，请妥善保管。").muted();
 if ui.button("我已阅读并同意").primary().icon(I::Check).w_fill().clicked(){s.acknowledge_disclaimer()}
 });
 });return;
 }
 ui.row().fill().gap(14).children(|ui|{
 ui.column().w(184).h_fill().bg_gradient(film(dark)).border(1,rim(dark)).rounded(18).p(12).gap(3).children(|ui|{
 for (page,label,icon,group) in [
 (Overview,"概览",I::Home,"资料库"),(Bookshelf,"我的书架",I::Layers,""),
 (Lrts,"懒人听书",I::Headphones,"在线平台"),(Ximalaya,"喜马拉雅",I::Mic,""),(Qidian,"起点听书",I::Bookmark,""),
 (Downloads,"下载任务",I::Download,"工具"),(Convert,"音频转码",I::ArrowLeftRight,""),
 (LoginConfig,"登录配置",I::Key,""),(Guide,"使用说明",I::Help,""),(Settings,"设置",I::Settings,"")]{
 if !group.is_empty(){ui.row().h(25).px(10).items_center().children(|ui|{ui.text(group).text_size(12).muted();});}
 if page==LoginConfig{ui.column().fill().children(|_|{});}
 let b=ui.button(label).icon(icon).w_fill();
 if (if page==s.page{b.primary()}else{b.ghost()}).clicked(){if page==LoginConfig{s.open_login_config(None)}else{s.navigate_to(page)}}
 }
 });
 ui.column().fill().bg_gradient(film(dark)).border(1,rim(dark)).rounded(18).p(20).children(|ui|{
 ui.scroll().fill().gap(14).pr(5).children(|ui|ui::content(ui,s));
 });
 });
 if let Some(t)=&s.toast{ui.text(&t.message).truncate();}
 ui.row().w_fill().h(76).items_center().bg_gradient(film(dark)).border(1,rim(dark)).rounded(18).px(18).gap(8).children(|ui|{
 ui.column().w(44).h(44).center().rounded(12).bg(t.accent.alpha(0.17)).children(|ui|{ui.icon(I::MusicNote).size(24).text_color(t.accent);});
 ui.column().w(156).gap(3).children(|ui|{
 ui.text(if s.player.title.is_empty(){"暂未播放"}else{&s.player.title}).font_bold().truncate();
 ui.text(format!("{}  /  {}",format_seconds(s.player.position_sec),format_seconds(s.player.duration_sec))).muted().text_size(12);
 });
 if tool(ui,"上一集",I::SkipBack){s.step_active_track(-1)}
 let p=&mut s.player;
 if tool(ui,"后退 15 秒",I::Rewind){p.seek(p.position_sec-15.)}
 if ui.button(if p.is_playing{"暂停"}else{"播放"}).icon(if p.is_playing{I::Pause}else{I::Play}).icon_only().tooltip("播放 / 暂停").primary().clicked(){p.toggle()}
 if tool(ui,"前进 15 秒",I::FastForward){p.seek(p.position_sec+15.)}
 if tool(ui,"下一集",I::SkipForward){s.step_active_track(1)}
 let p=&mut s.player;
 ui.column().fill().justify_center().px(10).children(|ui|{
 let mut pos=p.position_sec as f32;
 if ui.slider(&mut pos,0.0..=(p.duration_sec as f32).max(1.)).w_fill().changed(){p.seek(pos as f64)}
 });
 if ui.button(format!("{}×",p.rate)).ghost().clicked(){p.cycle_rate();s.config.playback_rate=p.rate;s.worker.save_config_async(s.config.clone());}
 ui.icon(I::VolumeHigh).size(18);
 let mut v=p.volume;
 if ui.slider(&mut v,0.0..=1.0).w(100).changed(){p.set_volume(v)}
 });
 });
 });
    }
}
