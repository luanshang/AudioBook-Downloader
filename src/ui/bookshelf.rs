//! 「书架」页面：支持三种布局（实体仿真书架 / 网格封面 / 行卡列表）、单本五态独立摆放
//! （竖立 / 平躺 / 左倾 / 右倾 / 展陈）、右侧竖型快速切换条，以及完整的「书架设置」弹窗。

use crate::core::settings::{BookshelfItem, BookshelfSettings, cover_cache_key};
use crate::ui::glass::{
    GlassTheme, glass_badge, glass_card, glass_modal_panel, glass_pill, glass_row, icon_import,
    rgb,
};
use crate::ui::{player_bar, scrollable_box};
use crate::ui::state::AppState;
use rune::tok::motion;
use rune::{
    Color, Cursor, Drag, El, FileDialogOptions, Shape, SurfaceFit, TextStyle, Tx, col, el, row,
    text,
};
use rune_kit::{Button, ButtonVariant, Dialog, Kit, Slider, TextInput};
use std::f32::consts::FRAC_PI_2;
use std::rc::Rc;

const GRID_COLS: usize = 5;
const BOOK_SLOT_W: f32 = 160.0;
const BOOK_COVER_W: f32 = 144.0;
const BOOK_COVER_H: f32 = 204.0;
const SPINE_ROW_MAX_W: f32 = 960.0;

const POSE_OPTIONS: [(&str, &str); 5] = [
    ("upright", "竖立"),
    ("flat", "平躺"),
    ("lean_left", "左倾"),
    ("lean_right", "右倾"),
    ("display", "展陈"),
];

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
            } else if has_cover && (global_cover_spine || !item.cover_local_path.trim().is_empty()) {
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

fn normalize_pose(pose: &str) -> &str {
    match pose {
        "flat" | "lean_left" | "lean_right" | "display" | "upright" => pose,
        _ => "upright",
    }
}

fn normalize_view_mode(mode: &str) -> &str {
    match mode {
        "grid" | "3d" => "grid",
        "list" => "list",
        _ => "realistic",
    }
}

pub fn view(s: &AppState, k: &Kit, g: &GlassTheme, layer: &mut Vec<El>) -> El {
    let bs = &s.config.bookshelf_settings;
    let filter = s.bookshelf_filter.as_str();
    let mode = normalize_view_mode(&bs.view_mode);

    let view_toggle = row()
        .center_y()
        .gap(4.0)
        .padding(3.0)
        .radius(9.0)
        .fill(g.surface_sunken)
        .border(1.0, g.rim_subtle)
        .child(mode_pill(g, "实体仿真", "realistic", mode == "realistic", "shelf-mode-realistic"))
        .child(mode_pill(g, "网格封面", "grid", mode == "grid", "shelf-mode-grid"))
        .child(mode_pill(g, "行卡列表", "list", mode == "list", "shelf-mode-list"));

    let right_controls = row()
        .center_y()
        .gap(6.0)
        .child(filter_pill(g, "全部", "", filter.is_empty(), "shelf-filter-all"))
        .child(filter_pill(g, "本地", "local", filter == "local", "shelf-filter-local"))
        .child(filter_pill(g, "懒人听书", "lrts", filter == "lrts", "shelf-filter-lrts"))
        .child(filter_pill(g, "喜马拉雅", "ximalaya", filter == "ximalaya", "shelf-filter-xm"))
        .child(filter_pill(g, "起点听书", "qidian", filter == "qidian", "shelf-filter-qd"))
        .child(
            glass_pill(g, true)
                .key("shelf-import-btn")
                .h(30.0)
                .px(11.0)
                .gap(5.0)
                .on_press_tx(|_: &mut AppState, tx: &mut Tx| {
                    let opts = FileDialogOptions {
                        title: "选择本地有声书文件夹".into(),
                        ..Default::default()
                    };
                    tx.open_folder(opts, |s: &mut AppState, res, _| {
                        if let Ok(Some(path)) = res {
                            s.import_local_audiobook(path);
                        }
                    });
                })
                .child(icon_import(13.5, g.accent_contrast))
                .child(
                    text("导入")
                        .font(TextStyle::new(12.0, 600.0))
                        .color(g.accent_contrast),
                ),
        )
        .child(
            glass_pill(g, s.bookshelf_settings_open)
                .key("shelf-settings-btn")
                .h(30.0)
                .px(11.0)
                .on_press(|s: &mut AppState| s.bookshelf_settings_open = true)
                .child(
                    text("书架设置")
                        .font(TextStyle::new(12.0, 500.0))
                        .color(if s.bookshelf_settings_open {
                            g.accent_contrast
                        } else {
                            g.text_primary
                        }),
                ),
        );

    let header = row()
        .w_full()
        .center_y()
        .justify_between()
        .gap(10.0)
        .child(
            row()
                .center_y()
                .gap(10.0)
                .child(
                    text("我的书架")
                        .font(TextStyle::new(16.0, 600.0))
                        .color(g.text_primary),
                )
                .child(glass_badge(
                    g,
                    &format!("{} 本", s.config.bookshelf.len()),
                    Some(g.accent),
                ))
                .child(view_toggle),
        )
        .child(right_controls);

    let visible_items: Vec<(usize, &BookshelfItem)> = s
        .config
        .bookshelf
        .iter()
        .enumerate()
        .filter(|(_, item)| filter.is_empty() || item.platform == filter)
        .collect();

    let body = if visible_items.is_empty() {
        col()
            .w_full()
            .py(64.0)
            .center()
            .gap(8.0)
            .child(
                text("★ 书架还是空的")
                    .font(TextStyle::new(15.0, 600.0))
                    .color(g.text_primary),
            )
            .child(
                text("在懒人听书、喜马拉雅或起点打开任意专辑后，点击「加入书架」即可收藏到这里。")
                    .font(TextStyle::new(12.5, 400.0))
                    .color(g.text_muted),
            )
    } else {
        match mode {
            "realistic" => build_realistic_bookshelf(s, g, bs, &visible_items),
            "grid" => build_grid_bookshelf(s, g, bs, &visible_items),
            _ => build_list_bookshelf(g, &visible_items),
        }
    };

    // 书架右侧竖型快速切换条（拟真书架下自动禁用）
    let show_right_rail = bs.show_side_switcher && mode != "realistic";
    let main_area = if show_right_rail {
        row()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(10.0)
            .child(scrollable_box("bookshelf-scroll", k, body))
            .child(build_right_side_switcher(g, filter))
    } else {
        scrollable_box("bookshelf-scroll", k, body)
    };

    // 「右键摆放姿态菜单」、「管理书架 -> 书架设置」、「编辑书籍信息」与「移除书籍确认」浮层
    build_bookshelf_context_menu(s, g, layer);
    build_bookshelf_settings_dialog(s, k, g, layer);
    build_book_editor_dialog(s, k, g, layer);
    build_bookshelf_remove_confirm_dialog(s, k, g, layer);

    let mut card = glass_card(g)
        .key("page-bookshelf")
        .w_full()
        .h_full()
        .min_h(0.0)
        .padding(18.0)
        .gap(12.0)
        .child(header)
        .child(main_area);

    if !s.player.title.is_empty() || !s.local_tracks.is_empty() {
        let bar = player_bar(
            s,
            k,
            g,
            "",
            |s| s.step_active_track(-1),
            |s| {
                if s.player.title.is_empty() && !s.local_tracks.is_empty() {
                    s.local_play_track(s.local_current_track.unwrap_or(0));
                } else {
                    s.player.toggle();
                }
            },
            |s| s.step_active_track(1),
        );
        card = card.child(bar);
    }

    card
}

fn build_bookshelf_remove_confirm_dialog(
    s: &AppState,
    _k: &Kit,
    g: &GlassTheme,
    layer: &mut Vec<El>,
) {
    let Some((platform, album_id, title)) = s.bookshelf_remove_confirm.clone() else {
        return;
    };
    let p_keep = platform.clone();
    let a_keep = album_id.clone();
    let p_del = platform;
    let a_del = album_id;

    let panel = glass_modal_panel(g)
        .key("bookshelf-remove-confirm")
        .w(460.0)
        .padding(20.0)
        .gap(14.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    text("从书架移除")
                        .font(TextStyle::new(15.5, 650.0))
                        .color(g.text_primary),
                )
                .child(
                    row()
                        .key("shelf-remove-close")
                        .role("button")
                        .size(26.0, 26.0)
                        .center()
                        .radius(7.0)
                        .fill(g.surface_pill)
                        .hover(g.surface_row_hover)
                        .cursor(Cursor::Pointer)
                        .on_press(|s: &mut AppState| s.bookshelf_remove_confirm = None)
                        .child(text("✕").font(TextStyle::new(11.5, 600.0)).color(g.text_secondary)),
                ),
        )
        .child(
            text(format!("即将从书架移除《{title}》，是否一并删除本地已下载文件？"))
                .font(TextStyle::new(13.5, 500.0))
                .color(g.text_primary)
                .wrap()
                .w_full(),
        )
        .child(
            text("选择「仅移出书架」将保留本地音频文件；选择「一并删除本地文件」将永久删除对应目录，不可恢复。")
                .font(TextStyle::new(11.5, 400.0))
                .color(g.text_muted)
                .wrap()
                .w_full(),
        )
        .child(
            row()
                .w_full()
                .justify_end()
                .gap(8.0)
                .child(
                    glass_pill(g, false)
                        .key("shelf-remove-cancel")
                        .h(32.0)
                        .px(14.0)
                        .on_press(|s: &mut AppState| s.bookshelf_remove_confirm = None)
                        .child(
                            text("取消")
                                .font(TextStyle::new(12.0, 500.0))
                                .color(g.text_secondary),
                        ),
                )
                .child(
                    glass_pill(g, false)
                        .key("shelf-remove-only")
                        .h(32.0)
                        .px(14.0)
                        .on_press(move |s: &mut AppState| {
                            s.remove_from_bookshelf_with_option(&p_keep, &a_keep, false);
                        })
                        .child(
                            text("仅移出书架")
                                .font(TextStyle::new(12.0, 600.0))
                                .color(g.text_primary),
                        ),
                )
                .child(
                    glass_pill(g, false)
                        .key("shelf-remove-with-files")
                        .h(32.0)
                        .px(14.0)
                        .fill(g.danger.alpha(0.18))
                        .hover(g.danger.alpha(0.30))
                        .border(1.0, g.danger.alpha(0.55))
                        .on_press(move |s: &mut AppState| {
                            s.remove_from_bookshelf_with_option(&p_del, &a_del, true);
                        })
                        .child(
                            text("一并删除本地文件")
                                .font(TextStyle::new(12.0, 600.0))
                                .color(g.danger),
                        ),
                ),
        );

    layer.push(
        row()
            .key("shelf-remove-backdrop")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .center()
            .fill(Color::BLACK.alpha(if g.dark { 0.36 } else { 0.18 }))
            .on_press(|s: &mut AppState| s.bookshelf_remove_confirm = None)
            .child(el().on_press(|_: &mut AppState| {}).child(panel)),
    );
}

// ========================================================================= //
// 书架右侧竖型控制条（网格/列表视图快速切换平台；拟真书架自动禁用）
// ========================================================================= //
fn build_right_side_switcher(g: &GlassTheme, filter: &str) -> El {
    let items = [
        ("", "全", "全部平台"),
        ("local", "本", "本地导入"),
        ("lrts", "懒", "懒人听书"),
        ("ximalaya", "喜", "喜马拉雅"),
        ("qidian", "起", "起点听书"),
    ];
    let mut rail = col()
        .key("shelf-right-switcher")
        .w(38.0)
        .py(8.0)
        .px(4.0)
        .gap(6.0)
        .center_y()
        .radius(10.0)
        .fill(g.surface_sunken)
        .border(1.0, g.rim_subtle);

    for (val, short, label) in items {
        let active = filter == val;
        rail = rail.child(
            row()
                .key(format!("shelf-rail-{val}"))
                .role("button")
                .label(label)
                .size(28.0, 32.0)
                .center()
                .radius(7.0)
                .fill(if active { g.accent_solid } else { Color::TRANSPARENT })
                .hover(if active { g.accent_solid.alpha(0.9) } else { g.surface_row_hover })
                .cursor(Cursor::Pointer)
                .motion(motion::SNAPPY)
                .on_press(move |s: &mut AppState| s.bookshelf_filter = val.to_string())
                .child(
                    text(short)
                        .font(TextStyle::new(12.0, if active { 700.0 } else { 500.0 }))
                        .color(if active { g.accent_contrast } else { g.text_secondary }),
                ),
        );
    }
    rail
}

// ========================================================================= //
// 书本右键菜单（摆放姿态 / 左右移位 / 编辑信息 / 打开专辑 / 移除 / 批量摆放）
// ========================================================================= //
fn build_bookshelf_context_menu(s: &AppState, g: &GlassTheme, layer: &mut Vec<El>) {
    let Some((idx, raw_x, raw_y)) = s.bookshelf_context_menu else {
        return;
    };
    let Some(item) = s.config.bookshelf.get(idx) else {
        return;
    };

    let cur_pose = normalize_pose(&item.pose);
    let plat_key = item.platform.clone();
    let album_id = item.album_id.clone();
    let (plat_label, plat_color) = platform_meta(g, &item.platform);
    let total = s.config.bookshelf.len();

    let menu_w = 248.0f32;
    let menu_x = raw_x.clamp(12.0, 1140.0);
    let menu_y = raw_y.clamp(12.0, 470.0);

    // 透明背景遮罩：点击空白处、再次右键或按 Esc 立即收起菜单
    let backdrop = el()
        .key("shelf-context-backdrop")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(Color::TRANSPARENT)
        .on_press(|s: &mut AppState| s.close_bookshelf_context_menu())
        .on_secondary_press(|s: &mut AppState, _, _| s.close_bookshelf_context_menu())
        .on_escape(|s: &mut AppState, _| s.close_bookshelf_context_menu());

    let mut pose_row_1 = row().w_full().gap(5.0);
    let mut pose_row_2 = row().w_full().gap(5.0);
    for (i, (pose_key, pose_label)) in POSE_OPTIONS.iter().enumerate() {
        let active = cur_pose == *pose_key;
        let pill = glass_pill(g, active)
            .key(format!("pose-btn-{pose_key}"))
            .grow(1.0)
            .h(27.0)
            .px(6.0)
            .center()
            .on_press(move |s: &mut AppState| s.set_bookshelf_item_pose(idx, pose_key))
            .child(
                text(*pose_label)
                    .font(TextStyle::new(11.5, if active { 650.0 } else { 500.0 }))
                    .color(if active { g.accent_contrast } else { g.text_primary }),
            );
        if i < 3 {
            pose_row_1 = pose_row_1.child(pill);
        } else {
            pose_row_2 = pose_row_2.child(pill);
        }
    }

    let menu_item = |key: &'static str, label: &'static str, danger: bool, on_click: fn(&mut AppState, usize)| {
        row()
            .key(key)
            .role("button")
            .label(label)
            .w_full()
            .h(30.0)
            .px(10.0)
            .center_y()
            .radius(7.0)
            .fill(Color::TRANSPARENT)
            .hover(if danger {
                Color { r: g.danger.r, g: g.danger.g, b: g.danger.b, a: 0.14 }
            } else {
                g.surface_row_hover
            })
            .cursor(Cursor::Pointer)
            .motion(motion::SNAPPY)
            .on_press(move |s: &mut AppState| on_click(s, idx))
            .child(
                text(label)
                    .font(TextStyle::new(12.0, 500.0))
                    .color(if danger { g.danger } else { g.text_primary }),
            )
    };

    let panel = glass_modal_panel(g)
        .key("shelf-context-menu")
        .pin(Some(menu_x), Some(menu_y), None, None)
        .w(menu_w)
        .padding(10.0)
        .gap(8.0)
        // 标题头
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(6.0)
                .px(2.0)
                .child(
                    text(format!("《{}》", item.title))
                        .font(TextStyle::new(12.5, 650.0))
                        .color(g.text_primary)
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                )
                .child(glass_badge(g, plat_label, Some(plat_color))),
        )
        // 摆放姿态（5 态）
        .child(
            col()
                .w_full()
                .gap(5.0)
                .child(
                    text("摆放姿态")
                        .font(TextStyle::new(11.0, 600.0))
                        .color(g.text_muted)
                        .px(2.0),
                )
                .child(pose_row_1)
                .child(pose_row_2),
        )
        // 左右移位
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(if idx > 0 {
                    glass_pill(g, false)
                        .key("pose-move-left")
                        .grow(1.0)
                        .h(26.0)
                        .center()
                        .on_press(move |s: &mut AppState| s.move_bookshelf_item(idx, idx - 1))
                        .child(
                            text("← 左移")
                                .font(TextStyle::new(11.5, 500.0))
                                .color(g.text_primary),
                        )
                } else {
                    row()
                        .grow(1.0)
                        .h(26.0)
                        .center()
                        .radius(7.0)
                        .fill(g.surface_sunken)
                        .child(
                            text("← 左移")
                                .font(TextStyle::new(11.5, 500.0))
                                .color(g.text_muted),
                        )
                })
                .child(if idx + 1 < total {
                    glass_pill(g, false)
                        .key("pose-move-right")
                        .grow(1.0)
                        .h(26.0)
                        .center()
                        .on_press(move |s: &mut AppState| s.move_bookshelf_item(idx, idx + 1))
                        .child(
                            text("右移 →")
                                .font(TextStyle::new(11.5, 500.0))
                                .color(g.text_primary),
                        )
                } else {
                    row()
                        .grow(1.0)
                        .h(26.0)
                        .center()
                        .radius(7.0)
                        .fill(g.surface_sunken)
                        .child(
                            text("右移 →")
                                .font(TextStyle::new(11.5, 500.0))
                                .color(g.text_muted),
                        )
                }),
        )
        // 单本操作
        .child(
            col()
                .w_full()
                .gap(2.0)
                .child(menu_item("pose-edit-book", "✎ 编辑书籍信息", false, |s, i| {
                    s.close_bookshelf_context_menu();
                    s.open_book_editor(i);
                }))
                .child(menu_item("pose-open-album", "打开专辑详情", false, |s, i| {
                    s.open_bookshelf_item(i);
                }))
                .child(
                    row()
                        .key("pose-remove-album")
                        .role("button")
                        .label("移出书架")
                        .w_full()
                        .h(30.0)
                        .px(10.0)
                        .center_y()
                        .radius(7.0)
                        .fill(Color::TRANSPARENT)
                        .hover(Color { r: g.danger.r, g: g.danger.g, b: g.danger.b, a: 0.14 })
                        .cursor(Cursor::Pointer)
                        .motion(motion::SNAPPY)
                        .on_press(move |s: &mut AppState| {
                            s.close_bookshelf_context_menu();
                            s.request_remove_from_bookshelf(&plat_key, &album_id);
                        })
                        .child(
                            text("移出书架")
                                .font(TextStyle::new(12.0, 500.0))
                                .color(g.danger),
                        ),
                ),
        )
        // 批量快捷摆放
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(
                    glass_pill(g, false)
                        .key("pose-all-upright")
                        .grow(1.0)
                        .h(26.0)
                        .center()
                        .on_press(|s: &mut AppState| {
                            s.set_all_bookshelf_pose("upright");
                            s.close_bookshelf_context_menu();
                        })
                        .child(
                            text("全部竖立")
                                .font(TextStyle::new(11.0, 500.0))
                                .color(g.text_secondary),
                        ),
                )
                .child(
                    glass_pill(g, false)
                        .key("pose-all-display")
                        .grow(1.0)
                        .h(26.0)
                        .center()
                        .on_press(|s: &mut AppState| {
                            s.set_all_bookshelf_pose("display");
                            s.close_bookshelf_context_menu();
                        })
                        .child(
                            text("全部展陈")
                                .font(TextStyle::new(11.0, 500.0))
                                .color(g.text_secondary),
                        ),
                ),
        );

    layer.push(backdrop);
    layer.push(panel);
}

// ========================================================================= //
// 1. 实体仿真书架（支持书宽/书高全局等比缩放、纯净书脊、封面书脊、隐藏旋转钮、封面/书架样式）
// ========================================================================= //
fn build_realistic_bookshelf(
    s: &AppState,
    g: &GlassTheme,
    bs: &BookshelfSettings,
    items: &[(usize, &BookshelfItem)],
) -> El {
    let base_spine_w = bs.spine_width.clamp(20.0, 76.0);
    let base_cover_w = bs.cover_width.clamp(84.0, 200.0);
    let base_h = bs.book_height.clamp(110.0, 260.0);

    let mut rows: Vec<Vec<(usize, &BookshelfItem)>> = Vec::new();
    let mut cur_row: Vec<(usize, &BookshelfItem)> = Vec::new();
    let mut cur_w = 0.0f32;

    for &(idx, item) in items {
        let w = realistic_slot_width(item, base_spine_w, base_cover_w, base_h);
        let gap = if cur_row.is_empty() { 0.0 } else { 2.0 };
        if !cur_row.is_empty() && cur_w + gap + w > SPINE_ROW_MAX_W {
            rows.push(std::mem::take(&mut cur_row));
            cur_w = 0.0;
        }
        cur_w += if cur_row.is_empty() { w } else { 2.0 + w };
        cur_row.push((idx, item));
    }
    if !cur_row.is_empty() {
        rows.push(cur_row);
    }

    // 预计算每本书所在的 (真实索引, 行号, 槽位中心X)，用于任意混宽书脊/展陈/平躺书本的精准拖拽排序
    let mut layout_vec: Vec<(usize, usize, f32)> = Vec::with_capacity(items.len());
    for (row_idx, row_items) in rows.iter().enumerate() {
        let mut cx_cursor = 18.0f32;
        for (pos_in_row, &(idx, item)) in row_items.iter().enumerate() {
            if pos_in_row > 0 {
                cx_cursor += 1.5;
            }
            let sw = realistic_slot_width(item, base_spine_w, base_cover_w, base_h);
            layout_vec.push((idx, row_idx, cx_cursor + sw * 0.5));
            cx_cursor += sw;
        }
    }
    let layout: Rc<[(usize, usize, f32)]> = Rc::from(layout_vec);
    let row_stride_y = (base_h + 18.0 + 15.0 + 26.0).max(160.0);

    let mut shelves = col().w_full().pt(12.0).px(8.0).gap(26.0);

    for (row_idx, row_items) in rows.into_iter().enumerate() {
        // 按当前行所有书的实际最大高度计算架高，确保每本书底部牢牢落座在搁板底座上、增高时严格向上延伸！
        let row_max_h = row_items
            .iter()
            .map(|(_, item)| match normalize_pose(&item.pose) {
                "flat" => spine_thickness(item, base_spine_w) + 8.0,
                "display" => item.custom_height.unwrap_or(base_h).clamp(110.0, 260.0),
                _ => spine_height(item, base_h),
            })
            .fold(base_h, f32::max);
        let row_shelf_h = (row_max_h + 18.0).max(136.0);

        // 紧贴肩并肩排列（1.5px 微缝，模拟真实实体书架紧密相靠）
        let mut book_row = row().w_full().px(18.0).gap(1.5);
        for (idx, item) in row_items {
            let selected = s.bookshelf_pose_target == Some(idx);
            let hovered = s.bookshelf_hovered == Some(idx);
            let pull_t = s.bookshelf_pull_progress(idx);
            let edit_mode = s.bookshelf_edit_pose;
            book_row = book_row.child(realistic_shelf_item(
                s,
                g,
                bs,
                idx,
                item,
                selected,
                hovered,
                pull_t,
                edit_mode,
                base_spine_w,
                base_cover_w,
                base_h,
                row_shelf_h,
                &layout,
                row_stride_y,
            ));
        }

        let shelf_unit = col()
            .key(format!("shelf-spine-row-{row_idx}"))
            .w_full()
            .gap(0.0)
            .child(book_row.paint_order(10))
            .child(shelf_board(g, row_idx, bs.shelf_style != "flat"));

        shelves = shelves.child(shelf_unit);
    }

    shelves
}

fn realistic_slot_width(
    item: &BookshelfItem,
    base_spine_w: f32,
    base_cover_w: f32,
    base_h: f32,
) -> f32 {
    let w = spine_thickness(item, base_spine_w);
    let h = spine_height(item, base_h);
    let cw = item.custom_cover_width.unwrap_or(base_cover_w).clamp(84.0, 200.0);
    match normalize_pose(&item.pose) {
        "flat" => (h * 0.88).clamp(112.0, 230.0) + 4.0,
        "lean_left" | "lean_right" => (w + h * 0.22).max(w + 26.0),
        "display" => cw + 10.0,
        _ => w,
    }
}

fn spine_thickness(item: &BookshelfItem, base_w: f32) -> f32 {
    if let Some(cw) = item.custom_width {
        return cw.clamp(20.0, 84.0);
    }
    let mut h: usize = 17;
    for b in item.album_id.bytes() {
        h = h.wrapping_mul(31).wrapping_add(b as usize);
    }
    let jitter = (h % 4) as f32 * (base_w * 0.07);
    (base_w + jitter).clamp(20.0, 84.0)
}

fn spine_height(item: &BookshelfItem, base_h: f32) -> f32 {
    if let Some(ch) = item.custom_height {
        return ch.clamp(110.0, 260.0);
    }
    let mut h: usize = 53;
    for b in item.title.bytes() {
        h = h.wrapping_mul(33).wrapping_add(b as usize);
    }
    let jitter = (h % 5) as f32 * (base_h * 0.032);
    (base_h - 10.0 + jitter).clamp(110.0, 260.0)
}

#[allow(clippy::too_many_arguments)]
fn realistic_shelf_item(
    s: &AppState,
    g: &GlassTheme,
    bs: &BookshelfSettings,
    idx: usize,
    item: &BookshelfItem,
    selected: bool,
    hovered: bool,
    pull_t: f32,
    edit_mode: bool,
    base_spine_w: f32,
    base_cover_w: f32,
    base_h: f32,
    shelf_h: f32,
    layout: &Rc<[(usize, usize, f32)]>,
    row_stride_y: f32,
) -> El {
    let pose = normalize_pose(&item.pose);
    // 书架槽位宽度严格固定：悬停抽书绝不挤压、推动左右邻书！
    let slot_w = realistic_slot_width(item, base_spine_w, base_cover_w, base_h);
    let drag_active = s.bookshelf_drag.as_ref().filter(|d| d.active);
    let dragging_self = drag_active.filter(|d| d.from_idx == idx);
    let drop_target = drag_active.filter(|d| d.to_idx == idx && d.from_idx != idx);
    let eff_pull_t = if drag_active.is_some() { 0.0 } else { pull_t };

    let book_el = match pose {
        "flat" => render_flat_book(
            s, g, bs, idx, item, selected, hovered, eff_pull_t, edit_mode, base_spine_w, base_h,
            Rc::clone(layout), row_stride_y,
        ),
        "lean_left" => render_spine_book(
            s, g, bs, idx, item, selected, hovered, eff_pull_t, edit_mode, base_spine_w, base_h,
            -0.19, Rc::clone(layout), row_stride_y,
        ),
        "lean_right" => render_spine_book(
            s, g, bs, idx, item, selected, hovered, eff_pull_t, edit_mode, base_spine_w, base_h,
            0.19, Rc::clone(layout), row_stride_y,
        ),
        "display" => {
            let cw = item.custom_cover_width.unwrap_or(base_cover_w).clamp(84.0, 200.0);
            let ch = item.custom_height.unwrap_or(base_h).clamp(110.0, 260.0);
            shelf_book_cover_inner(
                s, g, bs, idx, item, selected, edit_mode, true, cw, ch,
                Rc::clone(layout), row_stride_y,
            )
        }
        _ => render_spine_book(
            s, g, bs, idx, item, selected, hovered, eff_pull_t, edit_mode, base_spine_w, base_h,
            0.0, Rc::clone(layout), row_stride_y,
        ),
    };

    let mut slot = col()
        .key(format!("spine-slot-{idx}"))
        .w(slot_w)
        .h(shelf_h)
        .center_y()
        .paint_order(if dragging_self.is_some() {
            60
        } else if eff_pull_t > 0.01 || selected {
            20
        } else {
            0
        })
        .on_hover_change(move |s: &mut AppState, is_in: bool, tx: &mut Tx| {
            if !s.bookshelf_drag.as_ref().is_some_and(|d| d.active) {
                s.set_bookshelf_hovered(idx, is_in, tx);
            }
        });

    if let Some(drag) = dragging_self {
        slot = slot
            .offset(drag.dx, drag.dy)
            .scale(1.04)
            .opacity(0.92);
    }

    slot = slot.child(el().grow(1.0)).child(book_el);

    if let Some(drag) = drop_target {
        let on_left = drag.from_idx > idx;
        slot = slot.child(
            el().pin(
                if on_left { Some(-1.5) } else { None },
                Some(8.0),
                if on_left { None } else { Some(-1.5) },
                Some(2.0),
            )
            .w(3.0)
            .radius(2.0)
            .fill(g.accent)
            .shadow(0.0, 10.0, g.shadow_glow)
            .inert(),
        );
    }

    slot
}

/// 竖立 / 左倾 / 右倾 拟真立体书脊（真实封面截取 + 仅左右边缘数像素曲面折光 + 60fps 平滑不遮挡 3D 抽书）
#[allow(clippy::too_many_arguments)]
fn render_spine_book(
    s: &AppState,
    g: &GlassTheme,
    bs: &BookshelfSettings,
    idx: usize,
    item: &BookshelfItem,
    selected: bool,
    hovered: bool,
    pull_t: f32,
    edit_mode: bool,
    base_w: f32,
    base_h: f32,
    angle_rad: f32,
    layout: Rc<[(usize, usize, f32)]>,
    row_stride_y: f32,
) -> El {
    let w = spine_thickness(item, base_w);
    let h = spine_height(item, base_h);
    let t = pull_t.clamp(0.0, 1.0);
    let pulled = hovered || selected || t > 0.15;

    // 连续 3D 抽书投影（书脊正面宽度 front_w == w 严格不变，槽位宽度 total_w == w 严格不变）：
    // - t=0 时 side_dx=0, pull_dy=0 -> 顶部仅为 1px 细线，书底齐平搁板
    // - t=1 时书体沿左下斜前方抽出 (-side_dx, +pull_dy)，书脊正面宽度始终保持原宽 w 不变，
    //   后缘锚定在槽位 [0..w] 内（右侧立体封贴齐 x=w 不挤压也不遮挡右侧邻书）！
    let side_dx = 10.0 * t;
    let pull_dy = 9.0 * t;
    let front_x = -side_dx;
    let front_w = w;
    let total_w = w;

    let font_scale = (w / 38.0).min(h / 172.0).clamp(0.58, 1.35);
    let title_fs = (12.0 * font_scale).clamp(8.0, 15.5);
    let (top_c, bot_c, foil) = book_jacket_palette(&item.album_id, &item.title);
    let cover_key = cover_cache_key(&item.platform, &item.album_id);
    let raw_cover_img = s.book_covers.get(&cover_key);
    let raw_spine_img = s.book_spine_images.get(&cover_key);
    let resolved_style = resolve_spine_style(
        item,
        bs.cover_spine_pattern,
        raw_cover_img.is_some(),
        raw_spine_img.is_some(),
    );
    let active_spine_img = match resolved_style {
        "custom_image" => raw_spine_img.or(raw_cover_img),
        "cover" => raw_cover_img,
        _ => None,
    };
    let chrome_reserve = match resolved_style {
        "bunko" => 70.0,
        "oriental_gold" => 56.0,
        "minimal_foil" | "avant_garde" => 48.0,
        _ => 42.0,
    };
    let max_chars = ((h - chrome_reserve).max(20.0) / (title_fs * 1.24))
        .floor()
        .clamp(2.0, 11.0) as usize;

    let mut vertical_title = col().center_y().gap(1.0);
    if !bs.hide_title_meta {
        let total_chars = item.title.chars().filter(|c| !c.is_whitespace()).count();
        let mut chars: Vec<String> = item
            .title
            .chars()
            .filter(|c| !c.is_whitespace())
            .take(max_chars)
            .map(|c| c.to_string())
            .collect();
        if total_chars > max_chars {
            if let Some(last) = chars.last_mut() {
                *last = "…".into();
            }
        }
        let title_color = match resolved_style {
            "bunko" => rgb(34, 30, 26),
            "oriental_gold" => rgb(246, 224, 168),
            _ => Color::WHITE,
        };
        for ch in chars {
            vertical_title = vertical_title.child(
                text(ch)
                    .font(TextStyle::new(title_fs, 700.0))
                    .color(title_color),
            );
        }
        // 仅文库贴签使用米白纸签容器，其余书脊直接呈现纯净竖排文字（不添加阴影背景）
        if resolved_style == "bunko" {
            let label_w = (front_w - 6.0).max(12.0);
            vertical_title = vertical_title
                .w(label_w)
                .px(2.0)
                .py(5.0)
                .radius(2.0)
                .fill(rgb(236, 230, 214))
                .border(0.8, Color::BLACK.alpha(0.18));
        }
    }

    let paper_top = if g.dark { rgb(224, 218, 204) } else { rgb(242, 238, 228) };
    let paper_line = Color::BLACK.alpha(0.14 * t);
    let cover_rim = if active_spine_img.is_some() { rgb(18, 20, 26) } else { top_c };
    let side_cover = if active_spine_img.is_some() {
        rgb(24, 26, 34)
    } else {
        Color {
            r: bot_c.r * 0.62,
            g: bot_c.g * 0.62,
            b: bot_c.b * 0.62,
            a: 1.0,
        }
    };

    // 连续插值的 3D 顶面平行四边形 + 紧密衔接的右侧立体封面：
    // 未抽出 (t <= 0.002) 时书上方仅呈现 1px 细锐顶棱线；抽出过程书脊宽保持 w 不变，平滑向前左下方抽出
    let pull_shape = if t <= 0.002 {
        Shape::new().line(
            [0.5, 0.5],
            [w - 0.5, 0.5],
            1.2,
            rune::LineCap::Butt,
            Color::WHITE.alpha(if g.dark { 0.34 } else { 0.55 }),
        )
    } else {
        let y_mid1 = pull_dy * 0.34;
        let x_off1 = -side_dx * 0.34;
        let y_mid2 = pull_dy * 0.67;
        let x_off2 = -side_dx * 0.67;
        Shape::new()
            // 1. 顶面书页平行四边形（后缘锚定 [0..w]，前缘随 t 滑至 [-side_dx..w-side_dx]，宽度恒为 w）
            .fill(
                vec![
                    [front_x + 0.5, pull_dy],
                    [front_x + w - 0.5, pull_dy],
                    [w - 0.5, 0.0],
                    [0.5, 0.0],
                ],
                paper_top,
            )
            // 顶面纸页纹理细线
            .line(
                [x_off1 + 2.0, y_mid1],
                [w + x_off1 - 2.0, y_mid1],
                0.7,
                rune::LineCap::Butt,
                paper_line,
            )
            .line(
                [x_off2 + 2.0, y_mid2],
                [w + x_off2 - 2.0, y_mid2],
                0.7,
                rune::LineCap::Butt,
                paper_line,
            )
            // 顶面硬壳封皮边框（左斜边、右斜边、后上棱、前交界线）
            .line([front_x + 0.5, pull_dy], [0.5, 0.0], 1.8, rune::LineCap::Butt, cover_rim)
            .line([front_x + w - 0.5, pull_dy], [w - 0.5, 0.0], 1.8, rune::LineCap::Butt, cover_rim)
            .line([0.5, 0.5], [w - 0.5, 0.5], 1.0, rune::LineCap::Butt, Color::WHITE.alpha(0.24 * t))
            .line([front_x + 0.5, pull_dy], [front_x + w - 0.5, pull_dy], 1.0, rune::LineCap::Butt, Color::BLACK.alpha(0.50 * t))
            // 2. 右侧立体书封侧面（左缘无缝贴合书脊右棱，右缘紧贴 x=w 槽位右界，不推动也不遮挡右侧邻书）
            .fill(
                vec![
                    [front_x + w, pull_dy],
                    [w, 0.0],
                    [w, h],
                    [front_x + w, h + pull_dy],
                ],
                side_cover,
            )
            // 侧封后半段自然纵深暗化（越靠书架深处越暗）
            .fill(
                vec![
                    [w - side_dx * 0.55, pull_dy * 0.55],
                    [w, 0.0],
                    [w, h],
                    [w - side_dx * 0.55, h + pull_dy * 0.55],
                ],
                Color::BLACK.alpha(0.32 * t),
            )
            // 侧封前棱微弱折角光与后界暗缝
            .line([front_x + w + 0.3, pull_dy], [front_x + w + 0.3, h + pull_dy], 0.9, rune::LineCap::Butt, Color::WHITE.alpha(0.18 * t))
            .line([w - 0.4, 0.0], [w - 0.4, h], 1.0, rune::LineCap::Butt, Color::BLACK.alpha(0.55 * t))
    };

    // 旋转/姿态按钮：隐藏旋转按钮开启时完全透明但依旧可点击；未悬停时收起保持书脊整洁
    let rot_visible = !bs.hide_rotate_button && (pulled || edit_mode);
    let rot_btn_size = (16.0 * font_scale).clamp(12.0, 20.0);
    let rot_btn = row()
        .key(format!("spine-pose-trigger-{idx}"))
        .role("button")
        .label("调整此书摆放姿态")
        .size(rot_btn_size, rot_btn_size)
        .center()
        .radius(4.0)
        .fill(if rot_visible {
            Color::BLACK.alpha(0.38)
        } else {
            Color::TRANSPARENT
        })
        .hover(if bs.hide_rotate_button {
            Color::TRANSPARENT
        } else {
            g.accent_solid
        })
        .cursor(Cursor::Pointer)
        .on_press_tx(move |s: &mut AppState, tx: &mut Tx| {
            let (x, y) = tx.press_point().map(|p| (p.window_x, p.window_y)).unwrap_or((360.0, 220.0));
            s.open_bookshelf_context_menu(idx, x, y);
        })
        .child(
            text("⟲")
                .font(TextStyle::new((9.5 * font_scale).clamp(7.5, 12.0), 700.0))
                .color(if rot_visible {
                    Color::WHITE.alpha(0.92)
                } else {
                    Color::TRANSPARENT
                }),
        );

    let (grad_top, grad_bot) = match resolved_style {
        "minimal_foil" => (rgb(34, 37, 45), rgb(22, 24, 30)),
        "oriental_gold" => (
            Color { r: top_c.r * 0.78, g: top_c.g * 0.72, b: top_c.b * 0.78, a: 1.0 },
            Color { r: bot_c.r * 0.68, g: bot_c.g * 0.64, b: bot_c.b * 0.70, a: 1.0 },
        ),
        "bunko" => (top_c, bot_c),
        "colorblock" => (bot_c, Color { r: bot_c.r * 0.85, g: bot_c.g * 0.85, b: bot_c.b * 0.85, a: 1.0 }),
        "avant_garde" => (rgb(28, 30, 36), rgb(18, 20, 26)),
        _ => (top_c, bot_c),
    };

    // 精准实体书脊边缘曲面高光：最外侧 0~3px 保持曲面折暗，亮光向内移至约 4~6px 书脊肩部柔和过渡，中段平整通透
    let edge_w = (front_w * 0.26).clamp(8.0, 11.0);
    let left_edge_curve = el()
        .pin(Some(0.0), Some(0.0), None, Some(0.0))
        .w(edge_w)
        .linear_gradient(
            FRAC_PI_2,
            [
                (0.00, Color::BLACK.alpha(0.44)),
                (0.24, Color::BLACK.alpha(0.16)),
                (0.48, Color::WHITE.alpha(0.15)),
                (0.74, Color::WHITE.alpha(0.04)),
                (1.00, Color::TRANSPARENT),
            ],
        );
    let right_edge_curve = el()
        .pin(None, Some(0.0), Some(0.0), Some(0.0))
        .w(edge_w)
        .linear_gradient(
            FRAC_PI_2,
            [
                (0.00, Color::TRANSPARENT),
                (0.26, Color::WHITE.alpha(0.03)),
                (0.52, Color::WHITE.alpha(0.12)),
                (0.76, Color::BLACK.alpha(0.20)),
                (1.00, Color::BLACK.alpha(0.48)),
            ],
        );

    let mut spine_face = el()
        .key(format!("spine-face-{idx}"))
        .pin(Some(front_x), Some(pull_dy), None, None)
        .size(front_w, h)
        .radius(1.0)
        .gradient(grad_top, grad_bot)
        .border(
            if selected { 1.8 } else { 0.5 },
            if selected {
                g.accent
            } else {
                Color::BLACK.alpha(0.48)
            },
        )
        .shadow(
            2.0 + 9.0 * t,
            6.0 + 16.0 * t,
            if selected {
                g.shadow_glow
            } else {
                Color {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: (if g.dark { 0.48 } else { 0.20 }) + 0.28 * t,
                }
            },
        )
        .cursor(Cursor::Grab)
        .on_drag(move |s: &mut AppState, d: &mut Drag, tx: &mut Tx| {
            s.handle_bookshelf_drag(idx, &layout, row_stride_y, edit_mode, d, tx);
        })
        .on_secondary_press(move |s: &mut AppState, p, _| {
            s.open_bookshelf_context_menu(idx, p.x, p.y);
        });

    // 所有书脊内部元素统一置于硬裁切容器 spine_inner 中，确保文库贴签、花纹、文字严格作用于书脊内，绝不突出覆盖书架！
    let mut spine_inner = el()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .radius(1.0)
        .clip_fade(0.0, 0.0, 0.0, 0.0);

    // 封面书脊 / 自定义图片：真实图片居中裁剪铺满书脊；其余款式渲染对应精致装帧装饰层
    if let Some(img) = active_spine_img {
        spine_inner = spine_inner.child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .radius(1.0)
                .pixels_fit(img.pixels(), SurfaceFit::Fill),
        );
    } else {
        match resolved_style {
            "colorblock" => {
                // 拼色头天：顶部 23% 撞色头天区块 + 细分隔线
                spine_inner = spine_inner.child(
                    el().pin(Some(0.0), Some(0.0), Some(0.0), None)
                        .h((h * 0.23).clamp(24.0, 54.0))
                        .fill(foil.alpha(0.84))
                        .border_sides([0.0, 0.0, 1.5, 0.0], Color::BLACK.alpha(0.28)),
                );
            }
            "oriental_gold" => {
                // 东方金丝：内嵌双金丝装饰边线
                let gold = rgb(228, 192, 110);
                spine_inner = spine_inner.child(
                    el().pin(Some(3.5), Some(6.0), Some(3.5), Some(6.0))
                        .radius(1.0)
                        .border(0.8, gold.alpha(0.55)),
                );
            }
            "avant_garde" => {
                // 先锋画册：左侧几何撞色色条 + 底部编辑色块
                spine_inner = spine_inner
                    .child(
                        el().pin(Some(0.0), Some(0.0), None, Some(0.0))
                            .w((front_w * 0.22).clamp(5.0, 11.0))
                            .fill(foil.alpha(0.88)),
                    )
                    .child(
                        el().pin(Some(0.0), None, Some(0.0), Some(10.0))
                            .h(12.0)
                            .fill(foil.alpha(0.26)),
                    );
            }
            _ => {}
        }
    }

    let top_deco = match resolved_style {
        "minimal_foil" => el()
            .w((front_w - 10.0).max(6.0))
            .h(1.0)
            .fill(rgb(220, 200, 152).alpha(0.75)),
        "oriental_gold" => text("❖")
            .font(TextStyle::new((9.0 * font_scale).clamp(7.0, 11.0), 500.0))
            .color(rgb(232, 198, 118).alpha(0.85)),
        "bunko" | "colorblock" | "avant_garde" | "cover" | "custom_image" => el(),
        _ => el()
            .w((front_w - 8.0).max(6.0))
            .h(1.5)
            .radius(1.0)
            .fill(foil.alpha(0.65)),
    };
    let bot_deco = match resolved_style {
        "bunko" => el()
            .w((front_w - 10.0).max(8.0))
            .h(8.0)
            .radius(2.0)
            .fill(rgb(236, 230, 214).alpha(0.82))
            .border(0.6, Color::BLACK.alpha(0.20)),
        "minimal_foil" => el()
            .w((front_w - 10.0).max(6.0))
            .h(1.0)
            .fill(rgb(220, 200, 152).alpha(0.60)),
        "oriental_gold" => text("❖")
            .font(TextStyle::new((9.0 * font_scale).clamp(7.0, 11.0), 500.0))
            .color(rgb(232, 198, 118).alpha(0.75)),
        "avant_garde" => el()
            .w((front_w - 8.0).max(8.0))
            .h(3.0)
            .fill(foil.alpha(0.92)),
        "colorblock" | "cover" | "custom_image" => el().h(4.0),
        _ => el()
            .w((front_w - 8.0).max(6.0))
            .h(1.5)
            .radius(1.0)
            .fill(foil.alpha(0.45)),
    };

    spine_inner = spine_inner
        // 仅左右交界处几像素的曲面折光与暗缝（书脊中间大面积保持平整）
        .child(left_edge_curve)
        .child(right_edge_curve)
        // 底部轻微接地暗影
        .child(
            el().pin(Some(0.0), None, Some(0.0), Some(0.0))
                .h(3.5)
                .fill(Color::BLACK.alpha(0.28)),
        )
        .child(
            col()
                .w_full()
                .h_full()
                .pt(5.0)
                .pb(6.0)
                .px(2.0)
                .center_y()
                .justify_between()
                .child(
                    col()
                        .w_full()
                        .center_y()
                        .gap(3.0)
                        .child(el().size(rot_btn_size, rot_btn_size))
                        .child(top_deco),
                )
                .child(vertical_title)
                .child(bot_deco),
        );

    spine_face = spine_face.child(spine_inner);

    // 旋转按钮作为独立同级层悬浮于书脊顶部，点击姿态钮绝不误触发书脊拖拽/打开
    let rot_btn_overlay = rot_btn.pin(
        Some(front_x + (front_w - rot_btn_size) * 0.5),
        Some(pull_dy + 5.0),
        None,
        None,
    );

    el().key(format!("spine-book-{idx}"))
        .size(total_w, h)
        .rotate(angle_rad)
        .shape(pull_shape)
        .on_secondary_press(move |s: &mut AppState, p, _| {
            s.open_bookshelf_context_menu(idx, p.x, p.y);
        })
        .child(spine_face)
        .child(rot_btn_overlay)
}

/// 平躺姿态（随书宽/书高等比缩放 + 60fps 平滑抽出立体感）
#[allow(clippy::too_many_arguments)]
fn render_flat_book(
    s: &AppState,
    g: &GlassTheme,
    bs: &BookshelfSettings,
    idx: usize,
    item: &BookshelfItem,
    selected: bool,
    hovered: bool,
    pull_t: f32,
    edit_mode: bool,
    base_w: f32,
    base_h: f32,
    layout: Rc<[(usize, usize, f32)]>,
    row_stride_y: f32,
) -> El {
    let t = pull_t.clamp(0.0, 1.0);
    let pulled = hovered || selected || t > 0.15;
    let flat_w = (base_h * 0.88).clamp(112.0, 220.0);
    let flat_h = base_w.clamp(24.0, 62.0);
    let font_scale = (flat_h / 40.0).clamp(0.65, 1.3);
    let (top_c, bot_c, foil) = book_jacket_palette(&item.album_id, &item.title);
    let cache_k = cover_cache_key(&item.platform, &item.album_id);
    let cover_img = s.book_covers.get(&cache_k);
    let custom_spine_img = s.book_spine_images.get(&cache_k);
    let style = resolve_spine_style(
        item,
        bs.cover_spine_pattern,
        cover_img.is_some(),
        custom_spine_img.is_some(),
    );
    let bg_img = match style {
        "custom_image" => custom_spine_img.or(cover_img),
        "cover" => cover_img,
        _ => None,
    };
    let (plat_label, _) = platform_meta(g, &item.platform);
    let border_c = if selected { g.accent } else { Color::WHITE.alpha(0.20) };
    let border_w = if selected { 1.8 } else { 0.8 };

    let rot_visible = !bs.hide_rotate_button && (pulled || edit_mode);
    let rot_btn = row()
        .key(format!("flat-pose-trigger-{idx}"))
        .role("button")
        .label("调整此书摆放姿态")
        .size(18.0, 18.0)
        .center()
        .radius(4.0)
        .fill(if rot_visible {
            Color::BLACK.alpha(0.36)
        } else {
            Color::TRANSPARENT
        })
        .hover(if bs.hide_rotate_button {
            Color::TRANSPARENT
        } else {
            g.accent_solid
        })
        .cursor(Cursor::Pointer)
        .on_press_tx(move |s: &mut AppState, tx: &mut Tx| {
            let (x, y) = tx.press_point().map(|p| (p.window_x, p.window_y)).unwrap_or((360.0, 220.0));
            s.open_bookshelf_context_menu(idx, x, y);
        })
        .child(
            text("⟲")
                .font(TextStyle::new(10.0, 700.0))
                .color(if rot_visible {
                    Color::WHITE.alpha(0.92)
                } else {
                    Color::TRANSPARENT
                }),
        );

    let title_col = if bs.hide_title_meta {
        el().grow(1.0)
    } else {
        col()
            .grow(1.0)
            .min_w(0.0)
            .gap(1.0)
            .child(
                text(&item.title)
                    .font(TextStyle::new((11.5 * font_scale).clamp(8.5, 14.0), 650.0))
                    .color(Color::WHITE)
                    .truncate(),
            )
            .child(
                text(plat_label)
                    .font(TextStyle::new((8.5 * font_scale).clamp(7.0, 11.0), 500.0))
                    .color(Color::WHITE.alpha(0.72))
                    .truncate(),
            )
    };

    col()
        .key(format!("flat-book-{idx}"))
        .w(flat_w)
        .gap(0.0)
        .offset(0.0, -4.0 * t)
        .scale(1.0 + 0.03 * t)
        .child({
            let mut spine_box = el()
                .w(flat_w)
                .h(flat_h)
                .radius(4.0)
                .gradient(top_c, bot_c)
                .border(border_w, border_c)
                .shadow(
                    if pulled { 9.0 } else { 4.0 },
                    if pulled { 18.0 } else { 10.0 },
                    if selected {
                        g.shadow_glow
                    } else {
                        Color { r: 0.0, g: 0.0, b: 0.0, a: if g.dark { 0.62 } else { 0.24 } }
                    },
                );
            if let Some(img) = bg_img {
                spine_box = spine_box
                    .child(
                        el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                            .radius(4.0)
                            .pixels_fit(img.pixels(), SurfaceFit::Fill)
                            .inert(),
                    )
                    .child(
                        el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                            .radius(4.0)
                            .fill(Color::BLACK.alpha(if bs.hide_title_meta { 0.10 } else { 0.28 }))
                            .inert(),
                    );
            }
            // 上下两缘微光曲面高光（与竖立书脊实体感一致）
            spine_box = spine_box
                .child(
                    el().pin(Some(0.0), Some(2.0), Some(0.0), None)
                        .h(1.5)
                        .fill(Color::WHITE.alpha(0.22))
                        .inert(),
                )
                .child(
                    el().pin(Some(0.0), None, Some(0.0), Some(2.0))
                        .h(1.5)
                        .fill(Color::BLACK.alpha(0.26))
                        .inert(),
                )
                .child(
                    row()
                        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                        .px(8.0)
                        .gap(7.0)
                        .center_y()
                        .child(
                            row()
                                .grow(1.0)
                                .min_w(0.0)
                                .h_full()
                                .gap(7.0)
                                .center_y()
                                .cursor(Cursor::Grab)
                                .on_drag(move |s: &mut AppState, d: &mut Drag, tx: &mut Tx| {
                                    s.handle_bookshelf_drag(idx, &layout, row_stride_y, edit_mode, d, tx);
                                })
                                .child(if bg_img.is_some() {
                                    el()
                                } else {
                                    el().w(2.5)
                                        .h((flat_h - 12.0).max(10.0))
                                        .radius(1.5)
                                        .fill(foil.alpha(0.85))
                                })
                                .child(title_col),
                        )
                        .child(rot_btn),
                );
            spine_box
                .on_secondary_press(move |s: &mut AppState, p, _| {
                    s.open_bookshelf_context_menu(idx, p.x, p.y);
                })
        })
}

// ========================================================================= //
// 2. 网格封面模式（支持隐藏书名/作者与遮罩、封面平面/实体样式）
// ========================================================================= //
fn build_grid_bookshelf(
    s: &AppState,
    g: &GlassTheme,
    bs: &BookshelfSettings,
    items: &[(usize, &BookshelfItem)],
) -> El {
    let base_cover_w = bs.cover_width.clamp(84.0, 200.0);
    let base_h = bs.book_height.clamp(110.0, 260.0);
    let slot_w = (base_cover_w + 18.0).max(BOOK_SLOT_W);

    let mut layout_vec: Vec<(usize, usize, f32)> = Vec::with_capacity(items.len());
    for (row_idx, chunk) in items.chunks(GRID_COLS).enumerate() {
        let mut cx_cursor = 14.0f32;
        for (col_idx, &(idx, _)) in chunk.iter().enumerate() {
            if col_idx > 0 {
                cx_cursor += 20.0;
            }
            layout_vec.push((idx, row_idx, cx_cursor + slot_w * 0.5));
            cx_cursor += slot_w;
        }
    }
    let layout: Rc<[(usize, usize, f32)]> = Rc::from(layout_vec);
    let row_stride_y = (base_h + 64.0).max(190.0);

    let mut shelves = col().w_full().pt(8.0).px(8.0).gap(24.0);

    for (row_idx, chunk) in items.chunks(GRID_COLS).enumerate() {
        let row_max_h = chunk
            .iter()
            .map(|(_, item)| item.custom_height.unwrap_or(base_h).clamp(110.0, 260.0))
            .fold(base_h, f32::max);
        let mut cover_row = row().w_full().px(14.0).gap(20.0);
        for &(idx, item) in chunk {
            let cw = item.custom_cover_width.unwrap_or(base_cover_w).clamp(84.0, 200.0);
            let ch = item.custom_height.unwrap_or(base_h).clamp(110.0, 260.0);
            let drag_active = s.bookshelf_drag.as_ref().filter(|d| d.active);
            let dragging_self = drag_active.filter(|d| d.from_idx == idx);
            let drop_target = drag_active.filter(|d| d.to_idx == idx && d.from_idx != idx);

            let mut slot = col()
                .key(format!("shelf-3d-book-{idx}"))
                .w(slot_w)
                .h(row_max_h)
                .center_y()
                .paint_order(if dragging_self.is_some() { 60 } else { 0 });
            if let Some(drag) = dragging_self {
                slot = slot.offset(drag.dx, drag.dy).scale(1.04).opacity(0.92);
            }
            slot = slot
                .child(el().grow(1.0))
                .child(shelf_book_cover_inner(
                    s, g, bs, idx, item, false, false, false, cw, ch,
                    Rc::clone(&layout), row_stride_y,
                ));
            if let Some(drag) = drop_target {
                let on_left = drag.from_idx > idx;
                slot = slot.child(
                    el().pin(
                        if on_left { Some(-6.0) } else { None },
                        Some(8.0),
                        if on_left { None } else { Some(-6.0) },
                        Some(2.0),
                    )
                    .w(3.5)
                    .radius(2.0)
                    .fill(g.accent)
                    .shadow(0.0, 10.0, g.shadow_glow)
                    .inert(),
                );
            }
            cover_row = cover_row.child(slot);
        }

        let board = shelf_board(g, row_idx, bs.shelf_style != "flat");

        let mut shelf_unit = col()
            .key(format!("shelf-3d-row-{row_idx}"))
            .w_full()
            .gap(0.0)
            .child(cover_row)
            .child(el().h(4.0))
            .child(board);

        if !bs.hide_title_meta {
            let mut caption_row = row().w_full().px(14.0).gap(20.0);
            for &(idx, item) in chunk {
                caption_row = caption_row.child(shelf_caption(g, idx, item));
            }
            shelf_unit = shelf_unit.child(el().h(8.0)).child(caption_row);
        }

        shelves = shelves.child(shelf_unit);
    }

    shelves
}

/// 书架搁板：立体样式带顶面斜坡高光 + 前立面厚度感 + 深投影；平面样式为极简 4px 细搁板
fn shelf_board(g: &GlassTheme, row_idx: usize, is_3d: bool) -> El {
    if !is_3d {
        let flat_c = if g.dark {
            Color::WHITE.alpha(0.12)
        } else {
            rgb(196, 200, 212).alpha(0.85)
        };
        return el()
            .key(format!("shelf-board-{row_idx}"))
            .w_full()
            .h(4.0)
            .radius(2.0)
            .fill(flat_c);
    }

    // 立体搁板：顶面（深色磨砂斜坡面）+ 1px 棱边高光 + 前立面（厚实立面 + 底部深投影）
    let (ledge_top, ledge_bot, face_top, face_bot, edge_hi, shadow_c) = if g.dark {
        (
            rgb(44, 46, 54),
            rgb(30, 32, 38),
            rgb(26, 28, 34),
            rgb(14, 15, 20),
            Color::WHITE.alpha(0.18),
            Color { r: 0.0, g: 0.0, b: 0.0, a: 0.78 },
        )
    } else {
        (
            Color::WHITE.alpha(0.98),
            rgb(232, 235, 242).alpha(0.92),
            rgb(218, 222, 232).alpha(0.92),
            rgb(194, 199, 212).alpha(0.82),
            Color::WHITE,
            rgb(16, 20, 40).alpha(0.18),
        )
    };

    col()
        .key(format!("shelf-board-{row_idx}"))
        .w_full()
        .gap(0.0)
        .shadow(10.0, 24.0, shadow_c)
        // 顶面搁板面（更深沉的磨砂顶面，承托书脊底部接触影）
        .child(
            el().w_full()
                .h(7.0)
                .radius(2.0)
                .gradient(ledge_bot, ledge_top),
        )
        // 前立面厚度（顶部单一锐利 1px 棱边高光）
        .child(
            el().w_full()
                .h(8.0)
                .radius(2.0)
                .gradient(face_top, face_bot)
                .border_sides([1.0, 0.0, 0.0, 0.0], edge_hi),
        )
}

#[allow(clippy::too_many_arguments)]
fn shelf_book_cover_inner(
    s: &AppState,
    g: &GlassTheme,
    bs: &BookshelfSettings,
    idx: usize,
    item: &BookshelfItem,
    selected: bool,
    edit_mode: bool,
    show_pose_btn: bool,
    cover_w: f32,
    cover_h: f32,
    layout: Rc<[(usize, usize, f32)]>,
    row_stride_y: f32,
) -> El {
    let solid_cover = bs.cover_style != "flat";
    let cover_img = s.book_covers.get(&cover_cache_key(&item.platform, &item.album_id));
    let font_scale = (cover_h / 204.0).clamp(0.65, 1.3);
    let (plat_label, _) = platform_meta(g, &item.platform);
    let (jacket_top, jacket_bot, accent_line) = book_jacket_palette(&item.album_id, &item.title);
    let plat_key = item.platform.clone();
    let album_id = item.album_id.clone();

    let paper_bg = if g.dark { rgb(52, 56, 68) } else { rgb(232, 229, 220) };
    let paper_edge = if g.dark { Color::WHITE.alpha(0.14) } else { rgb(180, 174, 160) };

    let ep_badge_text = if item.subtitle.is_empty() {
        "有声书".to_string()
    } else {
        item.subtitle.clone()
    };

    let top_right_btn = if show_pose_btn {
        row()
            .key(format!("display-pose-trigger-{idx}"))
            .role("button")
            .label("调整此书摆放姿态")
            .size(20.0, 20.0)
            .center()
            .radius(10.0)
            .fill(if bs.hide_rotate_button {
                Color::TRANSPARENT
            } else {
                Color::BLACK.alpha(0.36)
            })
            .hover(if bs.hide_rotate_button {
                Color::TRANSPARENT
            } else {
                g.accent_solid
            })
            .cursor(Cursor::Pointer)
            .motion(motion::SNAPPY)
            .on_press_tx(move |s: &mut AppState, tx: &mut Tx| {
                let (x, y) = tx.press_point().map(|p| (p.window_x, p.window_y)).unwrap_or((360.0, 220.0));
                s.open_bookshelf_context_menu(idx, x, y);
            })
            .child(
                text("⟲")
                    .font(TextStyle::new(11.0, 700.0))
                    .color(if bs.hide_rotate_button {
                        Color::TRANSPARENT
                    } else {
                        Color::WHITE.alpha(0.92)
                    }),
            )
    } else {
        row()
            .center_y()
            .gap(4.0)
            .child(
                row()
                    .key(format!("shelf-3d-edit-{idx}"))
                    .role("button")
                    .label("编辑书籍信息")
                    .size(20.0, 20.0)
                    .center()
                    .radius(10.0)
                    .fill(Color::BLACK.alpha(0.36))
                    .hover(g.accent_solid)
                    .cursor(Cursor::Pointer)
                    .motion(motion::SNAPPY)
                    .on_press(move |s: &mut AppState| {
                        s.open_book_editor(idx);
                    })
                    .child(
                        text("✎")
                            .font(TextStyle::new(10.5, 600.0))
                            .color(Color::WHITE.alpha(0.92)),
                    ),
            )
            .child(
                row()
                    .key(format!("shelf-3d-remove-{idx}"))
                    .role("button")
                    .label("从书架移除")
                    .size(20.0, 20.0)
                    .center()
                    .radius(10.0)
                    .fill(Color::BLACK.alpha(0.34))
                    .hover(g.danger.alpha(0.88))
                    .cursor(Cursor::Pointer)
                    .motion(motion::SNAPPY)
                    .on_press(move |s: &mut AppState| {
                        s.request_remove_from_bookshelf(&plat_key, &album_id);
                    })
                    .child(
                        text("×")
                            .font(TextStyle::new(12.0, 600.0))
                            .color(Color::WHITE.alpha(0.90)),
                    ),
            )
    };

    let mut front_cover = el()
        .size(cover_w, cover_h)
        .radius(6.0)
        .gradient(jacket_top, jacket_bot)
        .border(
            if selected { 2.0 } else { 1.0 },
            if selected { g.accent } else { Color::WHITE.alpha(0.24) },
        )
        .shadow(
            6.0,
            16.0,
            if selected {
                g.shadow_glow
            } else {
                Color { r: 0.0, g: 0.0, b: 0.0, a: if g.dark { 0.56 } else { 0.24 } }
            },
        )
        .cursor(Cursor::Grab)
        .motion(motion::SNAPPY)
        .hover(jacket_top.alpha(0.92))
        .on_drag(move |s: &mut AppState, d: &mut Drag, tx: &mut Tx| {
            s.handle_bookshelf_drag(idx, &layout, row_stride_y, edit_mode, d, tx);
        })
        .on_secondary_press(move |s: &mut AppState, p, _| {
            s.open_bookshelf_context_menu(idx, p.x, p.y);
        });

    // 真实专辑封面底图（网格封面与展陈姿态均优先呈现真实封面）
    if let Some(img) = cover_img {
        front_cover = front_cover.child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .radius(6.0)
                .pixels_fit(img.pixels(), SurfaceFit::Fill),
        );
        if !bs.hide_title_meta {
            front_cover = front_cover.child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .radius(6.0)
                    .gradient(Color::BLACK.alpha(0.18), Color::BLACK.alpha(0.62)),
            );
        }
    }

    // 实体封面样式：左侧呈现立体书脊凹陷质感 + 折痕高光；平面样式则保持纯净平整
    if solid_cover {
        front_cover = front_cover.child(
            el().pin(Some(0.0), Some(0.0), None, Some(0.0))
                .w(11.0)
                .gradient(Color::WHITE.alpha(0.18), Color::BLACK.alpha(0.26))
                .border_sides([0.0, 1.5, 0.0, 0.0], Color::BLACK.alpha(0.34)),
        );
    }

    let left_pad = if solid_cover { 18.0 } else { 11.0 };

    let inner = if bs.hide_title_meta {
        col()
            .w_full()
            .h_full()
            .pl(left_pad)
            .pr(10.0)
            .py(10.0)
            .justify_between()
            .child(el().h(20.0))
            .child(el().w(28.0).h(2.5).radius(1.5).fill(accent_line.alpha(0.65)))
            .child(el())
    } else {
        col()
            .w_full()
            .h_full()
            .pl(left_pad)
            .pr(10.0)
            .py(10.0)
            .justify_between()
            .child(
                row()
                    .w_full()
                    .center_y()
                    .justify_between()
                    .child(
                        row()
                            .px(6.0)
                            .h(18.0)
                            .center()
                            .radius(4.0)
                            .fill(Color::BLACK.alpha(0.45))
                            .child(
                                text(plat_label)
                                    .font(TextStyle::new((9.5 * font_scale).clamp(8.0, 11.0), 600.0))
                                    .color(Color::WHITE.alpha(0.94)),
                            ),
                    )
                    .child(el().w(44.0).h(20.0)),
            )
            .child(
                col()
                    .w_full()
                    .gap(7.0)
                    .child(
                        text(&item.title)
                            .font(TextStyle::new((13.5 * font_scale).clamp(10.0, 16.0), 700.0))
                            .color(Color::WHITE)
                            .wrap()
                            .w_full(),
                    )
                    .child(el().w(28.0).h(2.5).radius(1.5).fill(accent_line)),
            )
            .child(
                row()
                    .w_full()
                    .justify_end()
                    .child(
                        row()
                            .px(6.0)
                            .h(18.0)
                            .center()
                            .radius(4.0)
                            .fill(Color::BLACK.alpha(0.52))
                            .child(
                                text(ep_badge_text)
                                    .font(TextStyle::new((9.5 * font_scale).clamp(8.0, 11.0), 600.0).features("'tnum' 1"))
                                    .color(Color::WHITE.alpha(0.92)),
                            ),
                    ),
            )
    };

    front_cover = front_cover.child(inner);

    // 右上角按钮置于封面同级浮层，避免点击编辑/删除/姿态按钮触发封面拖拽或打开
    let right_inset = if solid_cover { 16.0 } else { 10.0 };
    let btn_overlay = top_right_btn.pin(None, Some(10.0), Some(right_inset), None);

    if solid_cover {
        el().size(cover_w + 6.0, cover_h)
            .child(
                el().pin(None, Some(4.0), Some(0.0), Some(4.0))
                    .w(8.0)
                    .radius(3.0)
                    .fill(paper_bg)
                    .border(1.0, paper_edge),
            )
            .child(front_cover)
            .child(btn_overlay)
    } else {
        el().size(cover_w, cover_h)
            .child(front_cover)
            .child(btn_overlay)
    }
}

fn shelf_caption(g: &GlassTheme, idx: usize, item: &BookshelfItem) -> El {
    let sub = if item.added_at.is_empty() {
        item.subtitle.clone()
    } else {
        format!("收藏于 {}", item.added_at)
    };
    col()
        .key(format!("shelf-3d-cap-{idx}"))
        .w(BOOK_SLOT_W)
        .px(5.0)
        .gap(2.0)
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut AppState| s.open_bookshelf_item(idx))
        .child(
            text(&item.title)
                .font(TextStyle::new(12.5, 600.0))
                .color(g.text_primary)
                .w_full()
                .truncate(),
        )
        .child(
            text(sub)
                .font(TextStyle::new(10.5, 400.0))
                .color(g.text_muted)
                .w_full()
                .truncate(),
        )
}

// ========================================================================= //
// 3. 行卡列表视图
// ========================================================================= //
fn build_list_bookshelf(g: &GlassTheme, items: &[(usize, &BookshelfItem)]) -> El {
    let mut list_col = col().w_full().gap(8.0);
    for &(idx, item) in items {
        let (plat_label, plat_color) = platform_meta(g, &item.platform);
        let plat_key = item.platform.clone();
        let album_id = item.album_id.clone();

        let sub = if item.subtitle.is_empty() {
            format!("ID: {} · 收藏于 {}", item.album_id, item.added_at)
        } else {
            format!("{} · 收藏于 {}", item.subtitle, item.added_at)
        };

        let row_el = glass_row(g, false)
            .key(format!("shelf-item-{idx}"))
            .w_full()
            .px(14.0)
            .py(12.0)
            .center_y()
            .gap(12.0)
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| s.open_bookshelf_item(idx))
            .on_secondary_press(move |s: &mut AppState, p, _| {
                s.open_bookshelf_context_menu(idx, p.x, p.y);
            })
            .child(glass_badge(g, plat_label, Some(plat_color)))
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(3.0)
                    .child(
                        text(&item.title)
                            .font(TextStyle::new(14.0, 600.0))
                            .color(g.text_primary)
                            .truncate(),
                    )
                    .child(
                        text(sub)
                            .font(TextStyle::new(11.5, 400.0))
                            .color(g.text_muted)
                            .truncate(),
                    ),
            )
            .child(
                glass_pill(g, false)
                    .key(format!("shelf-edit-{idx}"))
                    .h(30.0)
                    .px(12.0)
                    .on_press(move |s: &mut AppState| s.open_book_editor(idx))
                    .child(
                        text("编辑信息")
                            .font(TextStyle::new(12.0, 500.0))
                            .color(g.text_primary),
                    ),
            )
            .child(
                glass_pill(g, true)
                    .key(format!("shelf-open-{idx}"))
                    .h(30.0)
                    .px(14.0)
                    .on_press(move |s: &mut AppState| s.open_bookshelf_item(idx))
                    .child(
                        text("打开专辑")
                            .font(TextStyle::new(12.0, 600.0))
                            .color(g.accent_contrast),
                    ),
            )
            .child(
                glass_pill(g, false)
                    .key(format!("shelf-remove-{idx}"))
                    .h(30.0)
                    .px(12.0)
                    .on_press(move |s: &mut AppState| {
                        s.request_remove_from_bookshelf(&plat_key, &album_id);
                    })
                    .child(
                        text("移除")
                            .font(TextStyle::new(12.0, 500.0))
                            .color(g.danger),
                    ),
            );

        list_col = list_col.child(row_el);
    }
    list_col
}

// ========================================================================= //
// 管理书架 -> 书架设置 模态弹窗（完整复刻 9 项配置）
// ========================================================================= //
fn build_bookshelf_settings_dialog(s: &AppState, k: &Kit, g: &GlassTheme, layer: &mut Vec<El>) {
    if !s.bookshelf_settings_open {
        return;
    }
    let bs = &s.config.bookshelf_settings;
    let mode = normalize_view_mode(&bs.view_mode);

    let list = col()
        .w_full()
        .gap(12.0)
        .pb(8.0)
        // 1. 移除同时删除本地文件
        .child(setting_toggle_row(
            g,
            "bs-delete-local",
            "移除同时删除本地文件",
            "从书架移除后，删除该专辑对应的本地已下载目录与音频文件，不可恢复",
            bs.delete_local_on_remove,
            |s| {
                s.config.bookshelf_settings.delete_local_on_remove =
                    !s.config.bookshelf_settings.delete_local_on_remove;
                s.worker.save_config_async(s.config.clone());
            },
        ))
        // 2. 书架右侧切换条
        .child(setting_toggle_row(
            g,
            "bs-side-switcher",
            "书架右侧切换条",
            "书架右边竖型控制条：快速切换平台源；拟真书架下自动禁用",
            bs.show_side_switcher,
            |s| {
                s.config.bookshelf_settings.show_side_switcher =
                    !s.config.bookshelf_settings.show_side_switcher;
                s.worker.save_config_async(s.config.clone());
            },
        ))
        // 3. 书架页视图
        .child(setting_choice_row(
            g,
            "书架页视图",
            "书架布局：网格封面、行卡列表或实体仿真书架",
            &[
                ("grid", "网格封面", mode == "grid"),
                ("list", "行卡列表", mode == "list"),
                ("realistic", "实体仿真书架", mode == "realistic"),
            ],
            "bs-view",
            |s, val| {
                s.config.bookshelf_settings.view_mode = val.to_string();
                if val != "realistic" {
                    s.bookshelf_edit_pose = false;
                    s.close_bookshelf_context_menu();
                }
                s.worker.save_config_async(s.config.clone());
            },
        ))
        // 4. 隐藏书名/作者
        .child(setting_toggle_row(
            g,
            "bs-hide-meta",
            "隐藏书名/作者",
            "网格与拟真视图隐藏书名作者与遮罩蒙版（纯净书脊）",
            bs.hide_title_meta,
            |s| {
                s.config.bookshelf_settings.hide_title_meta =
                    !s.config.bookshelf_settings.hide_title_meta;
                s.worker.save_config_async(s.config.clone());
            },
        ))
        // 5. 拟真书大小（书宽 / 书高）
        .child(
            col()
                .w_full()
                .padding(12.0)
                .gap(10.0)
                .radius(10.0)
                .fill(g.surface_sunken)
                .border(1.0, g.rim_subtle)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .justify_between()
                        .child(
                            col()
                                .gap(2.0)
                                .child(
                                    text("拟真书大小")
                                        .font(TextStyle::new(13.0, 600.0))
                                        .color(g.text_primary),
                                )
                                .child(
                                    text("全局调整书高与书宽，书脊及书盒文字一并等比缩放")
                                        .font(TextStyle::new(11.0, 400.0))
                                        .color(g.text_muted),
                                ),
                        )
                        .child(
                            glass_pill(g, false)
                                .key("bs-size-reset")
                                .h(26.0)
                                .px(10.0)
                                .on_press(|s: &mut AppState| {
                                    s.config.bookshelf_settings.spine_width = 36.0;
                                    s.config.bookshelf_settings.cover_width = 124.0;
                                    s.config.bookshelf_settings.book_width = 36.0;
                                    s.config.bookshelf_settings.book_height = 172.0;
                                    s.worker.save_config_async(s.config.clone());
                                })
                                .child(text("默认").font(TextStyle::new(11.0, 500.0)).color(g.text_secondary)),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(12.0)
                        .child(
                            text(format!("书脊宽度 {:.0} px", bs.spine_width))
                                .font(TextStyle::new(12.0, 500.0).features("'tnum' 1"))
                                .color(g.text_secondary)
                                .w(104.0),
                        )
                        .child(
                            Slider::new("bs-spine-width", bs.spine_width)
                                .range(20.0..=76.0)
                                .width(328.0)
                                .label("书脊宽度")
                                .hide_label()
                                .on_change(|s: &mut AppState, v, done| {
                                    let val = v.round().clamp(20.0, 76.0);
                                    s.config.bookshelf_settings.spine_width = val;
                                    s.config.bookshelf_settings.book_width = val;
                                    if done {
                                        s.worker.save_config_async(s.config.clone());
                                    }
                                })
                                .build(k),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(12.0)
                        .child(
                            text(format!("封面书宽 {:.0} px", bs.cover_width))
                                .font(TextStyle::new(12.0, 500.0).features("'tnum' 1"))
                                .color(g.text_secondary)
                                .w(104.0),
                        )
                        .child(
                            Slider::new("bs-cover-width", bs.cover_width)
                                .range(84.0..=200.0)
                                .width(328.0)
                                .label("封面书宽")
                                .hide_label()
                                .on_change(|s: &mut AppState, v, done| {
                                    s.config.bookshelf_settings.cover_width = v.round().clamp(84.0, 200.0);
                                    if done {
                                        s.worker.save_config_async(s.config.clone());
                                    }
                                })
                                .build(k),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(12.0)
                        .child(
                            text(format!("书高 {:.0} px", bs.book_height))
                                .font(TextStyle::new(12.0, 500.0).features("'tnum' 1"))
                                .color(g.text_secondary)
                                .w(104.0),
                        )
                        .child(
                            Slider::new("bs-book-height", bs.book_height)
                                .range(110.0..=260.0)
                                .width(328.0)
                                .label("书高")
                                .hide_label()
                                .on_change(|s: &mut AppState, v, done| {
                                    s.config.bookshelf_settings.book_height = v.round().clamp(110.0, 260.0);
                                    if done {
                                        s.worker.save_config_async(s.config.clone());
                                    }
                                })
                                .build(k),
                        ),
                ),
        )
        // 6. 封面书脊
        .child(setting_toggle_row(
            g,
            "bs-cover-spine",
            "封面书脊",
            "书脊直接显示封面截取图案（关闭后使用精选装帧样式自然混搭）",
            bs.cover_spine_pattern,
            |s| {
                s.config.bookshelf_settings.cover_spine_pattern =
                    !s.config.bookshelf_settings.cover_spine_pattern;
                s.worker.save_config_async(s.config.clone());
            },
        ))
        // 7. 隐藏旋转按钮
        .child(setting_toggle_row(
            g,
            "bs-hide-rotate",
            "隐藏旋转按钮",
            "拟真视图隐藏书脊旋转按钮（右键任意书本仍可随时打开摆放姿态菜单）",
            bs.hide_rotate_button,
            |s| {
                s.config.bookshelf_settings.hide_rotate_button =
                    !s.config.bookshelf_settings.hide_rotate_button;
                s.worker.save_config_async(s.config.clone());
            },
        ))
        // 8. 封面样式
        .child(setting_choice_row(
            g,
            "封面样式",
            "仅书脊页封面；实体在封面左侧呈现书脊凹陷质感",
            &[
                ("flat", "平面", bs.cover_style == "flat"),
                ("solid", "实体", bs.cover_style != "flat"),
            ],
            "bs-cover-style",
            |s, val| {
                s.config.bookshelf_settings.cover_style = val.to_string();
                s.worker.save_config_async(s.config.clone());
            },
        ))
        // 9. 书架样式
        .child(setting_choice_row(
            g,
            "书架样式",
            "仅书脊页搁板；立体架板带顶面与前立面的厚度感",
            &[
                ("flat", "平面", bs.shelf_style == "flat"),
                ("3d", "立体", bs.shelf_style != "flat"),
            ],
            "bs-shelf-style",
            |s, val| {
                s.config.bookshelf_settings.shelf_style = val.to_string();
                s.worker.save_config_async(s.config.clone());
            },
        ));

    let body = col()
        .w_full()
        .h(540.0)
        .px(20.0)
        .pb(16.0)
        .gap(12.0)
        .child(scrollable_box("bs-settings-scroll", k, list))
        .child(
            row()
                .w_full()
                .justify_end()
                .child(
                    Button::new("完成")
                        .variant(ButtonVariant::Contrast)
                        .on_press(|s: &mut AppState| s.bookshelf_settings_open = false)
                        .build(k),
                ),
        );

    Dialog::new("bookshelf-settings-dialog", "管理书架 · 书架设置")
        .open(true)
        .width(560.0)
        .fit()
        .on_close(|s: &mut AppState| s.bookshelf_settings_open = false)
        .child(body)
        .build(k, layer);
}

// ========================================================================= //
// 编辑书籍信息 模态弹窗（基础信息 + 封面/书脊链接与本地相册 + 拟真设置 + 8 款书脊样式）
// ========================================================================= //
fn build_book_editor_dialog(s: &AppState, k: &Kit, g: &GlassTheme, layer: &mut Vec<El>) {
    let Some(idx) = s.book_edit_index else {
        return;
    };
    let Some(item) = s.config.bookshelf.get(idx) else {
        return;
    };
    let bs = &s.config.bookshelf_settings;
    let cur_style = normalize_spine_style(&item.spine_style);
    let cur_spine_w = item.custom_width.unwrap_or(bs.spine_width);
    let cur_cover_w = item.custom_cover_width.unwrap_or(bs.cover_width);
    let cur_h = item.custom_height.unwrap_or(bs.book_height);
    let has_custom_size =
        item.custom_width.is_some() || item.custom_cover_width.is_some() || item.custom_height.is_some();
    let cover_local = item.cover_local_path.clone();
    let spine_local = item.spine_local_path.clone();
    let (plat_label, plat_color) = platform_meta(g, &item.platform);

    // 8 款拟真书脊款式（两行 4 列胶囊网格）
    let mut style_grid = col().w_full().gap(6.0);
    for chunk in SPINE_STYLE_OPTIONS.chunks(4) {
        let mut r = row().w_full().gap(6.0);
        for &(style_key, style_label) in chunk {
            let active = cur_style == style_key;
            r = r.child(
                glass_pill(g, active)
                    .key(format!("book-edit-style-{style_key}"))
                    .grow(1.0)
                    .h(30.0)
                    .px(8.0)
                    .on_press(move |s: &mut AppState| s.set_book_spine_style(idx, style_key))
                    .child(
                        text(style_label)
                            .font(TextStyle::new(11.5, if active { 600.0 } else { 500.0 }))
                            .color(if active { g.accent_contrast } else { g.text_primary }),
                    ),
            );
        }
        style_grid = style_grid.child(r);
    }

    let content = col()
        .w_full()
        .gap(10.0)
        .pb(4.0)
        // 区块一：基础信息 + 封面来源
        .child(
            col()
                .w_full()
                .padding(10.0)
                .gap(8.0)
                .radius(10.0)
                .fill(g.surface_sunken)
                .border(1.0, g.rim_subtle)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .justify_between()
                        .child(
                            text("基础信息")
                                .font(TextStyle::new(13.0, 650.0))
                                .color(g.text_primary),
                        )
                        .child(glass_badge(
                            g,
                            &format!("{plat_label} · {}", item.album_id),
                            Some(plat_color),
                        )),
                )
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(10.0)
                        .child(
                            text("书名")
                                .font(TextStyle::new(12.0, 500.0))
                                .color(g.text_secondary)
                                .w(84.0),
                        )
                        .child(
                            TextInput::new(&s.book_edit_title)
                                .label("书名")
                                .placeholder("输入书名")
                                .width(None)
                                .on_edit(|s: &mut AppState| &mut s.book_edit_title)
                                .build(k)
                                .grow(1.0),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(10.0)
                        .child(
                            text("作者 / 备注")
                                .font(TextStyle::new(12.0, 500.0))
                                .color(g.text_secondary)
                                .w(84.0),
                        )
                        .child(
                            TextInput::new(&s.book_edit_subtitle)
                                .label("作者 / 备注")
                                .placeholder("输入作者、演播或集数备注")
                                .width(None)
                                .on_edit(|s: &mut AppState| &mut s.book_edit_subtitle)
                                .build(k)
                                .grow(1.0),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(10.0)
                        .child(
                            text("封面网络链接")
                                .font(TextStyle::new(12.0, 500.0))
                                .color(g.text_secondary)
                                .w(84.0),
                        )
                        .child(
                            TextInput::new(&s.book_edit_cover_url)
                                .label("封面网络链接")
                                .placeholder("https://... 留空则自动拉取专辑封面")
                                .width(None)
                                .on_edit(|s: &mut AppState| &mut s.book_edit_cover_url)
                                .build(k)
                                .grow(1.0),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(8.0)
                        .child(
                            text("封面本地相册")
                                .font(TextStyle::new(12.0, 500.0))
                                .color(g.text_secondary)
                                .w(84.0),
                        )
                        .child(
                            text(if cover_local.is_empty() {
                                "未选择本地封面图片".to_string()
                            } else {
                                cover_local.clone()
                            })
                            .font(TextStyle::new(11.5, 400.0))
                            .color(if cover_local.is_empty() {
                                g.text_muted
                            } else {
                                g.text_primary
                            })
                            .grow(1.0)
                            .min_w(0.0)
                            .truncate(),
                        )
                        .child(
                            glass_pill(g, false)
                                .key("book-edit-cover-pick")
                                .h(28.0)
                                .px(10.0)
                                .on_press_tx(move |_: &mut AppState, tx: &mut Tx| {
                                    let opts = FileDialogOptions {
                                        title: "选择封面本地图片".into(),
                                        ..Default::default()
                                    }
                                    .filter("图片文件", &["png", "jpg", "jpeg", "webp", "bmp"]);
                                    tx.open_file(opts, move |s: &mut AppState, res, _| {
                                        if let Ok(Some(path)) = res {
                                            s.set_book_cover_local(
                                                idx,
                                                path.to_string_lossy().to_string(),
                                            );
                                        }
                                    });
                                })
                                .child(
                                    text("选择图片")
                                        .font(TextStyle::new(11.5, 500.0))
                                        .color(g.text_primary),
                                ),
                        )
                        .child(if cover_local.is_empty() {
                            el()
                        } else {
                            glass_pill(g, false)
                                .key("book-edit-cover-clear")
                                .h(28.0)
                                .px(8.0)
                                .on_press(move |s: &mut AppState| {
                                    s.set_book_cover_local(idx, String::new());
                                })
                                .child(
                                    text("清除")
                                        .font(TextStyle::new(11.0, 500.0))
                                        .color(g.danger),
                                )
                        }),
                ),
        )
        // 区块二：拟真设置（拟真书脊款式 + 书脊尺寸调节 + 书脊网络链接 + 书脊本地相册）
        .child(
            col()
                .w_full()
                .padding(10.0)
                .gap(9.0)
                .radius(10.0)
                .fill(g.surface_sunken)
                .border(1.0, g.rim_subtle)
                .child(
                    text("拟真设置")
                        .font(TextStyle::new(13.0, 650.0))
                        .color(g.text_primary),
                )
                // 拟真书脊款式
                .child(
                    col()
                        .w_full()
                        .gap(6.0)
                        .child(
                            text("拟真书脊款式")
                                .font(TextStyle::new(12.0, 600.0))
                                .color(g.text_secondary),
                        )
                        .child(style_grid),
                )
                // 书脊尺寸调节
                .child(
                    col()
                        .w_full()
                        .gap(8.0)
                        .child(
                            row()
                                .w_full()
                                .center_y()
                                .justify_between()
                                .child(
                                    text(if has_custom_size {
                                        "书脊尺寸调节（已单独覆盖）"
                                    } else {
                                        "书脊尺寸调节（当前跟随全局）"
                                    })
                                    .font(TextStyle::new(12.0, 600.0))
                                    .color(g.text_secondary),
                                )
                                .child(
                                    glass_pill(g, false)
                                        .key("book-edit-size-reset")
                                        .h(24.0)
                                        .px(9.0)
                                        .on_press(move |s: &mut AppState| {
                                            s.set_book_custom_size(idx, None, None, None, true);
                                        })
                                        .child(
                                            text("跟随全局")
                                                .font(TextStyle::new(11.0, 500.0))
                                                .color(g.text_secondary),
                                        ),
                                ),
                        )
                        .child(
                            row()
                                .w_full()
                                .center_y()
                                .gap(10.0)
                                .child(
                                    text(format!("书脊宽 {:.0} px", cur_spine_w))
                                        .font(TextStyle::new(11.5, 500.0).features("'tnum' 1"))
                                        .color(g.text_secondary)
                                        .w(92.0),
                                )
                                .child(
                                    Slider::new("book-edit-spine-width", cur_spine_w)
                                        .range(20.0..=76.0)
                                        .width(350.0)
                                        .label("单本书脊宽度")
                                        .hide_label()
                                        .on_change(move |s: &mut AppState, v, done| {
                                            let cw_now = s
                                                .config
                                                .bookshelf
                                                .get(idx)
                                                .and_then(|b| b.custom_cover_width);
                                            let h_now = s
                                                .config
                                                .bookshelf
                                                .get(idx)
                                                .and_then(|b| b.custom_height);
                                            s.set_book_custom_size(idx, Some(v), cw_now, h_now, done);
                                        })
                                        .build(k),
                                ),
                        )
                        .child(
                            row()
                                .w_full()
                                .center_y()
                                .gap(10.0)
                                .child(
                                    text(format!("封面宽 {:.0} px", cur_cover_w))
                                        .font(TextStyle::new(11.5, 500.0).features("'tnum' 1"))
                                        .color(g.text_secondary)
                                        .w(92.0),
                                )
                                .child(
                                    Slider::new("book-edit-cover-width", cur_cover_w)
                                        .range(84.0..=200.0)
                                        .width(350.0)
                                        .label("单本封面书宽")
                                        .hide_label()
                                        .on_change(move |s: &mut AppState, v, done| {
                                            let sw_now = s
                                                .config
                                                .bookshelf
                                                .get(idx)
                                                .and_then(|b| b.custom_width);
                                            let h_now = s
                                                .config
                                                .bookshelf
                                                .get(idx)
                                                .and_then(|b| b.custom_height);
                                            s.set_book_custom_size(idx, sw_now, Some(v), h_now, done);
                                        })
                                        .build(k),
                                ),
                        )
                        .child(
                            row()
                                .w_full()
                                .center_y()
                                .gap(10.0)
                                .child(
                                    text(format!("书高 {:.0} px", cur_h))
                                        .font(TextStyle::new(11.5, 500.0).features("'tnum' 1"))
                                        .color(g.text_secondary)
                                        .w(92.0),
                                )
                                .child(
                                    Slider::new("book-edit-height", cur_h)
                                        .range(110.0..=260.0)
                                        .width(350.0)
                                        .label("单本书高")
                                        .hide_label()
                                        .on_change(move |s: &mut AppState, v, done| {
                                            let sw_now = s
                                                .config
                                                .bookshelf
                                                .get(idx)
                                                .and_then(|b| b.custom_width);
                                            let cw_now = s
                                                .config
                                                .bookshelf
                                                .get(idx)
                                                .and_then(|b| b.custom_cover_width);
                                            s.set_book_custom_size(idx, sw_now, cw_now, Some(v), done);
                                        })
                                        .build(k),
                                ),
                        ),
                )
                // 书脊网络链接
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(10.0)
                        .child(
                            text("书脊网络链接")
                                .font(TextStyle::new(12.0, 500.0))
                                .color(g.text_secondary)
                                .w(84.0),
                        )
                        .child(
                            TextInput::new(&s.book_edit_spine_url)
                                .label("书脊网络链接")
                                .placeholder("https://... 用于「自定义图片」书脊款式")
                                .width(None)
                                .on_edit(|s: &mut AppState| &mut s.book_edit_spine_url)
                                .build(k)
                                .grow(1.0),
                        ),
                )
                // 书脊本地相册
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(8.0)
                        .child(
                            text("书脊本地相册")
                                .font(TextStyle::new(12.0, 500.0))
                                .color(g.text_secondary)
                                .w(84.0),
                        )
                        .child(
                            text(if spine_local.is_empty() {
                                "未选择本地书脊图片".to_string()
                            } else {
                                spine_local.clone()
                            })
                            .font(TextStyle::new(11.5, 400.0))
                            .color(if spine_local.is_empty() {
                                g.text_muted
                            } else {
                                g.text_primary
                            })
                            .grow(1.0)
                            .min_w(0.0)
                            .truncate(),
                        )
                        .child(
                            glass_pill(g, false)
                                .key("book-edit-spine-pick")
                                .h(28.0)
                                .px(10.0)
                                .on_press_tx(move |_: &mut AppState, tx: &mut Tx| {
                                    let opts = FileDialogOptions {
                                        title: "选择书脊本地图片".into(),
                                        ..Default::default()
                                    }
                                    .filter("图片文件", &["png", "jpg", "jpeg", "webp", "bmp"]);
                                    tx.open_file(opts, move |s: &mut AppState, res, _| {
                                        if let Ok(Some(path)) = res {
                                            s.set_book_spine_local(
                                                idx,
                                                path.to_string_lossy().to_string(),
                                            );
                                        }
                                    });
                                })
                                .child(
                                    text("选择图片")
                                        .font(TextStyle::new(11.5, 500.0))
                                        .color(g.text_primary),
                                ),
                        )
                        .child(if spine_local.is_empty() {
                            el()
                        } else {
                            glass_pill(g, false)
                                .key("book-edit-spine-clear")
                                .h(28.0)
                                .px(8.0)
                                .on_press(move |s: &mut AppState| {
                                    s.set_book_spine_local(idx, String::new());
                                })
                                .child(
                                    text("清除")
                                        .font(TextStyle::new(11.0, 500.0))
                                        .color(g.danger),
                                )
                        }),
                ),
        );

    // 可自由拖动的半透明悬浮「编辑书籍信息」窗口：按住标题栏任意挪动，调节尺寸/款式时实时直观预览书架效果！
    let drag_handle = row()
        .key("book-editor-drag-handle")
        .grow(1.0)
        .h_full()
        .center_y()
        .gap(8.0)
        .cursor(Cursor::Grab)
        .on_drag(|s: &mut AppState, d: &mut Drag, tx: &mut Tx| s.handle_book_editor_drag(d, tx))
        .child(
            text("⋮⋮")
                .font(TextStyle::new(13.0, 700.0))
                .color(g.text_muted),
        )
        .child(
            text("编辑书籍信息")
                .font(TextStyle::new(15.0, 650.0))
                .color(g.text_primary),
        )
        .child(
            text("· 按住标题栏拖动 · 实时预览书架")
                .font(TextStyle::new(11.5, 400.0))
                .color(g.text_muted),
        );

    let header = row()
        .w_full()
        .h(46.0)
        .pl(14.0)
        .pr(14.0)
        .center_y()
        .justify_between()
        .gap(8.0)
        .child(drag_handle)
        .child(
            row()
                .key("book-editor-close")
                .role("button")
                .label("关闭")
                .size(26.0, 26.0)
                .center()
                .radius(7.0)
                .fill(g.surface_pill)
                .hover(g.surface_row_hover)
                .cursor(Cursor::Pointer)
                .on_press(|s: &mut AppState| s.book_edit_index = None)
                .child(text("✕").font(TextStyle::new(11.5, 600.0)).color(g.text_secondary)),
        );

    let panel_alpha_top = if g.dark {
        Color {
            r: g.modal_top.r,
            g: g.modal_top.g,
            b: g.modal_top.b,
            a: (0.24 + g.page_opacity * 0.48).clamp(0.26, 0.72),
        }
    } else {
        Color {
            r: g.modal_top.r,
            g: g.modal_top.g,
            b: g.modal_top.b,
            a: (0.32 + g.page_opacity * 0.48).clamp(0.34, 0.80),
        }
    };
    let panel_alpha_bot = if g.dark {
        Color {
            r: g.modal_bot.r,
            g: g.modal_bot.g,
            b: g.modal_bot.b,
            a: (0.28 + g.page_opacity * 0.50).clamp(0.30, 0.78),
        }
    } else {
        Color {
            r: g.modal_bot.r,
            g: g.modal_bot.g,
            b: g.modal_bot.b,
            a: (0.26 + g.page_opacity * 0.48).clamp(0.28, 0.76),
        }
    };

    let editor_panel = glass_modal_panel(g)
        .key("book-editor-dialog")
        .pin(
            Some(s.book_editor_pos[0]),
            Some(s.book_editor_pos[1]),
            None,
            None,
        )
        .size(540.0, 660.0)
        .gradient(panel_alpha_top, panel_alpha_bot)
        .child(header)
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .px(16.0)
                .pt(12.0)
                .pb(14.0)
                .gap(10.0)
                .child(scrollable_box("book-editor-scroll", k, content))
                .child(
                    row()
                        .w_full()
                        .justify_end()
                        .gap(8.0)
                        .child(
                            Button::new("取消")
                                .variant(ButtonVariant::Ghost)
                                .on_press(|s: &mut AppState| s.book_edit_index = None)
                                .build(k),
                        )
                        .child(
                            Button::new("保存修改")
                                .variant(ButtonVariant::Contrast)
                                .on_press(|s: &mut AppState| s.save_book_editor())
                                .build(k),
                        ),
                ),
        );

    layer.push(editor_panel);
}

fn setting_toggle_row(
    g: &GlassTheme,
    key: &'static str,
    title: &'static str,
    desc: &'static str,
    on: bool,
    on_toggle: fn(&mut AppState),
) -> El {
    row()
        .w_full()
        .padding(12.0)
        .gap(12.0)
        .center_y()
        .radius(10.0)
        .fill(g.surface_sunken)
        .border(1.0, g.rim_subtle)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(3.0)
                .child(text(title).font(TextStyle::new(13.0, 600.0)).color(g.text_primary))
                .child(
                    text(desc)
                        .font(TextStyle::new(11.0, 400.0))
                        .color(g.text_muted)
                        .wrap()
                        .w_full(),
                ),
        )
        .child(
            glass_pill(g, on)
                .key(key)
                .h(28.0)
                .px(12.0)
                .on_press(on_toggle)
                .child(
                    text(if on { "已开启" } else { "已关闭" })
                        .font(TextStyle::new(11.5, 600.0))
                        .color(if on { g.accent_contrast } else { g.text_secondary }),
                ),
        )
}

fn setting_choice_row(
    g: &GlassTheme,
    title: &'static str,
    desc: &'static str,
    options: &[(&'static str, &'static str, bool)],
    key_prefix: &'static str,
    on_choose: fn(&mut AppState, &'static str),
) -> El {
    let mut btns = row().center_y().gap(6.0);
    for &(val, label, active) in options {
        btns = btns.child(
            glass_pill(g, active)
                .key(format!("{key_prefix}-{val}"))
                .h(28.0)
                .px(11.0)
                .on_press(move |s: &mut AppState| on_choose(s, val))
                .child(
                    text(label)
                        .font(TextStyle::new(11.5, if active { 600.0 } else { 500.0 }))
                        .color(if active { g.accent_contrast } else { g.text_primary }),
                ),
        );
    }

    col()
        .w_full()
        .padding(12.0)
        .gap(8.0)
        .radius(10.0)
        .fill(g.surface_sunken)
        .border(1.0, g.rim_subtle)
        .child(
            col()
                .gap(2.0)
                .child(text(title).font(TextStyle::new(13.0, 600.0)).color(g.text_primary))
                .child(
                    text(desc)
                        .font(TextStyle::new(11.0, 400.0))
                        .color(g.text_muted)
                        .wrap()
                        .w_full(),
                ),
        )
        .child(btns)
}

fn platform_meta(g: &GlassTheme, platform: &str) -> (&'static str, Color) {
    match platform {
        "local" => ("本地导入", rgb(235, 168, 72)),
        "lrts" => ("懒人听书", g.accent),
        "ximalaya" => ("喜马拉雅", rgb(70, 148, 255)),
        "qidian" => ("起点听书", rgb(47, 196, 137)),
        _ => ("其他", g.text_muted),
    }
}

fn book_jacket_palette(album_id: &str, title: &str) -> (Color, Color, Color) {
    let mut hash: usize = 5381;
    for b in album_id.bytes().chain(title.bytes()) {
        hash = hash.wrapping_mul(33).wrapping_add(b as usize);
    }
    const PALETTES: [(Color, Color, Color); 8] = [
        (rgb(46, 54, 88), rgb(22, 26, 46), rgb(139, 146, 255)),   // 深靛精装
        (rgb(30, 74, 78), rgb(16, 40, 44), rgb(79, 211, 238)),    // 墨青典藏
        (rgb(88, 36, 52), rgb(44, 18, 28), rgb(255, 138, 165)),   // 酒红丝绒
        (rgb(86, 62, 32), rgb(42, 30, 16), rgb(245, 189, 85)),    // 琥珀羊皮
        (rgb(54, 58, 70), rgb(28, 30, 38), rgb(190, 196, 212)),   // 石墨典雅
        (rgb(64, 42, 92), rgb(32, 20, 48), rgb(184, 146, 255)),   // 紫晶精装
        (rgb(32, 64, 96), rgb(16, 32, 52), rgb(96, 178, 255)),    // 深海绀蓝
        (rgb(38, 76, 58), rgb(18, 40, 30), rgb(70, 217, 156)),    // 翡翠书函
    ];
    PALETTES[hash % PALETTES.len()]
}

fn mode_pill(g: &GlassTheme, label: &'static str, mode: &'static str, active: bool, key: &'static str) -> El {
    row()
        .key(key)
        .role("button")
        .label(label)
        .h(24.0)
        .px(10.0)
        .center()
        .radius(6.0)
        .fill(if active { g.accent_solid } else { Color::TRANSPARENT })
        .hover(if active { g.accent_solid.alpha(0.9) } else { g.surface_row_hover })
        .cursor(Cursor::Pointer)
        .motion(motion::SNAPPY)
        .on_press(move |s: &mut AppState| {
            s.config.bookshelf_settings.view_mode = mode.to_string();
            if mode != "realistic" {
                s.bookshelf_edit_pose = false;
                s.close_bookshelf_context_menu();
            }
            s.worker.save_config_async(s.config.clone());
        })
        .child(
            text(label)
                .font(TextStyle::new(11.5, if active { 600.0 } else { 500.0 }))
                .color(if active { g.accent_contrast } else { g.text_secondary }),
        )
}

fn filter_pill(g: &GlassTheme, label: &'static str, value: &'static str, active: bool, key: &'static str) -> El {
    glass_pill(g, active)
        .key(key)
        .h(30.0)
        .px(11.0)
        .on_press(move |s: &mut AppState| s.bookshelf_filter = value.to_string())
        .child(
            text(label)
                .font(TextStyle::new(12.0, if active { 600.0 } else { 500.0 }))
                .color(if active { g.accent_contrast } else { g.text_primary }),
        )
}
