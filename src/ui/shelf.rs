use super::*;
use cpui::Gradient;
pub fn show(ui: &mut Ui, s: &mut AppState) {
    let t = ui.theme();
    let (w, h) = ui.window_size();
    ui.column()
        .w_fill()
        .h((h - if s.local_tracks.is_empty() { 78. } else { 163. }).max(380.))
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
                ui.row().gap(10).items_center().children(|ui| {
                    let b = &mut s.config.bookshelf_settings;
                    ui.text("书脊宽度");
                    ui.slider(&mut b.spine_width, 20.0..=76.0).w(106);
                    ui.text("封面宽度");
                    ui.slider(&mut b.cover_width, 84.0..=200.0).w(106);
                    ui.text("书本高度");
                    ui.slider(&mut b.book_height, 110.0..=260.0).w(106);
                    if ui.button("保存").clicked() {
                        s.worker.save_config_async(s.config.clone());
                        s.bookshelf_settings_open = false
                    }
                });
            }
            if let Some(i) = s.book_edit_index {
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
                let mut rows = Vec::new();
                let mut line = Vec::new();
                let mut used = 0.;
                for i in ids {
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
                    if !line.is_empty() && (list || used + width > w - 350.) {
                        rows.push(std::mem::take(&mut line));
                        used = 0.;
                    }
                    line.push((i, width, height, display, flat));
                    used += width + if grid { 16. } else { 4. };
                }
                if !line.is_empty() {
                    rows.push(line)
                }
                for row in rows {
                    ui.column().w_fill().px(8).children(|ui| {
                        ui.row()
                            .w_fill()
                            .items_end()
                            .pt(if list { 0 } else { 36 })
                            .px(12)
                            .gap(if grid { 16 } else { 4 })
                            .children(|ui| {
                                for (i, width, height, display, flat) in row {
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
                                                    ui.image(img).w(42).h(56);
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
                                    let anim = s.bookshelf_hover_t.get(&i).copied().unwrap_or(0.);
                                    let gold = Color::hex(0xf4d9a0);
                                    let ink = Color::hex(0xfff8e9);
                                    let (lo, hi) = match b.spine_style.as_str() {
                                        "bunko" => (0x0b1726, 0x32465a),
                                        "minimal_foil" => (0x111219, 0x353443),
                                        "oriental_gold" => (0x32101b, 0x663449),
                                        "colorblock" => (0x123943, 0x28798a),
                                        "avant_garde" => (0x171921, 0x474953),
                                        _ => [
                                            (0x102534, 0x275668),
                                            (0x361e16, 0x74513a),
                                            (0x25203e, 0x4c456b),
                                        ][i % 3],
                                    };
                                    let gradient =
                                        Gradient::linear(90., Color::hex(lo), Color::hex(lo))
                                            .via(Color::hex(hi))
                                            .via_at(0.24);
                                    let (_, r) =
                                        ui.column()
                                            .w(width)
                                            .h((if flat { 38. } else { height }) + anim * 14.)
                                            .rounded(3)
                                            .border(1, ink.alpha(0.20))
                                            .bg_gradient(gradient)
                                            .shadow_md()
                                            .items_center()
                                            .justify_center()
                                            .children_with_response(|ui| {
                                                if let Some(img) = if display {
                                                    cover
                                                } else {
                                                    s.book_spine_images.get(&key).or_else(|| {
                                                        if s.config
                                                            .bookshelf_settings
                                                            .cover_spine_pattern
                                                        {
                                                            cover
                                                        } else {
                                                            None
                                                        }
                                                    })
                                                } {
                                                    ui.image(img).w(width - 2.).h((if flat {
                                                        36.
                                                    } else {
                                                        height - 2.
                                                    }) + anim * 14.);
                                                } else if flat || display {
                                                    ui.text(&b.title)
                                                        .text_color(ink)
                                                        .font_bold()
                                                        .truncate();
                                                } else {
                                                    let paper = b.spine_style == "bunko";
                                                    let color = if paper {
                                                        Color::hex(0x182132)
                                                    } else if b.spine_style == "oriental_gold" {
                                                        gold
                                                    } else {
                                                        ink
                                                    };
                                                    ui.column()
                                                        .w(width - 5.)
                                                        .items_center()
                                                        .py(6)
                                                        .bg(if paper {
                                                            ink.alpha(0.91)
                                                        } else {
                                                            ink.alpha(0.)
                                                        })
                                                        .children(|ui| {
                                                            for ch in b.title.chars().take(
                                                                ((height - 24.) / 17.) as usize,
                                                            ) {
                                                                ui.text(ch)
                                                                    .font_bold()
                                                                    .text_size(13)
                                                                    .text_color(color);
                                                            }
                                                        });
                                                }
                                            });
                                    if r.hovered() {
                                        hovered = Some(i);
                                        ui.set_cursor(cpui::CursorIcon::Pointer);
                                    }
                                    if r.clicked() {
                                        s.open_bookshelf_item(i)
                                    }
                                    ui.drag_source(&r, || i);
                                    if let Some(from) = ui.drop_target::<usize>(&r).drop() {
                                        reorder = Some((from, i))
                                    }
                                    ui.context_menu(&r).children(|ui| {
                                        for (pose, label) in [
                                            ("upright", "竖立"),
                                            ("flat", "平躺"),
                                            ("display", "展陈"),
                                        ] {
                                            if ui.menu_item(label).clicked() {
                                                s.set_bookshelf_item_pose(i, pose)
                                            }
                                        }
                                        if ui.menu_item("编辑书籍").clicked() {
                                            s.open_book_editor(i)
                                        }
                                        if ui.menu_item("移出书架").clicked() {
                                            remove = Some(i)
                                        }
                                    });
                                }
                            });
                        if !list && !grid {
                            ui.column()
                                .w_fill()
                                .h(12)
                                .bg_gradient(
                                    Gradient::linear(
                                        180.,
                                        Color::hex(0x63646a),
                                        Color::hex(0x13141b),
                                    )
                                    .via(Color::hex(0x272933)),
                                )
                                .shadow_lg()
                                .children(|_| {});
                        }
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
                    s.remove_from_bookshelf_with_option(&b.platform, &b.album_id, false);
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
        });
}
