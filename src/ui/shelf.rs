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
                "cover"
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

const ROOM: f32 = 26.;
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
    flat: bool,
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
                self.flat,
                self.display,
                self.hide,
            )
        });
    }
}
impl Face {
    fn leaning(&mut self, lean: f32) -> Option<Bitmap> {
        // Rasterize the entire binding once so artwork, foil and lettering lean together.
        thread_local! {static CACHE:std::cell::RefCell<std::collections::HashMap<String,Bitmap>>=Default::default();}
        let key = format!(
            "{:?}",
            (
                self.w,
                self.h,
                lean,
                &self.style,
                &self.title,
                self.hide,
                self.img.as_ref().map(|i| {
                    use std::hash::{DefaultHasher, Hash, Hasher};
                    let mut h = DefaultHasher::new();
                    i.rgba().hash(&mut h);
                    h.finish()
                })
            )
        );
        if let Some(hit) = CACHE.with(|c| c.borrow().get(&key).cloned()) {
            return Some(hit);
        }
        let mut target = cpui::Offscreen::new(self.w, self.h, 2.)
            .ok()?
            .with_threads(1);
        cpui::Context::new(cpui::Theme::dark()).frame(&mut target, self);
        let im = target.snapshot();
        let pad = (lean.abs() * 2.) as usize;
        let stride = im.width as usize + pad;
        let mut data = vec![0; stride * im.height as usize * 4];
        for (y, row) in im.pixels.chunks(im.width as usize).enumerate() {
            let offset = y * pad / (im.height as usize - 1);
            let start = y * stride + if lean < 0. { offset } else { pad - offset };
            for (p, out) in row.iter().zip(data[start * 4..].chunks_exact_mut(4)) {
                out.copy_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, *p as u8, 255]);
            }
        }
        let result = Bitmap::from_rgba(stride as u32, im.height, data)?;
        CACHE.with(|c| {
            let mut c = c.borrow_mut();
            if c.len() >= 128 {
                c.clear()
            }
            c.insert(key, result.clone());
        });
        Some(result)
    }
}
fn depth_faces(ui: &mut Ui, slot: f32, sh: f32, w: f32, h: f32, lean: f32, dx: f32, dy: f32) {
    use cpui::{FillRule, Path};
    ui.canvas(slot, sh).paint(|p| {
        let x = 12. + lean.max(0.);
        let r = x + w;
        let mut pages = Path::new();
        pages
            .move_to(x, 0.)
            .line_to(r, 0.)
            .line_to(r - dx, dy)
            .line_to(x - dx, dy)
            .close();
        p.fill_path(&pages, FillRule::NonZero, Color::hex(0xeadcc0));
        for i in 0..=(dy / 3.) as i32 {
            let y = i as f32 * 3.;
            let l = x - dx * y / dy;
            p.line((l, y), (l + w, y), 0.7, Color::hex(0x745337).alpha(0.42));
        }
        p.line((x, 0.), (x - dx, dy), 2., Color::hex(0x322631));
        let mut cover = Path::new();
        cover
            .move_to(r, 0.)
            .line_to(r - dx, dy)
            .line_to(r - dx - lean, h + dy)
            .line_to(r - lean, h)
            .close();
        p.fill_path(&cover, FillRule::NonZero, Color::hex(0x151622));
        p.line((r, 0.), (r - dx, dy), 1.5, Color::hex(0x584535));
        p.line((x - dx, dy), (r - dx, dy), 1.2, Color::hex(0xffefcb));
        for i in 0..12 {
            let a = i as f32 / 12.;
            let b = (i + 1) as f32 / 12.;
            let mut side = Path::new();
            side.move_to(r - dx * a, dy * a)
                .line_to(r - dx * b, dy * b)
                .line_to(r - dx * b - lean, h + dy * b)
                .line_to(r - dx * a - lean, h + dy * a)
                .close();

            p.fill_path(
                &side,
                FillRule::NonZero,
                Color::hex(0xa89d95).alpha(if i == 10 { 0.55 } else { a * 0.28 }),
            );
        }
    });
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
                ui.scroll().fill().gap(10).children(|ui| {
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
                    let depth = if grid || list { 0. } else { 12. };
                    let mut rows = Vec::new();
                    let mut line = Vec::new();
                    let mut used = 0.;
                    for &i in &ids {
                        let b = s.config.bookshelf[i].clone();
                        let cfg = &s.config.bookshelf_settings;
                        let display = grid || b.pose == "display";
                        let flat = !grid && b.pose == "flat";
                        let height = b
                            .custom_height
                            .unwrap_or(cfg.book_height + ((i * 37 % 19) as f32 - 9.))
                            .clamp(110., 260.);
                        let width = if flat {
                            height
                        } else if display {
                            b.custom_cover_width
                                .unwrap_or(cfg.cover_width)
                                .clamp(84., 200.)
                        } else {
                            b.custom_width.unwrap_or(cfg.spine_width).clamp(20., 76.)
                        };
                        let lean = if grid {
                            0.
                        } else {
                            (match b.pose.as_str() {
                                "lean_left" => -1.,
                                "lean_right" => 1.,
                                _ => 0.,
                            }) * (height * 0.18).round()
                        };
                        let slot = width + depth + lean.abs();
                        if !line.is_empty() && (list || used + slot > w - 350.) {
                            rows.push(std::mem::take(&mut line));
                            used = 0.;
                        }
                        line.push((i, width, height, display, flat, lean, slot));
                        used += slot + if grid { 16. } else { 4. };
                    }
                    if !line.is_empty() {
                        rows.push(line)
                    }
                    for row in rows {
                        ui.column().w_fill().px(8).children(|ui| {
                            if depth > 0. {
                                let slim = s.config.bookshelf_settings.shelf_style == "flat";
                                ui.column()
                                    .absolute()
                                    .left(8)
                                    .right(8)
                                    .bottom(ROOM - if slim { 4. } else { 14. })
                                    .h(if slim { 4. } else { 17. })
                                    .bg_gradient(
                                        Gradient::linear(
                                            180.,
                                            Color::hex(0x848896),
                                            Color::hex(0x141520),
                                        )
                                        .via(Color::hex(0x363946))
                                        .via_at(0.38),
                                    )
                                    .shadow_lg()
                                    .children(|ui| {
                                        if !slim {
                                            ui.column()
                                                .w_fill()
                                                .h(4)
                                                .bg_gradient(Gradient::linear(
                                                    180.,
                                                    Color::hex(0x272932),
                                                    Color::hex(0xb6b7bb),
                                                ))
                                                .children(|_| {});
                                        }
                                    });
                            }
                            ui.row()
                                .w_fill()
                                .items_end()
                                .pt(if list {
                                    0
                                } else if grid {
                                    36
                                } else {
                                    10
                                })
                                .px(12)
                                .gap(if grid { 16 } else { 4 })
                                .children(|ui| {
                                    for (i, width, height, display, flat, lean, slot) in row {
                                        let b = s.config.bookshelf[i].clone();
                                        let key = cover_cache_key(&b.platform, &b.album_id);
                                        let cover_img = s.book_covers.get(&key).cloned();
                                        let cover = cover_img.as_ref();
                                        if list {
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
                                            continue;
                                        }
                                        let anim =
                                            s.bookshelf_hover_t.get(&i).copied().unwrap_or(0.);
                                        let custom = s.book_spine_images.get(&key);
                                        let cfg = &s.config.bookshelf_settings;
                                        let style = resolve_spine_style(
                                            &b,
                                            cfg.cover_spine_pattern,
                                            cover.is_some(),
                                            custom.is_some(),
                                        );
                                        let img = if display {
                                            cover
                                        } else {
                                            match style {
                                                "custom_image" => custom.or(cover),
                                                "cover" => cover,
                                                _ => None,
                                            }
                                        };
                                        let face_h = if flat {
                                            b.custom_width
                                                .unwrap_or(cfg.spine_width)
                                                .clamp(20., 76.)
                                        } else {
                                            height
                                        };
                                        let solid = depth > 0. && cfg.cover_style != "flat";
                                        let dx = if solid { 2. + 10. * anim } else { 0. };
                                        let dy = if depth > 0. { 2. + 24. * anim } else { 0. };
                                        let x = depth - dx;
                                        let sh = face_h + if grid { 0. } else { ROOM + 2. };
                                        let mut face = Face {
                                            w: width,
                                            h: face_h,
                                            style: style.into(),
                                            img: img.cloned(),
                                            title: b.title.clone(),
                                            flat,
                                            display,
                                            hide: cfg.hide_title_meta,
                                        };
                                        let headroom = if grid { 0. } else { 26. };
                                        let mut rotate = false;
                                        let (_, r) = ui
                                            .stack()
                                            .w(slot)
                                            .h(sh + headroom)
                                            .overflow_hidden()
                                            .children_with_response(|ui| {
                                                if solid {
                                                    ui.stack()
                                                        .absolute()
                                                        .left(0)
                                                        .top(headroom)
                                                        .w(slot)
                                                        .h(sh)
                                                        .children(|ui| {
                                                            depth_faces(
                                                                ui, slot, sh, width, face_h, lean,
                                                                dx, dy,
                                                            )
                                                        });
                                                }
                                                ui.stack()
                                                    .absolute()
                                                    .left(x)
                                                    .top(headroom + dy)
                                                    .w(width + lean.abs())
                                                    .h(face_h)
                                                    .rounded(2)
                                                    .overflow_hidden()
                                                    .children(|ui| {
                                                        if lean != 0.
                                                            && let Some(image) = face.leaning(lean)
                                                        {
                                                            ui.image(&image)
                                                                .w(width + lean.abs())
                                                                .h(face_h);
                                                        } else {
                                                            cpui::App::ui(&mut face, ui);
                                                        }
                                                    });
                                                if !grid && !cfg.hide_rotate_button && anim > 0.1 {
                                                    ui.column()
                                                        .absolute()
                                                        .left((slot - 30.) * 0.5)
                                                        .top(0)
                                                        .children(|ui| {
                                                            rotate = ui
                                                                .button("↻")
                                                                .aria_label("旋转书本")
                                                                .small()
                                                                .clicked();
                                                        });
                                                }
                                            });
                                        if rotate {
                                            let pos = POSES
                                                .iter()
                                                .position(|p| p.0 == b.pose)
                                                .unwrap_or(0);
                                            s.set_bookshelf_item_pose(
                                                i,
                                                POSES[(pos + 1) % POSES.len()].0,
                                            );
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
                                            if pos + 1 < ids.len() && ui.menu_item("右移").clicked()
                                            {
                                                reorder = Some((i, ids[pos + 1]))
                                            }
                                            if ui.menu_item("打开专辑").clicked() {
                                                s.open_bookshelf_item(i)
                                            }
                                            ui.submenu("批量摆放").children(|ui| {
                                                for (pose, label) in POSES {
                                                    if ui
                                                        .menu_item(format!("全部{label}"))
                                                        .clicked()
                                                    {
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

fn book_face(
    ui: &mut Ui,
    w: f32,
    h: f32,
    style: &str,
    img: Option<&Bitmap>,
    title: &str,
    flat: bool,
    display: bool,
    hide: bool,
) {
    let gold = Color::hex(0xe7c476);
    let ivory = Color::hex(0xece6d6);
    let ink = Color::hex(0x221e1a);
    let white = Color::hex(0xffffff);
    let black = Color::hex(0);
    let (lo, hi) = match style {
        "bunko" => (0x0b1726, 0x32465a),
        "minimal_foil" => (0x111219, 0x353443),
        "oriental_gold" => (0x32101b, 0x663449),
        "colorblock" => (0x123943, 0x28798a),
        "avant_garde" => (0x171921, 0x474953),
        _ => (0x122435, 0x344c61),
    };
    if let Some(img) = img {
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
        if !flat && !display {
            match style {
                "colorblock" => {
                    ui.column()
                        .absolute()
                        .inset_x(0)
                        .top(0)
                        .h((h * 0.23).clamp(24., 54.))
                        .bg(Color::hex(0x49b9c6))
                        .children(|_| {});
                }
                "oriental_gold" => {
                    ui.column()
                        .absolute()
                        .inset_x(3.5)
                        .inset_y(6)
                        .border(1, gold.alpha(0.56))
                        .items_center()
                        .justify_between()
                        .children(|ui| {
                            for _ in 0..2 {
                                ui.text("❖").text_size(10).text_color(gold);
                            }
                        });
                }
                "avant_garde" => {
                    ui.column()
                        .absolute()
                        .left(0)
                        .inset_y(0)
                        .w((w * 0.22).clamp(5., 11.))
                        .bg(gold)
                        .children(|_| {});
                    ui.column()
                        .absolute()
                        .inset_x(0)
                        .bottom(10)
                        .h(12)
                        .bg(gold.alpha(0.28))
                        .children(|_| {});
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
        for (left, c) in [(0., white.alpha(0.22)), (w - 4., black.alpha(0.44))] {
            ui.column()
                .absolute()
                .left(left)
                .inset_y(0)
                .w(4)
                .bg_gradient(Gradient::linear(90., black.alpha(0.32), black.alpha(0.02)).via(c))
                .children(|_| {});
        }
        ui.column()
            .absolute()
            .inset_x(0)
            .bottom(0)
            .h(3)
            .bg(black.alpha(0.28))
            .children(|_| {});
    }
    if !hide && (!display || img.is_none()) {
        ui.column().absolute().inset(0).center().children(|ui| {
            if flat || display {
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
                        ui.text(ch).font_bold().text_size(fs).text_color(color);
                    }
                });
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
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
