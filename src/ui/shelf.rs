use super::*;
use crate::core::settings::BookshelfItem;
use cpui::{Bitmap, Gradient};
const SPINE_STYLE_OPTIONS: [(&str, &str); 8] = [
    ("auto", "随机混搭"),
    ("bunko", "文库贴签"),
    ("colorblock", "拼色头天"),
    ("minimal_foil", "极简烫印"),
    ("oriental_gold", "东方金丝"),
    ("avant_garde", "先锋画册"),
    ("cover", "封面书脊"),
    ("custom_image", "自定义图片"),
];

fn normalize_spine_style(style: &str) -> &'static str {
    match style {
        "bunko" => "bunko",
        "colorblock" => "colorblock",
        "minimal_foil" => "minimal_foil",
        "oriental_gold" => "oriental_gold",
        "avant_garde" => "avant_garde",
        "cover" => "cover",
        "custom_image" => "custom_image",
        _ => "auto",
    }
}

fn resolve_spine_style(
    item: &BookshelfItem,
    global_cover_spine: bool,
    has_cover: bool,
    has_custom_spine: bool,
) -> &'static str {
    match normalize_spine_style(&item.spine_style) {
        "auto" => {
            if has_custom_spine {
                "custom_image"
            } else if has_cover && (global_cover_spine || !item.cover_local_path.trim().is_empty())
            {
                "jacket"
            } else {
                const CURATED: [&str; 5] = [
                    "bunko",
                    "colorblock",
                    "minimal_foil",
                    "oriental_gold",
                    "avant_garde",
                ];
                let mut h: usize = 37;
                for b in item.album_id.bytes().chain(item.title.bytes()) {
                    h = h.wrapping_mul(31).wrapping_add(b as usize);
                }
                CURATED[h % CURATED.len()]
            }
        }
        explicit => explicit,
    }
}

mod cabinet;
const POSES: [(&str, &str); 5] = [
    ("upright", "竖立"),
    ("flat", "平躺"),
    ("lean_left", "左倾"),
    ("lean_right", "右倾"),
    ("display", "展陈"),
];

struct Face {
    w: f32,
    h: f32,
    style: String,
    img: Option<Bitmap>,
    title: String,
    display: bool,
    hide: bool,
}
impl cpui::App for Face {
    fn ui(&mut self, ui: &mut Ui) {
        ui.stack().fill().children(|ui| {
            book_face(
                ui,
                self.w,
                self.h,
                &self.style,
                self.img.as_ref(),
                &self.title,
                self.display,
                self.hide,
            )
        });
    }
}
#[derive(Clone, Copy)]
struct Binding {
    width: f32,
    height: f32,
    c: f32,
    s: f32,
    corners: [(f32, f32); 4],
}
impl Binding {
    fn new(w: f32, h: f32, lean: f32) -> Self {
        let (s, c) = (lean / h).atan().sin_cos();
        let width = w * c + h * s.abs();
        let height = h * c + w * s.abs();
        let corners = [(-w, -h), (w, -h), (w, h), (-w, h)]
            .map(|(x, y)| ((width + x * c - y * s) / 2., (height + x * s + y * c) / 2.));
        Self {
            width,
            height,
            c,
            s,
            corners,
        }
    }
    // Slide the next book toward this one until a separating axis first touches.
    fn advance(self, next: Self) -> f32 {
        let mut distance = f32::INFINITY;
        for (mut a, mut b) in [
            (self.c, self.s),
            (-self.s, self.c),
            (next.c, next.s),
            (-next.s, next.c),
        ] {
            if a.abs() < 0.0001 {
                continue;
            }
            if a < 0. {
                a = -a;
                b = -b;
            }
            let right = self
                .corners
                .map(|(x, y)| x * a + (y - self.height) * b)
                .into_iter()
                .fold(f32::NEG_INFINITY, f32::max);
            let left = next
                .corners
                .map(|(x, y)| x * a + (y - next.height) * b)
                .into_iter()
                .fold(f32::INFINITY, f32::min);
            distance = distance.min((right - left) / a);
        }
        distance
    }
}
pub fn show(ui: &mut Ui, s: &mut AppState) {
    let t = ui.theme();
    let (w, h) = ui.window_size();
    ui.column()
        .w_fill()
        .h((h - if s.local_tracks.is_empty() { 88. } else { 180. }).max(380.))
        .rounded(15)
        .bg(t.surface.alpha(if t.is_dark() { 0.52 } else { 0.75 }))
        .border(1, t.border)
        .p(16)
        .gap(14)
        .children(|ui| {
            ui.row().w_fill().items_center().gap(5).children(|ui| {
                heading(ui, "我的书架");
                ui.text(format!("{} 本", s.config.bookshelf.len())).muted();
                for (code, name) in [
                    ("realistic", "实体仿真"),
                    ("grid", "网格封面"),
                    ("list", "行卡列表"),
                ] {
                    let b = ui.button(name).small();
                    if (if s.config.bookshelf_settings.view_mode == code {
                        b.primary()
                    } else {
                        b.ghost()
                    })
                    .clicked()
                    {
                        s.config.bookshelf_settings.view_mode = code.into();
                        s.worker.save_config_async(s.config.clone())
                    }
                }
                ui.column().fill().children(|_| {});
                let filters = [
                    ("", "全部"),
                    ("local", "本地"),
                    ("lrts", "懒人听书"),
                    ("ximalaya", "喜马拉雅"),
                    ("qidian", "起点听书"),
                ];
                if w < 1240. {
                    let opts = filters.map(|(x, y)| (x.to_string(), y));
                    ui.select(&mut s.bookshelf_filter, &opts).w(110);
                } else {
                    for (code, label) in filters {
                        let b = ui.button(label).aria_label(format!("筛选{label}")).small();
                        if (if code == s.bookshelf_filter {
                            b.primary()
                        } else {
                            b
                        })
                        .clicked()
                        {
                            s.bookshelf_filter = code.into()
                        }
                    }
                }
                if ui
                    .button("导入")
                    .icon(I::Download)
                    .primary()
                    .small()
                    .clicked()
                {
                    if let Some(p) = FileDialog::new().pick_folder() {
                        s.import_local_audiobook(p)
                    }
                }
                if ui.button("书架设置").small().clicked() {
                    s.bookshelf_settings_open = !s.bookshelf_settings_open
                }
            });
            if s.bookshelf_settings_open {
                ui.row().gap(18).children(|ui| {
                    let cfg = &mut s.config.bookshelf_settings;
                    ui.checkbox(&mut cfg.cover_spine_pattern, "自动装帧时截取封面作为书脊");
                    ui.checkbox(&mut cfg.hide_title_meta, "隐藏书名");
                    ui.checkbox(&mut cfg.hide_rotate_button, "隐藏旋转按钮");
                    ui.checkbox(&mut cfg.show_side_switcher, "侧边筛选");
                });
                ui.row().gap(8).items_center().children(|ui| {
                    let cfg = &mut s.config.bookshelf_settings;
                    ui.select(
                        &mut cfg.shelf_style,
                        &[
                            ("3d".to_string(), "立体搁板"),
                            ("flat".to_string(), "平面搁板"),
                        ],
                    )
                    .w(120);
                    ui.select(
                        &mut cfg.cover_style,
                        &[
                            ("solid".to_string(), "实体封面"),
                            ("flat".to_string(), "平面封面"),
                        ],
                    )
                    .w(120);
                    ui.checkbox(
                        &mut cfg.delete_local_on_remove,
                        "移除时提供删除本地文件选项",
                    );
                });

                ui.row().gap(10).items_center().children(|ui| {
                    let b = &mut s.config.bookshelf_settings;
                    ui.text("书脊宽度");
                    ui.slider(&mut b.spine_width, 20.0..=76.0).w(106);
                    ui.text("封面宽度");
                    ui.slider(&mut b.cover_width, 84.0..=200.0).w(106);
                    ui.text("书本高度");
                    ui.slider(&mut b.book_height, 110.0..=260.0).w(106);
                    if ui.button("默认尺寸").clicked() {
                        let d = crate::core::settings::BookshelfSettings::default();
                        b.spine_width = d.spine_width;
                        b.cover_width = d.cover_width;
                        b.book_height = d.book_height;
                    }
                    if ui.button("保存").clicked() {
                        s.worker.save_config_async(s.config.clone());
                        s.bookshelf_settings_open = false
                    }
                });
            }
            if let Some((platform, id, title)) = s.bookshelf_remove_confirm.clone() {
                ui.row().gap(8).items_center().children(|ui| {
                    ui.text(format!(
                        "移除《{}》？",
                        title.chars().take(14).collect::<String>()
                    ));
                    if ui.button("仅移出书架").clicked() {
                        s.remove_from_bookshelf_with_option(&platform, &id, false);
                        s.book_edit_index = None;
                    }
                    if s.config.bookshelf_settings.delete_local_on_remove
                        && ui.button("移除并永久删除本地文件").clicked()
                    {
                        s.remove_from_bookshelf_with_option(&platform, &id, true);
                        s.book_edit_index = None;
                    }
                    if ui.button("取消移除").clicked() {
                        s.bookshelf_remove_confirm = None;
                    }
                });
            }
            if let Some(i) = s.book_edit_index.filter(|&i| i < s.config.bookshelf.len()) {
                ui.row().gap(12).items_center().children(|ui| {
                    if !s.config.bookshelf[i].cover_local_path.is_empty()
                        && ui.button("清除本地封面").small().clicked()
                    {
                        s.set_book_cover_local(i, String::new());
                    }
                    if !s.config.bookshelf[i].spine_local_path.is_empty()
                        && ui.button("清除本地书脊").small().clicked()
                    {
                        s.set_book_spine_local(i, String::new());
                    }
                });
                ui.row().gap(8).items_center().children(|ui| {
                    ui.text_input(&mut s.book_edit_cover_url)
                        .w(175)
                        .placeholder("封面网址");
                    ui.text_input(&mut s.book_edit_spine_url)
                        .w(175)
                        .placeholder("书脊网址");
                    ui.text("书脊装帧");
                    let mut style = normalize_spine_style(&s.config.bookshelf[i].spine_style);
                    if ui.select(&mut style, &SPINE_STYLE_OPTIONS).w(180).changed() {
                        s.set_book_spine_style(i, style)
                    }
                });

                ui.row().w_fill().gap(6).children(|ui| {
                    let b = &s.config.bookshelf[i];
                    let cfg = &s.config.bookshelf_settings;
                    let mut sw = b.custom_width.unwrap_or(cfg.spine_width);
                    let mut cw = b.custom_cover_width.unwrap_or(cfg.cover_width);
                    let mut bh = b.custom_height.unwrap_or(cfg.book_height);
                    ui.text("书脊宽");
                    let a = ui.slider(&mut sw, 20.0..=76.0).w(100).changed();
                    ui.text("封面宽");
                    let c = ui.slider(&mut cw, 84.0..=200.0).w(100).changed();
                    ui.text("书高");
                    let d = ui.slider(&mut bh, 110.0..=260.0).w(100).changed();
                    if a || c || d {
                        s.set_book_custom_size(
                            i,
                            if a { Some(sw) } else { b.custom_width },
                            if c { Some(cw) } else { b.custom_cover_width },
                            if d { Some(bh) } else { b.custom_height },
                            true,
                        )
                    }
                    if ui.button("跟随全局").clicked() {
                        s.set_book_custom_size(i, None, None, None, true)
                    }
                });
                ui.row().w_fill().gap(6).children(|ui| {
                    ui.text_input(&mut s.book_edit_title)
                        .w(170)
                        .placeholder("书名");
                    ui.text_input(&mut s.book_edit_subtitle)
                        .w(150)
                        .placeholder("副标题");
                    if ui.button("封面").clicked() {
                        if let Some(p) = FileDialog::new().pick_file() {
                            s.set_book_cover_local(i, p.display().to_string())
                        }
                    }
                    if ui.button("书脊").clicked() {
                        if let Some(p) = FileDialog::new().pick_file() {
                            s.set_book_spine_local(i, p.display().to_string())
                        }
                    }
                    if ui.button("保存书籍").clicked() {
                        s.save_book_editor()
                    }
                    if ui.button("取消").clicked() {
                        s.book_edit_index = None
                    }
                });
            }
            ui.row().fill().children(|ui| {
                ui.stack().fill().children(|ui| {
                    ui.scroll().scrollbar(s.config.scrollbar_mode.policy()).fill().gap(10).children(|ui| {
                        let ids: Vec<_> = s
                            .config
                            .bookshelf
                            .iter()
                            .enumerate()
                            .filter(|(_, b)| {
                                s.bookshelf_filter.is_empty() || b.platform == s.bookshelf_filter
                            })
                            .map(|(i, _)| i)
                            .collect();
                        let list = s.config.bookshelf_settings.view_mode == "list";
                        let grid = s.config.bookshelf_settings.view_mode == "grid";
                        if ids.is_empty() {
                            ui.text("暂无收藏，可导入本地有声书文件夹，或从在线平台加入书架。")
                                .muted();
                        }
                        let mut remove = None;
                        let mut reorder = None;
                        let mut hovered = None;
                        if list {
                            for &i in &ids {
                                let b = s.config.bookshelf[i].clone();
                                let cover_img = s
                                    .book_covers
                                    .get(&cover_cache_key(&b.platform, &b.album_id))
                                    .cloned();
                                let cover = cover_img.as_ref();
                                ui.row()
                                    .w_fill()
                                    .items_center()
                                    .p(8)
                                    .gap(8)
                                    .rounded(9)
                                    .bg(t.muted)
                                    .children(|ui| {
                                        if let Some(img) = cover {
                                            cropped(ui, img, 42., 56.);
                                        }
                                        let title = b.title.clone();
                                        let platform = b.platform.clone();
                                        ui.column().fill().children(|ui| {
                                            if ui.button(title).ghost().clicked() {
                                                s.open_bookshelf_item(i)
                                            }
                                        });
                                        ui.text(platform).muted();
                                        if ui.button("编辑").clicked() {
                                            s.open_book_editor(i)
                                        }
                                        if ui.button("上移").clicked() {
                                            reorder = Some((i, i.saturating_sub(1)))
                                        }
                                        if ui.button("移出书架").clicked() {
                                            remove = Some(i)
                                        }
                                    });
                            }
                        } else {
                            cabinet::show(ui, s, &ids, w, h, grid, |ui, s, i, r, rotate| {
                                let b = &s.config.bookshelf[i];
                                if rotate {
                                    let pos = POSES.iter().position(|p| p.0 == b.pose).unwrap_or(0);
                                    s.set_bookshelf_item_pose(i, POSES[(pos + 1) % POSES.len()].0);
                                }
                                if r.hovered() {
                                    hovered = Some(i);
                                    ui.set_cursor(cpui::CursorIcon::Pointer);
                                }
                                if !rotate && r.clicked() {
                                    s.open_bookshelf_item(i)
                                }
                                ui.drag_source(&r, || i);
                                if let Some(from) = ui.drop_target::<usize>(&r).drop() {
                                    reorder = Some((from, i))
                                }
                                ui.context_menu(&r).children(|ui| {
                                    for (pose, label) in POSES {
                                        if ui.menu_item(label).clicked() {
                                            s.set_bookshelf_item_pose(i, pose)
                                        }
                                    }
                                    let pos = ids.iter().position(|&id| id == i).unwrap();
                                    if pos > 0 && ui.menu_item("左移").clicked() {
                                        reorder = Some((i, ids[pos - 1]))
                                    }
                                    if pos + 1 < ids.len() && ui.menu_item("右移").clicked() {
                                        reorder = Some((i, ids[pos + 1]))
                                    }
                                    if ui.menu_item("打开专辑").clicked() {
                                        s.open_bookshelf_item(i)
                                    }
                                    ui.submenu("批量摆放").children(|ui| {
                                        for (pose, label) in POSES {
                                            if ui.menu_item(format!("全部{label}")).clicked() {
                                                s.set_all_bookshelf_pose(pose)
                                            }
                                        }
                                    });
                                    ui.submenu("书脊装帧").children(|ui| {
                                        for (style, name) in SPINE_STYLE_OPTIONS {
                                            if ui.menu_item(name).clicked() {
                                                s.set_book_spine_style(i, style)
                                            }
                                        }
                                    });
                                    if ui.menu_item("编辑书籍").clicked() {
                                        s.open_book_editor(i)
                                    }
                                    if ui.menu_item("移出书架").clicked() {
                                        remove = Some(i)
                                    }
                                });
                            });
                        }
                        if s.bookshelf_hovered != hovered {
                            s.bookshelf_hovered = hovered;
                            ui.request_repaint_after(std::time::Duration::from_millis(16));
                        }
                        if let Some((from, to)) = reorder {
                            s.move_bookshelf_item(from, to)
                        }
                        if let Some(i) = remove {
                            let b = s.config.bookshelf[i].clone();
                            s.request_remove_from_bookshelf(&b.platform, &b.album_id);
                        }
                        if !s.local_tracks.is_empty() {
                            heading(ui, &s.local_album_title);
                        }
                        for i in 0..s.local_tracks.len() {
                            if ui.button(&s.local_tracks[i].title).ghost().clicked() {
                                s.local_play_track(i)
                            }
                        }
                    });
                    if s.config.bookshelf_settings.view_mode == "realistic"
                        && !s.config.bookshelf.is_empty()
                    {
                        cabinet::scroll_edges(ui);
                    }
                });
                if s.config.bookshelf_settings.show_side_switcher
                    && s.config.bookshelf_settings.view_mode != "realistic"
                {
                    ui.column().gap(6).children(|ui| {
                        for (key, label) in [
                            ("", "全"),
                            ("local", "本"),
                            ("lrts", "懒"),
                            ("ximalaya", "喜"),
                            ("qidian", "起"),
                        ] {
                            if ui.button(label).small().clicked() {
                                s.bookshelf_filter = key.into()
                            }
                        }
                    });
                }
            });
        });
}

// Clip a centered, uniformly scaled image. The source bitmap stays shared even while hovering.
fn cropped(ui: &mut Ui, img: &Bitmap, w: f32, h: f32) {
    let (iw, ih) = img.size();
    let scale = (w / iw as f32).max(h / ih as f32);
    let (dw, dh) = (iw as f32 * scale, ih as f32 * scale);
    ui.stack().w(w).h(h).overflow_hidden().children(|ui| {
        ui.column()
            .absolute()
            .left((w - dw) * 0.5)
            .top((h - dh) * 0.5)
            .w(dw)
            .h(dh)
            .children(|ui| {
                ui.image(img).size(dw, dh);
            });
    });
}

fn binding_colors(style: &str) -> (u32, u32) {
    match style {
        "bunko" => (0x0b1726, 0x32465a),
        "minimal_foil" => (0x111219, 0x353443),
        "oriental_gold" => (0x32101b, 0x663449),
        "colorblock" => (0x123943, 0x28798a),
        "avant_garde" => (0x171921, 0x474953),
        _ => (0x122435, 0x344c61),
    }
}

fn book_face(
    ui: &mut Ui,
    w: f32,
    h: f32,
    style: &str,
    img: Option<&Bitmap>,
    title: &str,
    display: bool,
    hide: bool,
) {
    let gold = Color::hex(0xe7c476);
    let ivory = Color::hex(0xece6d6);
    let ink = Color::hex(0x221e1a);
    let white = Color::hex(0xffffff);
    let black = Color::hex(0);
    let (lo, hi) = if let Some(bitmap) = img.filter(|_| style == "jacket" && !display) {
        let rgba = bitmap.rgba();
        let mut sum = [0u32; 3];
        let mut count = 0;
        for pixel in rgba.chunks_exact(4).step_by((rgba.len() / 512).max(1)) {
            if pixel[3] < 128 { continue; }
            for i in 0..3 { sum[i] += pixel[i] as u32; }
            count += 1;
        }
        let tone = |scale| sum.iter().fold(0u32, |rgb, c| (rgb << 8) | (12 + *c * scale / (100 * count.max(1))));
        (tone(34u32), tone(49u32))
    } else {
        binding_colors(style)
    };
    if let Some(img) = img.filter(|_| display || style != "jacket") {
        cropped(ui, img, w, h)
    } else {
        ui.column()
            .fill()
            .bg_gradient(
                Gradient::linear(90., Color::hex(lo), Color::hex(lo))
                    .via(Color::hex(hi))
                    .via_at(0.24),
            )
            .children(|_| {});
        if !display {
            match style {
                "colorblock" | "oriental_gold" | "avant_garde" | "jacket" => {
                    let foil = if style == "colorblock" { ivory } else { gold };
                    for y in [h * 0.09, h * 0.89, h * 0.91] {
                        ui.column().absolute().inset_x(w * 0.21).top(y)
                            .h(if style == "avant_garde" { 1.6 } else { 0.85 })
                            .bg(foil.alpha(0.82)).children(|_| {});
                    }
                }
                "minimal_foil" => {
                    for y in [13., h - 12.] {
                        ui.column()
                            .absolute()
                            .inset_x(5)
                            .top(y)
                            .h(1)
                            .bg(gold.alpha(0.8))
                            .children(|_| {});
                    }
                }
                "bunko" => {
                    ui.column()
                        .absolute()
                        .inset_x(5)
                        .bottom(9)
                        .h(8)
                        .rounded(1)
                        .bg(ivory)
                        .children(|_| {});
                }
                _ => {}
            }
        }
    }
    if !display {
        ui.column()
            .absolute()
            .inset(0)
            .bg_gradient(
                Gradient::linear(180., white.alpha(0.14), black.alpha(0.14))
                    .via(black.alpha(0.01))
                    .via_at(0.36),
            )
            .children(|_| {});
        ui.column()
            .absolute()
            .inset(0)
            .bg_gradient(
                Gradient::linear(90., black.alpha(0.10), black.alpha(0.13))
                    .via(white.alpha(0.09))
                    .via_at(0.29),
            )
            .children(|_| {});
    }
    if !hide && (!display || img.is_none()) {
        ui.column().absolute().inset(0).center().children(|ui| {
            if display {
                ui.text(title).font_bold().text_color(white).truncate();
                return;
            }
            let paper = style == "bunko";
            let color = match style {
                "bunko" => ink,
                "oriental_gold" => gold,
                _ => white,
            };
            let reserve = match style {
                "bunko" => 70.,
                "oriental_gold" => 56.,
                "minimal_foil" | "avant_garde" => 48.,
                _ => 42.,
            };
            let fs = (w * 0.38).clamp(10., 14.);
            let limit = (((h - reserve) / (fs * 1.28)).floor() as usize).clamp(2, 11);
            let mut chars = title
                .chars()
                .filter(|ch| !ch.is_whitespace())
                .take(limit + 1)
                .collect::<Vec<_>>();
            if chars.len() > limit {
                chars.truncate(limit);
                chars[limit - 1] = '…';
            }
            ui.column()
                .w(w - 6.)
                .items_center()
                .py(5)
                .rounded(2)
                .bg(if paper { ivory } else { black.alpha(0.) })
                .children(|ui| {
                    for ch in chars {
                        ui.text(ch).text_size(fs).text_color(color);
                    }
                });
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotation_preserves_lengths_and_square_corners() {
        for lean in [-36., 36.] {
            let g = Binding::new(32., 200., lean);
            let [a, b, _, d] = g.corners;
            let u = (b.0 - a.0, b.1 - a.1);
            let v = (d.0 - a.0, d.1 - a.1);
            assert!((u.0.hypot(u.1) - 32.).abs() < 0.001);
            assert!((v.0.hypot(v.1) - 200.).abs() < 0.001);
            assert!((u.0 * v.0 + u.1 * v.1).abs() < 0.005);
        }
    }
    #[test]
    fn contact_tracks_support_height() {
        let high = Binding::new(32., 240., 0.);
        let low = Binding::new(32., 120., 0.);
        let left = Binding::new(32., 200., -36.);
        let right = Binding::new(32., 200., 36.);
        assert!((high.advance(left) - 32.).abs() < 0.001);
        assert!((right.advance(high) - right.width).abs() < 0.001);
        assert!((low.advance(left) - (32. - left.s.abs() * (200. - 120. / left.c))).abs() < 0.001);
        assert!((left.advance(left) - 32. / left.c).abs() < 0.001);
    }

    struct Sample(Bitmap);
    impl cpui::App for Sample {
        fn ui(&mut self, ui: &mut Ui) {
            ui.row().items_start().gap(8).children(|ui| {
                cropped(ui, &self.0, 32., 160.);
                cropped(ui, &self.0, 160., 32.);
            });
        }
    }
    #[test]
    fn spine_preserves_center_and_clips_both_axes() {
        // A square center on a red field must remain square in both orientations.
        let mut data = Vec::new();
        for y in 0..160 {
            for x in 0..160 {
                data.extend(if (64..96).contains(&x) && (64..96).contains(&y) {
                    [0, 255, 0, 255]
                } else {
                    [255, 0, 0, 255]
                });
            }
        }
        let mut h = cpui_test::Harness::with(
            cpui_test::Setup::new().size(240, 192),
            Sample(Bitmap::from_rgba(160, 160, data).unwrap()),
        );
        h.settle();
        let im = h.snapshot();
        let pixel = |x: usize, y: usize| im.pixels[y * im.width as usize + x] & 0xffffff;
        for (x, y) in [(3, 80), (28, 80), (120, 3), (120, 28)] {
            assert_eq!(pixel(x, y), 0x00ff00, "{x},{y}");
        }
        for (x, y) in [(16, 50), (16, 110), (90, 16), (150, 16)] {
            assert_eq!(pixel(x, y), 0xff0000);
        }
        assert_ne!(pixel(36, 80), 0xff0000);
        assert_ne!(pixel(120, 48), 0xff0000);
    }
}
