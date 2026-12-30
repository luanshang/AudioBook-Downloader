use cpui::{Bitmap, Color, Gradient, Theme};

pub fn palette(dark: bool) -> Theme {
    let base = if dark { Theme::dark() } else { Theme::light() };
    let col = |l, d| Color::hex(if dark { d } else { l });
    let mut t = base.with_accent(col(0x353942, 0x494e59)).with_font_size(13);
    t.background = col(0xeaf3f5, 0x34363e);
    t.foreground = col(0x181a20, 0xfffdfa);
    t.surface = col(0xf8f9fb, 0x202328).alpha(if dark { 0.98 } else { 0.99 });
    t.muted = col(0xffffff, 0xffffff).alpha(if dark { 0.085 } else { 0.48 });
    t.muted_foreground = col(0x4a6176, 0xafbbcf);
    t.border = col(0x315575, 0xffffff).alpha(if dark { 0.20 } else { 0.19 });
    t.border_strong = col(0x715d51, 0xffffff).alpha(0.45);
    t.secondary = t.muted;
    t.secondary_foreground = t.foreground;
    t.ring = col(0x147572, 0xb7ead4);
    t.radius = 16.;
    t.radius_lg = 14.;
    t.radius_sm = 14.;
    t.control_height = 32.;
    t.control_height_lg = 40.;
    t.font_size_heading = 18.;
    t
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
pub struct Scene {
    wallpaper: Option<WallpaperWorker>,
    native: Option<(isize, bool, bool)>,
}

#[derive(Default)]
struct Processor(Option<(bool, Bitmap)>, Option<MaterialImage>);

#[derive(Clone)]
struct Request {
    source: Option<Bitmap>,
    radius: u32,
    dark: bool,
    acrylic: bool,
}
impl Request {
    fn same_source(&self, other: &Self) -> bool {
        self.dark == other.dark
            && self.acrylic == other.acrylic
            && self.source.as_ref().map(|b| b.rgba().as_ptr())
                == other.source.as_ref().map(|b| b.rgba().as_ptr())
    }
}

// One job at a time. Intermediate slider positions don't accumulate in a queue.
struct WallpaperWorker {
    sender: std::sync::mpsc::SyncSender<Request>,
    receiver: std::sync::mpsc::Receiver<(Request, Bitmap)>,
    busy: bool,
    ready: Option<(Request, Bitmap)>,
}
impl WallpaperWorker {
    fn new(waker: cpui::Waker) -> Self {
        let (sender, jobs) = std::sync::mpsc::sync_channel::<Request>(1);
        let (done, receiver) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name("wallpaper".into())
            .spawn(move || {
                let mut processor = Processor::default();
                for job in jobs {
                    let source = job
                        .source
                        .clone()
                        .unwrap_or_else(|| processor.image(job.dark));
                    let image =
                        processor.filtered(source, job.radius as f32, job.acrylic, job.dark);
                    if done.send((job, image)).is_err() {
                        break;
                    }
                    waker.wake();
                }
            })
            .expect("wallpaper worker");
        Self {
            sender,
            receiver,
            busy: false,
            ready: None,
        }
    }

    fn request(&mut self, job: Request) -> Option<Bitmap> {
        if let Ok(result) = self.receiver.try_recv() {
            self.busy = false;
            self.ready = Some(result);
        }
        let previous = self.ready.as_ref().filter(|(key, _)| key.same_source(&job));
        if !self.busy && previous.is_none_or(|(key, _)| key.radius != job.radius) {
            self.busy = self.sender.try_send(job).is_ok();
        }
        previous.map(|(_, image)| image.clone())
    }
}

fn frost_opacity(opacity: f32, radius: f32) -> f32 {
    let t = (radius / 60.).clamp(0., 1.);
    opacity + (1. - opacity) * t * t * (3. - 2. * t)
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn desktop_blur(ui: &Ui, last: &mut Option<(isize, bool, bool)>, enabled: bool, dark: bool) {
    use cpui::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let Ok(handle) = ui.window_handle() else {
        return;
    };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return;
    };
    let hwnd = handle.hwnd.get();
    let state = (hwnd, enabled, dark);
    if *last == Some(state) {
        return;
    }
    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(hwnd: isize, attribute: u32, value: *const i32, size: u32) -> i32;
    }
    // A layered presenter or an older compositor can decline Desktop Acrylic.
    // The app's own frost remains effective even if DWM ignores the request.
    if enabled || last.is_some_and(|(old, on, _)| old == hwnd && on) {
        let mode = if enabled { 3 } else { 1 }; // DWMSBT_TRANSIENTWINDOW / DWMSBT_NONE
        // SAFETY: the borrowed window handle is live on its UI thread. Both
        // attributes take a pointer to a 32-bit value for the duration of the call.
        unsafe {
            DwmSetWindowAttribute(hwnd, 20, &i32::from(dark), 4);
            DwmSetWindowAttribute(hwnd, 38, &mode, 4);
        }
    }
    *last = Some(state);
}

struct MaterialImage {
    source: Bitmap,
    key: (u32, bool, bool),
    output: Bitmap,
    resized: image::RgbaImage,
}
impl Processor {
    // Blur the wallpaper once per material change, not every animation frame.
    fn filtered(&mut self, source: Bitmap, radius: f32, acrylic: bool, dark: bool) -> Bitmap {
        let key = (radius.round() as u32, acrylic, dark);
        if key.0 == 0 && !acrylic {
            self.1 = None;
            return source;
        }
        if let Some(hit) = &self.1 {
            if hit.key == key && hit.source.rgba().as_ptr() == source.rgba().as_ptr() {
                return hit.output.clone();
            }
        }
        let (w, h) = source.size();
        let scale = (640. / w.max(h) as f32).min(1.);
        let small = match self.1.take() {
            Some(hit) if hit.source.rgba().as_ptr() == source.rgba().as_ptr() => hit.resized,
            _ => {
                let input = image::ImageBuffer::<image::Rgba<u8>, _>::from_raw(w, h, source.rgba()).unwrap();
                image::imageops::resize(
                    &input,
                    ((w as f32 * scale) as u32).max(1),
                    ((h as f32 * scale) as u32).max(1),
                    image::imageops::FilterType::Triangle,
                )
            }
        };
        let mut filtered = if key.0 == 0 {
            small.clone()
        } else {
            image::imageops::fast_blur(&small, (key.0 as f32 * scale).max(0.5))
        };
        if acrylic {
            for (x, y, pixel) in filtered.enumerate_pixels_mut() {
                let grain = hash(x, y) * 11.;
                for channel in &mut pixel.0[..3] {
                    *channel = (*channel as f32 * 0.76 + if dark { 8. } else { 59. } + grain)
                        .clamp(0., 255.) as u8;
                }
            }
        }
        let output =
            Bitmap::from_rgba(filtered.width(), filtered.height(), filtered.into_raw()).unwrap();
        self.1 = Some(MaterialImage {
            resized: small,
            source,
            key,
            output: output.clone(),
        });
        output
    }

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
                let mut rgb = [44., 45., 48.];
                for (a, p) in [
                    (rose, [7., 8., 15.]),
                    (blue, [4., 4., 5.]),
                    (green, [7., 8., 13.]),
                    (warm, [3., 3., 6.]),
                    (haze, [3., 3., 3.]),
                ] {
                    for k in 0..3 {
                        rgb[k] += p[k] * a * factor;
                    }
                }
                for (k, c) in rgb.into_iter().enumerate() {
                    let v = if dark {
                        c + grain
                    } else {
                        [221., 222., 226.][k] + (c - 40.) * 0.41 + grain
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
    fn frost_reaches_full_coverage_even_on_clear_windows() {
        for base in [0., 0.35, 1.] {
            assert_eq!(frost_opacity(base, 0.), base);
            assert_eq!(frost_opacity(base, 60.), 1.);
            assert!(frost_opacity(base, 20.) <= frost_opacity(base, 40.));
        }
    }

    #[test]
    fn acrylic_is_distinct_and_reuses_its_texture() {
        let mut scene = Processor::default();
        let base = Bitmap::from_rgba(32, 32, [100, 120, 140, 255].repeat(1024)).unwrap();
        let glass = scene.filtered(base.clone(), 12., false, false);
        let acrylic = scene.filtered(base.clone(), 28., true, false);
        assert_ne!(glass.rgba(), acrylic.rgba());
        let again = scene.filtered(base.clone(), 28., true, false);
        assert_eq!(again.rgba().as_ptr(), acrylic.rgba().as_ptr());
        assert_ne!(scene.filtered(base, 28., true, true).rgba(), acrylic.rgba());
    }

    #[test]
    fn backdrop_follows_theme() {
        let mut scene = Processor::default();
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
        if !s.show_disclaimer_modal {
            use ui::state::ShortcutAction;
            let side = if ui.back_pressed() {
                Some("MouseBack")
            } else if ui.forward_pressed() {
                Some("MouseForward")
            } else {
                None
            };
            if let Some(code) = side {
                if s.settings_open && s.recording_shortcut.is_some() {
                    if s.recording_shortcut
                        .is_some_and(|action| action.is_global())
                    {
                        s.push_toast_now("鼠标侧键只能用于应用内快捷键");
                    } else {
                        s.shortcut_draft = code.into();
                    }
                } else if let Some(action) = ShortcutAction::LOCAL
                    .into_iter()
                    .find(|&a| s.shortcut_code(a) == code)
                {
                    let back = action == ShortcutAction::NavBack;
                    if s.settings_open {
                        if back {
                            ui.close_dialog("prefs");
                            s.settings_open = false;
                        }
                    } else if ui.is_dialog_open("qr") || s.xm_login_open {
                        if back {
                            s.xm_close_login();
                            ui.close_dialog("qr");
                        }
                    } else if ui.is_dialog_open("all") {
                        if back {
                            ui.close_dialog("all");
                        }
                    } else {
                        s.trigger_shortcut_action(action, ui);
                    }
                }
            } else if !s.settings_open && !s.xm_login_open {
                for action in ShortcutAction::LOCAL {
                    let key = s.shortcut_code(action).replace("+", "-");
                    if cpui::Shortcut::parse(&key).is_some_and(|chord| ui.shortcut_pressed(chord)) {
                        s.trigger_shortcut_action(action, ui);
                        break;
                    }
                }
            }
        }
        let styled = |dark| {
            let mut t = palette(dark);
            if let Some(&c) =
                [0x6461f2, 0x36c5e6, 0x2fc489, 0xf2b54a, 0xd03a64].get(s.config.accent_index)
            {
                t = t.with_accent(Color::hex(c));
            }
            if s.config.glass_material != "liquid_glass" {
                t.radius = 7.;
                t.radius_sm = 6.;
            }
            t
        };
        ui.set_themes(styled(false), styled(true));
        let t = ui.theme();
        let dark = t.is_dark();
        let (w, h) = ui.window_size();
        let shade = Color::hex(if dark { 0x000000 } else { 0xffffff });

        let radius = if ui.window_maximized() { 0. } else { 12. };
        ui.stack()
            .fill()
            .rounded(radius)
            .overflow_hidden()
            .children(|ui| {
                let c = &s.config;
                let material = c.glass_material.as_str();
                let blur = c.material_blur();
                let opacity = frost_opacity(c.window_opacity.clamp(0., 1.), blur);
                #[cfg(windows)]
                desktop_blur(ui, &mut self.native, blur >= 0.5, dark);
                let clear = (material == "transparent" && blur < 0.5)
                    || (material == "liquid_glass"
                        && c.glass_backdrop == "transparent"
                        && c.wallpaper_preset == 3
                        && c.wallpaper_mode == "dynamic"
                        && blur < 0.5);
                if material == "solid" {
                    ui.column().fill().bg(t.background).children(|_| {});
                } else if clear {
                    ui.column().fill().bg(shade.alpha(opacity)).children(|_| {});
                } else {
                    let custom = s
                        .custom_bg_image
                        .as_ref()
                        .filter(|_| c.wallpaper_mode == "image");
                    let bg = if custom.is_some() && blur < 0.5 && material != "acrylic" {
                        custom.cloned()
                    } else {
                        self.wallpaper
                            .get_or_insert_with(|| WallpaperWorker::new(ui.waker()))
                            .request(Request {
                                source: custom.cloned(),
                                radius: blur.round() as u32,
                                dark,
                                acrylic: material == "acrylic",
                            })
                    };
                    ui.stack().fill().opacity(opacity).children(|ui| {
                        if custom.is_some() || bg.is_none() {
                            ui.column().fill().bg(t.background).children(|_| {});
                        }
                        if let Some(bg) = &bg {
                            ui.image(bg).w(w).h(h);
                        }
                        if custom.is_none() {
                            if let Some(cols) = [
                                [0x2c76ec, 0xd47e48, 0x369ab6],
                                [0x3d7afa, 0x19b8c2, 0x579cff],
                                [0xad80f5, 0xf08abd, 0x80b8f5],
                            ]
                            .get(c.wallpaper_preset)
                            {
                                let phase = s.bg_phase as f32 * 0.22;
                                for (i, (x, y)) in [(0.14, 0.14), (0.85, 0.25), (0.5, 0.85)]
                                    .into_iter()
                                    .enumerate()
                                {
                                    let k = phase + i as f32 * 2.;
                                    let orb = Color::hex(cols[i]);
                                    ui.column()
                                        .absolute()
                                        .left(w * (x - 0.55 + 0.04 * k.sin()))
                                        .top(h * (y - 0.71 + 0.04 * k.cos()))
                                        .w(w * 1.1)
                                        .h(h * 1.42)
                                        .bg_gradient(Gradient::radial(
                                            orb.alpha(if dark { 0.43 } else { 0.32 }),
                                            orb.alpha(0.),
                                        ))
                                        .children(|_| {});
                                }
                                ui.request_repaint();
                            }
                        }
                        let tint = match material {
                            "mica" => 0.72,
                            "mica-alt" => 0.54,
                            "frosted" => 0.28,
                            _ if c.is_glass() && c.glass_backdrop == "system" => 0.16,
                            _ => 0.,
                        };
                        if tint > 0. {
                            let base = if material == "mica-alt" {
                                t.background.mix(t.ring, 0.18)
                            } else {
                                t.surface
                            };
                            ui.column().fill().bg(base.alpha(tint)).children(|_| {});
                        }
                    });
                }
                if c.wallpaper_dim > 0. && material != "solid" && material != "transparent" {
                    ui.column()
                        .fill()
                        .bg(shade.alpha(c.wallpaper_dim.clamp(0., 1.) * 0.7 * opacity))
                        .children(|_| {});
                }

                ui.row().fill().px(8).py(8).gap(8).children(|ui| {
                    sidebar(ui, s);
                    ui.column().fill().px(12).pb(12).gap(4).children(|ui| {
                        titlebar(ui, s);
                        ui.scroll()
                            .scrollbar(s.config.scrollbar_mode.policy())
                            .fill()
                            .gap(12)
                            .children(|ui| ui::content(ui, s));
                        if let Some(t) = &s.toast {
                            ui.text(&t.message).truncate();
                        }
                        if matches!(s.page, Lrts | Ximalaya | Qidian)
                            || s.page == Bookshelf && !s.local_tracks.is_empty()
                        {
                            player(ui, s)
                        }
                    });
                });
            });
        if s.show_disclaimer_modal {
            if !ui.is_dialog_open("legal") {
                ui.open_dialog("legal")
            }
            ui.dialog("legal")
                .w(520)
                .title("版权与免责声明")
                .children(|ui| {
                    ui.text(DISCLAIMER_SHORT);
                    ui.row().w_fill().justify_end().gap(8).children(|ui| {
                        if ui.button("退出").clicked() {
                            ui.close_window()
                        }
                        if ui.button("我已阅读并同意").primary().clicked() {
                            s.acknowledge_disclaimer();
                            ui.close_dialog("legal")
                        }
                    });
                });
        }
        if ui.dialog_dismissed("prefs") {
            s.settings_open = false;
            s.recording_shortcut = None;
        }
        if s.settings_open {
            if !ui.is_dialog_open("prefs") {
                ui.open_dialog("prefs")
            }
            ui.dialog("prefs").w((w - 36.).min(1140.)).children(|ui| {
                ui.row().w_fill().items_center().gap(12).children(|ui| {
                    let accent = ui.theme().ring;
                    ui.text("系统设置").font_bold().text_size(16);
                    ui.text(s.config.material_name()).text_color(accent);
                    ui.column().fill().children(|_| {});
                    if tool(ui, "关闭设置", I::Close) {
                        ui.close_dialog("prefs");
                        s.settings_open = false;
                        s.recording_shortcut = None;
                    }
                });
                ui.row()
                    .w_fill()
                    .h((h - 165.).min(574.))
                    .gap(16)
                    .children(|ui| ui::preferences(ui, s));
            });
        }
    }
}
fn titlebar(ui: &mut Ui, s: &mut AppState) {
    let (name, sub) = match s.page {
        Overview | Settings => (
            "首页",
            format!(
                "本地 {} 个音频 · {} 条缓存",
                s.local_audio_count, s.cache_entries
            ),
        ),
        Bookshelf => (
            "我的书架",
            format!("已收藏 {} 本有声专辑", s.config.bookshelf.len()),
        ),
        Lrts => (
            "懒人听书",
            format!(
                "{} · 已加载 {} 集",
                if s.config.lrts_mode == "wechat" {
                    "微信模式"
                } else {
                    "App 模式"
                },
                s.lrts_tracks.len()
            ),
        ),
        Ximalaya => ("喜马拉雅", "专辑链接或 ID 解析".into()),
        Qidian => ("起点听书", "书籍搜索与试听".into()),
        Convert => (
            "音频转码",
            "MP3 / M4A / FLAC / WAV / WMA / AAC / OGG / OPUS 批量转换".into(),
        ),
        Downloads => (
            "下载进度",
            format!("实时队列与错误详情 · 共 {} 条记录", s.download_tasks.len()),
        ),
        LoginConfig => ("登录配置", "智能解析抓包请求与手动 JSON 键值对配置".into()),
        Guide => (
            "使用说明",
            "快速上手 · 手动抓包步骤 · AI 协作提示词 · 新手引导".into(),
        ),
    };
    ui.row()
        .w_fill()
        .h(48)
        .items_center()
        .gap(2)
        .children(|ui| {
            ui.row()
                .fill()
                .drag_window()
                .items_center()
                .gap(10)
                .children(|ui| {
                    ui.text(name).font_bold().text_size(18);
                    ui.text(format!("·   {sub}")).muted().truncate();
                });
            if tool(ui, "最小化", I::Minus) {
                ui.minimize_window()
            }
            let max = ui.window_maximized();
            if tool(
                ui,
                if max { "还原" } else { "最大化" },
                if max {
                    I::WindowRestore
                } else {
                    I::WindowMaximize
                },
            ) {
                ui.set_window_maximized(!max)
            }
            if tool(ui, "关闭", I::Close) {
                s.save_current_playback_progress(true);
                ui.close_window()
            }
        });
}
fn sidebar(ui: &mut Ui, s: &mut AppState) {
    let t = ui.theme();
    let dark = t.is_dark();
    ui.column()
        .w(224)
        .h_fill()
        .px(9)
        .pb(8)
        .gap(2)
        .children(|ui| {
            ui.row()
                .w_fill()
                .h(52)
                .drag_window()
                .items_center()
                .gap(9)
                .children(|ui| {
                    ui.icon(I::Headphones).size(26);
                    ui.text("有声书下载器").font_bold().text_size(16);
                    ui.text(concat!("v", env!("CARGO_PKG_VERSION")))
                        .text_size(11)
                        .muted();
                });
            for (page, label, icon, group, color) in [
                (Overview, "首页", I::Home, "音频库", 0),
                (Bookshelf, "我的书架", I::Bookmark, "", 0),
                (Lrts, "懒人听书", I::Headphones, "在线平台", 0xff6741),
                (Ximalaya, "喜马拉雅", I::Mic, "", 0xff6338),
                (Qidian, "起点听书", I::Headphones, "", 0xffb143),
                (Convert, "音频转码", I::ArrowLeftRight, "", 0),
                (Downloads, "下载进度", I::Download, "", 0),
                (LoginConfig, "登录配置", I::Key, "", 0),
                (Guide, "使用说明", I::Help, "", 0),
            ] {
                if !group.is_empty() {
                    ui.row().h(24).px(6).items_center().children(|ui| {
                        ui.text(group).text_size(11).muted();
                    });
                }
                if page == Convert {
                    ui.column().fill().children(|_| {});
                }
                let active = page == s.page;
                let n = match page {
                    Bookshelf => s.config.bookshelf.len(),
                    Lrts => s.lrts_tracks.len(),
                    Ximalaya => s.xm_tracks.len(),
                    Qidian => s.qd_chapters.len(),
                    Downloads => s.download_tasks.len(),
                    _ => 0,
                };
                ui.stack()
                    .w_fill()
                    .h(34)
                    .rounded(17)
                    .border(
                        1,
                        if active {
                            t.border_strong
                        } else {
                            t.border.alpha(0.)
                        },
                    )
                    .bg(if active {
                        if s.config.is_glass() {
                            t.muted
                                .alpha((s.config.glass_opacity + 0.045).clamp(0.08, 0.7))
                        } else {
                            t.muted
                        }
                    } else {
                        Color::hex(0).alpha(0.)
                    })
                    .children(|ui| {
                        ui.row().fill().px(10).gap(9).items_center().children(|ui| {
                            ui.icon(icon).size(16).text_color(if color == 0 {
                                t.foreground
                            } else {
                                Color::hex(color)
                            });
                            if active {
                                ui.text(label).font_bold();
                            } else {
                                ui.text(label);
                            }
                            ui.column().fill().children(|_| {});
                            if n > 0 {
                                ui.text(n).muted().text_size(11);
                            }
                        });
                        if ui.button("").aria_label(label).w_fill().ghost().clicked() {
                            if page == LoginConfig {
                                s.open_login_config(None)
                            } else {
                                s.navigate_to(page)
                            }
                        }
                    });
            }
            ui.column()
                .w_fill()
                .border(1, t.border)
                .rounded(9)
                .p(11)
                .gap(6)
                .children(|ui| {
                    if s.player.title.is_empty() {
                        ui.text("本地有声库").muted().text_size(12);
                        ui.text(format!("{} 个音频", s.local_audio_count))
                            .font_bold()
                            .text_size(17);
                        ui.text(format!(
                            "书架 {} 本          缓存 {} 条",
                            s.config.bookshelf.len(),
                            s.cache_entries
                        ))
                        .muted()
                        .text_size(11);
                    } else {
                        ui.text(if s.player.is_playing {
                            "播放中"
                        } else {
                            "已暂停"
                        })
                        .muted();
                        ui.text(&s.player.title).font_bold().truncate();
                        ui.text(format!(
                            "{} / {}     {}×",
                            format_seconds(s.player.position_sec),
                            format_seconds(s.player.duration_sec),
                            s.player.rate
                        ))
                        .text_size(11);
                    }
                });
            ui.row().w_fill().justify_between().pt(4).children(|ui| {
                if ui.button("设置").icon(I::Settings).clicked() {
                    s.settings_open = true
                }
                if tool(ui, "切换主题", if dark { I::Sun } else { I::Moon }) {
                    s.set_appearance(
                        if dark {
                            Appearance::Light
                        } else {
                            Appearance::Dark
                        },
                        ui,
                    )
                }
            });
        });
}

fn player(ui: &mut Ui, s: &mut AppState) {
    ui.column()
        .w_fill()
        .h(88)
        .gap(6)
        .justify_center()
        .children(|ui| {
            ui.row()
                .w_fill()
                .items_center()
                .h(42)
                .gap(8)
                .children(|ui| {
                    ui.row().fill().items_center().gap(10).children(|ui| {
                        ui.icon(I::MusicNote).size(16);
                        ui.text(if s.player.title.is_empty() {
                            "未播放"
                        } else {
                            &s.player.title
                        })
                        .font_bold()
                        .truncate();
                    });
                    if tool(ui, "上一集", I::SkipBack) {
                        s.step_active_track(-1)
                    }
                    let playing = s.player.is_playing;
                    if ui
                        .button(if playing { "暂停" } else { "播放" })
                        .icon(if playing { I::Pause } else { I::Play })
                        .primary()
                        .clicked()
                    {
                        if s.player.title.is_empty() {
                            match s.page {
                                Lrts => s.lrts_play_relative(0),
                                Ximalaya => s.xm_play_relative(0),
                                Qidian => s.qd_play_relative(0),
                                _ => s.local_play_relative(0),
                            }
                        } else {
                            s.player.toggle()
                        }
                    }
                    if tool(ui, "下一集", I::SkipForward) {
                        s.step_active_track(1)
                    }
                    ui.row()
                        .fill()
                        .items_center()
                        .justify_end()
                        .gap(6)
                        .children(|ui| {
                            let queue = ui.button("播放列表").icon(I::List).small().response();
                            ui.popover(&queue).children(|ui| {
                                ui.row()
                                    .w_fill()
                                    .items_center()
                                    .justify_between()
                                    .children(|ui| {
                                        heading_queue(ui);
                                        if tool(ui, "关闭播放列表", I::Close) {
                                            ui.close_popover()
                                        }
                                    });
                                ui.scroll()
                                    .scrollbar(s.config.scrollbar_mode.policy())
                                    .w(360)
                                    .h(320)
                                    .gap(5)
                                    .children(|ui| {
                                        let n = match s.page {
                                            Lrts => s.lrts_tracks.len(),
                                            Ximalaya => s.xm_tracks.len(),
                                            Qidian => s.qd_chapters.len(),
                                            _ => s.local_tracks.len(),
                                        };
                                        if n == 0 {
                                            ui.text("暂无节目").muted();
                                        }
                                        for i in 0..n {
                                            let name = match s.page {
                                                Lrts => &s.lrts_tracks[i].title,
                                                Ximalaya => &s.xm_tracks[i].title,
                                                Qidian => &s.qd_chapters[i].title,
                                                _ => &s.local_tracks[i].title,
                                            };
                                            if ui
                                                .button(format!("{}    {}", i + 1, name))
                                                .ghost()
                                                .w_fill()
                                                .clicked()
                                            {
                                                match s.page {
                                                    Lrts => s.lrts_play_track(i),
                                                    Ximalaya => s.xm_play_track(i),
                                                    Qidian => s.qd_play_chapter(i),
                                                    _ => s.local_play_track(i),
                                                }
                                            }
                                        }
                                    });
                            });
                            let p = &mut s.player;
                            if ui.button(format!("{:.1}x", p.rate)).small().clicked() {
                                p.cycle_rate();
                                s.config.playback_rate = p.rate;
                                s.worker.save_config_async(s.config.clone());
                            }
                            ui.icon(I::VolumeHigh).size(14);
                            ui.text(format!("{:.0}%", p.volume * 100.)).text_size(11);
                            let mut v = p.volume;
                            if ui.slider(&mut v, 0.0..=1.0).w(88).changed() {
                                p.set_volume(v)
                            }
                        });
                });
            ui.row()
                .w_fill()
                .items_center()
                .justify_center()
                .gap(10)
                .children(|ui| {
                    let p = &mut s.player;
                    let mut pos = p.position_sec as f32;
                    ui.text(format_seconds(p.position_sec))
                        .text_size(11)
                        .muted();
                    let width = ui.window_size().0 * 0.45;
                    if ui
                        .slider(&mut pos, 0.0..=(p.duration_sec as f32).max(1.))
                        .w(width)
                        .changed()
                    {
                        p.seek(pos as f64)
                    }
                    ui.text(format_seconds(p.duration_sec))
                        .text_size(11)
                        .muted();
                });
        });
}
fn heading_queue(ui: &mut Ui) {
    ui.text("播放列表").font_bold();
}
pub const DISCLAIMER_SHORT: &str = "本软件仅提供网络资料检索、播放和下载工具。用户必须确保所有操作及下载内容合法合规，并自行承担因侵权、传播、商业使用、账号共享、第三方网站或网络服务引发的全部责任。下载内容仅限合法的学习交流用途，请尊重作者版权并支持原创。完整条款可在设置页面的“版权与免责声明”中查看。使用本软件即表示你已阅读并同意相关声明。";

pub const DISCLAIMER_FULL: &str = "\
一、用户责任声明
用户在使用本软件进行下载等操作时，需自行承担因自身行为而直接或间接引发的一切民事或刑事法律责任。此类责任涵盖但不限于侵权赔偿责任、因违反法律法规而产生的罚款责任，以及因传播非法内容所导致的法律后果等。特别需要强调的是，若用户故意利用本软件下载受版权保护且明确禁止下载的内容，并用于商业盈利、恶意传播等侵权行为，除需承担民事赔偿外，还可能面临刑事诉讼及侵犯著作权罪相关法律责任。

二、版权声明
（1）本软件所涉及的下载资料（包括但不限于文字、数据、图片、图表、照片、软件、音像），其版权完全归原所有者所有。未经版权所有者书面许可，用户不得对下载资料进行修改、复制、分发、传播、展示或嵌入其他作品等操作，否则将构成侵权行为。
（2）若本软件部分内容涉及开源协议，将在相关文档中另行说明开源内容的版权和使用条件，用户应仔细阅读并遵守。

三、损害免责声明
本软件对任何直接、间接、偶然、特殊及继起的损害不承担责任，包括因不正当使用网络服务、网络交易、用户传送的信息变动，或链接网站提供的资料和服务的合法性、完整性、时效性等引发的损害。用户不得利用软件漏洞攻击服务器、传播恶意软件或垃圾邮件。

四、担保免责声明
本软件不提供任何明示或默示担保，不保证服务满足用户要求、持续不中断、及时、安全或无错误。用户通过本软件取得的信息资料的可信性由用户自行判断，并自行承担系统受损或资料丢失的风险。

五、特定情况免责细则
（1）因用户泄露密码、共享账号导致的个人资料泄露，本软件不承担责任，用户应定期更改密码并设置强密码。
（2）因计算机问题、黑客攻击、病毒、政府管制等不可抗力导致的资料泄露、丢失、盗用或篡改，本软件将尽力保护用户资料，但无法对不可抗力后果完全负责。
（3）因第三方网站造成的资料泄露、法律争议，以及使用第三方内容、信息和服务受到的侵害，本软件不承担责任。

六、版权问题与使用限制
因使用本软件产生的版权问题由使用者自行负责。本软件提供的内容仅可在合法合规前提下用于学习交流，禁止未经授权用于教学培训收费等商业活动。若发现软件内有侵犯版权的内容，请及时向软件开发者反馈。

七、下载后处理与支持原创倡议
（1）请用户在下载内容后的24小时内删除。软件可能采取合法合规的技术手段检查用户是否遵守此规定，发现违规时可能限制使用。
（2）为尊重作者版权，请前往资源原始发布网站观看或收听以支持原创，并通过合法打赏、推荐等方式支持作者。";
