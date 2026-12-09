//! 「书架」页面：支持三种展示方式：
//! - 「3D 书脊」（默认）：书本插入架板，只露出立体书脊一侧，且每本书可单独切换 5 种摆放姿态（竖立 / 平躺 / 左倾 / 右倾 / 展陈）；
//! - 「3D 平铺」：全部以立体精装封面平铺展陈在磨砂架板上；
//! - 「列表」：经典紧凑列表视图。

use crate::core::settings::BookshelfItem;
use crate::ui::glass::{GlassTheme, glass_badge, glass_card, glass_pill, glass_row, rgb};
use crate::ui::scrollable_box;
use crate::ui::state::AppState;
use rune::tok::motion;
use rune::{Color, Cursor, El, TextStyle, col, el, row, text};
use rune_kit::Kit;

const GRID_COLS: usize = 5;
const BOOK_SLOT_W: f32 = 160.0;
const BOOK_COVER_W: f32 = 144.0;
const BOOK_COVER_H: f32 = 204.0;
const SPINE_ROW_MAX_W: f32 = 980.0;
const SPINE_SHELF_H: f32 = 216.0;

const POSE_OPTIONS: [(&str, &str); 5] = [
    ("upright", "竖立"),
    ("flat", "平躺"),
    ("lean_left", "左倾"),
    ("lean_right", "右倾"),
    ("display", "展陈"),
];

fn normalize_pose(pose: &str) -> &str {
    match pose {
        "flat" | "lean_left" | "lean_right" | "display" | "upright" => pose,
        _ => "upright",
    }
}

pub fn view(s: &AppState, k: &Kit, g: &GlassTheme) -> El {
    let filter = s.bookshelf_filter.as_str();
    let mode = match s.config.bookshelf_view_mode.as_str() {
        "3d" => "3d",
        "list" => "list",
        _ => "spine",
    };

    let view_toggle = row()
        .center_y()
        .gap(4.0)
        .padding(3.0)
        .radius(9.0)
        .fill(g.surface_sunken)
        .border(1.0, g.rim_subtle)
        .child(mode_pill(g, "3D 书脊", "spine", mode == "spine", "shelf-mode-spine"))
        .child(mode_pill(g, "3D 平铺", "3d", mode == "3d", "shelf-mode-3d"))
        .child(mode_pill(g, "列表", "list", mode == "list", "shelf-mode-list"));

    let filters = row()
        .center_y()
        .gap(6.0)
        .child(if mode == "spine" {
            glass_pill(g, s.bookshelf_edit_pose)
                .key("shelf-edit-pose-toggle")
                .h(30.0)
                .px(12.0)
                .on_press(|s: &mut AppState| {
                    s.bookshelf_edit_pose = !s.bookshelf_edit_pose;
                    if !s.bookshelf_edit_pose {
                        s.bookshelf_pose_target = None;
                    }
                })
                .child(
                    text(if s.bookshelf_edit_pose { "✓ 结束摆放" } else { "调整摆放" })
                        .font(TextStyle::new(12.0, 600.0))
                        .color(if s.bookshelf_edit_pose {
                            g.accent_contrast
                        } else {
                            g.text_primary
                        }),
                )
        } else {
            el()
        })
        .child(filter_pill(g, "全部", "", filter.is_empty(), "shelf-filter-all"))
        .child(filter_pill(g, "懒人听书", "lrts", filter == "lrts", "shelf-filter-lrts"))
        .child(filter_pill(g, "喜马拉雅", "ximalaya", filter == "ximalaya", "shelf-filter-xm"))
        .child(filter_pill(g, "起点听书", "qidian", filter == "qidian", "shelf-filter-qd"));

    let header = row()
        .w_full()
        .center_y()
        .justify_between()
        .gap(12.0)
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
        .child(filters);

    let visible_items: Vec<(usize, &BookshelfItem)> = s
        .config
        .bookshelf
        .iter()
        .enumerate()
        .filter(|(_, item)| filter.is_empty() || item.platform == filter)
        .collect();

    // 3D 书脊模式下的单本姿态调节条（点击「调整摆放」或单本书右上角「⋮」唤出）
    let pose_bar = if mode == "spine" && (s.bookshelf_edit_pose || s.bookshelf_pose_target.is_some()) {
        Some(build_pose_control_bar(s, g))
    } else {
        None
    };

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
            "spine" => build_spine_bookshelf(s, g, &visible_items),
            "3d" => build_3d_grid_bookshelf(g, &visible_items),
            _ => build_list_bookshelf(g, &visible_items),
        }
    };

    let mut card = glass_card(g)
        .key("page-bookshelf")
        .w_full()
        .h_full()
        .min_h(0.0)
        .padding(18.0)
        .gap(12.0)
        .child(header);

    if let Some(bar) = pose_bar {
        card = card.child(bar);
    }

    card.child(scrollable_box("bookshelf-scroll", k, body))
        .child(el())
}

// ========================================================================= //
// 单本摆放姿态控制条（竖立 / 平躺 / 左倾 / 右倾 / 展陈）
// ========================================================================= //
fn build_pose_control_bar(s: &AppState, g: &GlassTheme) -> El {
    let target = s
        .bookshelf_pose_target
        .and_then(|idx| s.config.bookshelf.get(idx).map(|item| (idx, item)));

    let bar = row()
        .key("shelf-pose-bar")
        .w_full()
        .px(12.0)
        .py(8.0)
        .gap(8.0)
        .center_y()
        .radius(10.0)
        .fill(g.surface_sunken)
        .border(1.0, g.accent_border);

    if let Some((idx, item)) = target {
        let cur_pose = normalize_pose(&item.pose);
        let plat_key = item.platform.clone();
        let album_id = item.album_id.clone();

        let mut r = bar
            .child(
                text(format!("《{}》", item.title))
                    .font(TextStyle::new(12.5, 600.0))
                    .color(g.text_primary)
                    .max_w(200.0)
                    .truncate(),
            )
            .child(
                text("摆放姿态：")
                    .font(TextStyle::new(11.5, 400.0))
                    .color(g.text_muted),
            );

        for (pose_key, pose_label) in POSE_OPTIONS {
            let active = cur_pose == pose_key;
            r = r.child(
                glass_pill(g, active)
                    .key(format!("pose-btn-{pose_key}"))
                    .h(26.0)
                    .px(10.0)
                    .on_press(move |s: &mut AppState| s.set_bookshelf_item_pose(idx, pose_key))
                    .child(
                        text(pose_label)
                            .font(TextStyle::new(11.5, if active { 600.0 } else { 500.0 }))
                            .color(if active { g.accent_contrast } else { g.text_primary }),
                    ),
            );
        }

        r.child(el().grow(1.0))
            .child(
                glass_pill(g, false)
                    .key("pose-open-album")
                    .h(26.0)
                    .px(10.0)
                    .on_press(move |s: &mut AppState| s.open_bookshelf_item(idx))
                    .child(
                        text("打开专辑")
                            .font(TextStyle::new(11.5, 500.0))
                            .color(g.text_primary),
                    ),
            )
            .child(
                glass_pill(g, false)
                    .key("pose-remove-album")
                    .h(26.0)
                    .px(10.0)
                    .on_press(move |s: &mut AppState| s.remove_from_bookshelf(&plat_key, &album_id))
                    .child(
                        text("移除")
                            .font(TextStyle::new(11.5, 500.0))
                            .color(g.danger),
                    ),
            )
            .child(
                glass_pill(g, false)
                    .key("pose-done")
                    .h(26.0)
                    .px(10.0)
                    .on_press(|s: &mut AppState| {
                        s.bookshelf_pose_target = None;
                        s.bookshelf_edit_pose = false;
                    })
                    .child(
                        text("完成")
                            .font(TextStyle::new(11.5, 500.0))
                            .color(g.text_secondary),
                    ),
            )
    } else {
        bar.child(
            text("点击任意书本即可单独切换姿态（竖立 / 平躺 / 左倾 / 右倾 / 展陈）")
                .font(TextStyle::new(12.0, 500.0))
                .color(g.text_secondary)
                .grow(1.0)
                .truncate(),
        )
        .child(
            glass_pill(g, false)
                .key("pose-all-upright")
                .h(26.0)
                .px(10.0)
                .on_press(|s: &mut AppState| s.set_all_bookshelf_pose("upright"))
                .child(text("全部竖立").font(TextStyle::new(11.5, 500.0)).color(g.text_primary)),
        )
        .child(
            glass_pill(g, false)
                .key("pose-all-display")
                .h(26.0)
                .px(10.0)
                .on_press(|s: &mut AppState| s.set_all_bookshelf_pose("display"))
                .child(text("全部展陈").font(TextStyle::new(11.5, 500.0)).color(g.text_primary)),
        )
    }
}

// ========================================================================= //
// 1. 3D 书脊模式（插入书架只露书脊一侧，每本支持 5 种独立摆放姿态）
// ========================================================================= //
fn build_spine_bookshelf(s: &AppState, g: &GlassTheme, items: &[(usize, &BookshelfItem)]) -> El {
    // 按每本书的实际横向占位动态分行排布在架板上
    let mut rows: Vec<Vec<(usize, &BookshelfItem)>> = Vec::new();
    let mut cur_row: Vec<(usize, &BookshelfItem)> = Vec::new();
    let mut cur_w = 0.0f32;

    for &(idx, item) in items {
        let w = pose_slot_width(item);
        let gap = if cur_row.is_empty() { 0.0 } else { 10.0 };
        if !cur_row.is_empty() && cur_w + gap + w > SPINE_ROW_MAX_W {
            rows.push(std::mem::take(&mut cur_row));
            cur_w = 0.0;
        }
        cur_w += if cur_row.is_empty() { w } else { 10.0 + w };
        cur_row.push((idx, item));
    }
    if !cur_row.is_empty() {
        rows.push(cur_row);
    }

    let mut shelves = col().w_full().pt(6.0).px(8.0).gap(26.0);

    for (row_idx, row_items) in rows.into_iter().enumerate() {
        let mut book_row = row().w_full().px(18.0).gap(10.0);
        for (idx, item) in row_items {
            let selected = s.bookshelf_pose_target == Some(idx);
            let edit_mode = s.bookshelf_edit_pose;
            book_row = book_row.child(spine_shelf_item(g, idx, item, selected, edit_mode));
        }

        let shelf_unit = col()
            .key(format!("shelf-spine-row-{row_idx}"))
            .w_full()
            .gap(0.0)
            .child(book_row)
            .child(el().h(3.0))
            .child(shelf_board(g, row_idx));

        shelves = shelves.child(shelf_unit);
    }

    shelves
}

fn pose_slot_width(item: &BookshelfItem) -> f32 {
    match normalize_pose(&item.pose) {
        "flat" => 176.0,
        "lean_left" | "lean_right" => 84.0,
        "display" => BOOK_COVER_W + 10.0,
        _ => spine_thickness(item) + 4.0,
    }
}

fn spine_thickness(item: &BookshelfItem) -> f32 {
    let mut h: usize = 17;
    for b in item.album_id.bytes() {
        h = h.wrapping_mul(31).wrapping_add(b as usize);
    }
    46.0 + (h % 4) as f32 * 4.0 // 46 / 50 / 54 / 58 px，模拟真实书本厚薄变化
}

fn spine_height(item: &BookshelfItem) -> f32 {
    let mut h: usize = 53;
    for b in item.title.bytes() {
        h = h.wrapping_mul(33).wrapping_add(b as usize);
    }
    186.0 + (h % 4) as f32 * 6.0 // 186 ~ 204 px，自然高低错落
}

fn spine_shelf_item(
    g: &GlassTheme,
    idx: usize,
    item: &BookshelfItem,
    selected: bool,
    edit_mode: bool,
) -> El {
    let pose = normalize_pose(&item.pose);
    let slot_w = pose_slot_width(item);

    let book_el = match pose {
        "flat" => render_flat_book(g, idx, item, selected, edit_mode),
        "lean_left" => render_spine_book(g, idx, item, selected, edit_mode, -0.19),
        "lean_right" => render_spine_book(g, idx, item, selected, edit_mode, 0.19),
        "display" => render_display_book_in_spine_mode(g, idx, item, selected, edit_mode),
        _ => render_spine_book(g, idx, item, selected, edit_mode, 0.0),
    };

    // 所有书本底部齐平落在架板平面上（col 固定高度 + 顶部弹性空白推到底部）
    col()
        .key(format!("spine-slot-{idx}"))
        .w(slot_w)
        .h(SPINE_SHELF_H)
        .center_y()
        .child(el().grow(1.0))
        .child(book_el)
}

/// 竖立 / 左倾 / 右倾 立体书脊
fn render_spine_book(
    g: &GlassTheme,
    idx: usize,
    item: &BookshelfItem,
    selected: bool,
    edit_mode: bool,
    angle_rad: f32,
) -> El {
    let w = spine_thickness(item);
    let h = spine_height(item);
    let (top_c, bot_c, foil) = book_jacket_palette(&item.album_id, &item.title);
    let (plat_label, _) = platform_meta(g, &item.platform);
    let plat_short = plat_label.chars().next().map(|c| c.to_string()).unwrap_or_default();

    let paper_cap = if g.dark { rgb(66, 70, 84) } else { rgb(232, 228, 218) };

    // 竖排书名（每字一行，最多 8 字，清晰排版在书脊中央）
    let mut chars: Vec<String> = item
        .title
        .chars()
        .filter(|c| !c.is_whitespace())
        .take(8)
        .map(|c| c.to_string())
        .collect();
    if item.title.chars().filter(|c| !c.is_whitespace()).count() > 8 {
        if let Some(last) = chars.last_mut() {
            *last = "…".into();
        }
    }

    let mut vertical_title = col().center_y().gap(1.0);
    for ch in chars {
        vertical_title = vertical_title.child(
            text(ch)
                .font(TextStyle::new(11.5, 650.0))
                .color(Color::WHITE.alpha(0.95)),
        );
    }

    let border_c = if selected {
        g.accent
    } else {
        Color::WHITE.alpha(0.24)
    };
    let border_w = if selected { 2.0 } else { 1.0 };

    let spine = el()
        .key(format!("spine-book-{idx}"))
        .size(w, h)
        .radius(5.0)
        .gradient(top_c, bot_c)
        .border(border_w, border_c)
        .shadow(
            6.0,
            14.0,
            if selected {
                g.shadow_glow
            } else {
                Color { r: 0.0, g: 0.0, b: 0.0, a: if g.dark { 0.56 } else { 0.24 } }
            },
        )
        .cursor(Cursor::Pointer)
        .rotate(angle_rad)
        .motion(motion::DEFAULT)
        .hover(top_c.alpha(0.90))
        .on_press(move |s: &mut AppState| {
            if edit_mode {
                s.bookshelf_pose_target = Some(idx);
            } else {
                s.open_bookshelf_item(idx);
            }
        })
        // 顶部纸页切口高光（立体插入感）
        .child(
            el().pin(Some(3.0), Some(0.0), Some(3.0), None)
                .h(4.0)
                .radius(2.0)
                .fill(paper_cap),
        )
        // 左侧弧面高光条
        .child(
            el().pin(Some(0.0), Some(0.0), None, Some(0.0))
                .w(6.0)
                .fill(Color::WHITE.alpha(0.11)),
        )
        // 右侧弧面暗影条
        .child(
            el().pin(None, Some(0.0), Some(0.0), Some(0.0))
                .w(6.0)
                .fill(Color::BLACK.alpha(0.22)),
        )
        // 书脊内容：顶部姿态按钮 + 烫金线 + 竖排书名 + 底部平台徽标
        .child(
            col()
                .w_full()
                .h_full()
                .pt(7.0)
                .pb(7.0)
                .px(4.0)
                .center_y()
                .justify_between()
                .child(
                    col()
                        .w_full()
                        .center_y()
                        .gap(4.0)
                        .child(
                            row()
                                .key(format!("spine-pose-trigger-{idx}"))
                                .role("button")
                                .label("调整此书摆放姿态")
                                .size(18.0, 16.0)
                                .center()
                                .radius(4.0)
                                .fill(Color::BLACK.alpha(0.30))
                                .hover(g.accent_solid)
                                .cursor(Cursor::Pointer)
                                .on_press(move |s: &mut AppState| {
                                    s.bookshelf_pose_target = Some(idx);
                                })
                                .child(
                                    text("⋮")
                                        .font(TextStyle::new(11.0, 700.0))
                                        .color(Color::WHITE.alpha(0.88)),
                                ),
                        )
                        .child(el().w(w - 14.0).h(2.0).radius(1.0).fill(foil.alpha(0.85))),
                )
                .child(vertical_title)
                .child(
                    col()
                        .w_full()
                        .center_y()
                        .gap(4.0)
                        .child(el().w(w - 14.0).h(1.5).radius(1.0).fill(foil.alpha(0.55)))
                        .child(
                            row()
                                .size(18.0, 16.0)
                                .center()
                                .radius(4.0)
                                .fill(Color::BLACK.alpha(0.42))
                                .child(
                                    text(plat_short)
                                        .font(TextStyle::new(9.0, 700.0))
                                        .color(Color::WHITE.alpha(0.90)),
                                ),
                        ),
                ),
        );

    spine
}

/// 平躺姿态：横向卧于架板上，露出横向书脊与顶部书页边
fn render_flat_book(
    g: &GlassTheme,
    idx: usize,
    item: &BookshelfItem,
    selected: bool,
    edit_mode: bool,
) -> El {
    let (top_c, bot_c, foil) = book_jacket_palette(&item.album_id, &item.title);
    let (plat_label, _) = platform_meta(g, &item.platform);
    let paper_bg = if g.dark { rgb(66, 70, 84) } else { rgb(232, 228, 218) };
    let border_c = if selected { g.accent } else { Color::WHITE.alpha(0.24) };
    let border_w = if selected { 2.0 } else { 1.0 };

    col()
        .key(format!("flat-book-{idx}"))
        .w(170.0)
        .gap(0.0)
        .motion(motion::DEFAULT)
        // 顶部书页与封面边缘（模拟平躺时的厚度层次）
        .child(
            el().w(162.0)
                .h(5.0)
                .ml(4.0)
                .radius(2.0)
                .fill(paper_bg)
                .border_sides([1.0, 1.0, 0.0, 1.0], Color::WHITE.alpha(0.18)),
        )
        // 横向书脊主体
        .child(
            row()
                .w(170.0)
                .h(42.0)
                .px(8.0)
                .gap(7.0)
                .center_y()
                .radius(5.0)
                .gradient(top_c, bot_c)
                .border(border_w, border_c)
                .shadow(
                    5.0,
                    12.0,
                    if selected {
                        g.shadow_glow
                    } else {
                        Color { r: 0.0, g: 0.0, b: 0.0, a: if g.dark { 0.55 } else { 0.24 } }
                    },
                )
                .cursor(Cursor::Pointer)
                .hover(top_c.alpha(0.90))
                .on_press(move |s: &mut AppState| {
                    if edit_mode {
                        s.bookshelf_pose_target = Some(idx);
                    } else {
                        s.open_bookshelf_item(idx);
                    }
                })
                .child(el().w(2.5).h(26.0).radius(1.5).fill(foil.alpha(0.85)))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(
                            text(&item.title)
                                .font(TextStyle::new(11.5, 650.0))
                                .color(Color::WHITE)
                                .truncate(),
                        )
                        .child(
                            text(plat_label)
                                .font(TextStyle::new(9.0, 500.0))
                                .color(Color::WHITE.alpha(0.72))
                                .truncate(),
                        ),
                )
                .child(
                    row()
                        .key(format!("flat-pose-trigger-{idx}"))
                        .role("button")
                        .label("调整此书摆放姿态")
                        .size(20.0, 20.0)
                        .center()
                        .radius(5.0)
                        .fill(Color::BLACK.alpha(0.32))
                        .hover(g.accent_solid)
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut AppState| {
                            s.bookshelf_pose_target = Some(idx);
                        })
                        .child(
                            text("⋮")
                                .font(TextStyle::new(11.0, 700.0))
                                .color(Color::WHITE.alpha(0.90)),
                        ),
                ),
        )
}

/// 展陈姿态（在 3D 书脊模式中正面立起展示整幅精装封面）
fn render_display_book_in_spine_mode(
    g: &GlassTheme,
    idx: usize,
    item: &BookshelfItem,
    selected: bool,
    edit_mode: bool,
) -> El {
    let cover = shelf_book_cover_inner(g, idx, item, selected, edit_mode, true);
    cover
}

// ========================================================================= //
// 2. 3D 平铺模式（全部正面精装封面平铺于磨砂架板上，架下显示书名）
// ========================================================================= //
fn build_3d_grid_bookshelf(g: &GlassTheme, items: &[(usize, &BookshelfItem)]) -> El {
    let mut shelves = col().w_full().pt(8.0).px(8.0).gap(26.0);

    for (row_idx, chunk) in items.chunks(GRID_COLS).enumerate() {
        let mut cover_row = row().w_full().px(14.0).gap(20.0);
        for &(idx, item) in chunk {
            cover_row = cover_row.child(
                row()
                    .key(format!("shelf-3d-book-{idx}"))
                    .w(BOOK_SLOT_W)
                    .center()
                    .child(shelf_book_cover_inner(g, idx, item, false, false, false)),
            );
        }

        let board = shelf_board(g, row_idx);

        let mut caption_row = row().w_full().px(14.0).gap(20.0);
        for &(idx, item) in chunk {
            caption_row = caption_row.child(shelf_caption(g, idx, item));
        }

        let shelf_unit = col()
            .key(format!("shelf-3d-row-{row_idx}"))
            .w_full()
            .gap(0.0)
            .child(cover_row)
            .child(el().h(4.0))
            .child(board)
            .child(el().h(8.0))
            .child(caption_row);

        shelves = shelves.child(shelf_unit);
    }

    shelves
}

fn shelf_board(g: &GlassTheme, row_idx: usize) -> El {
    let (top_c, bot_c, edge_top, shadow_c) = if g.dark {
        (
            Color::WHITE.alpha(0.14),
            Color::WHITE.alpha(0.03),
            Color::WHITE.alpha(0.24),
            Color { r: 0.0, g: 0.0, b: 0.0, a: 0.55 },
        )
    } else {
        (
            Color::WHITE.alpha(0.95),
            rgb(214, 218, 228).alpha(0.75),
            Color::WHITE.alpha(0.98),
            rgb(16, 20, 40).alpha(0.16),
        )
    };
    el().key(format!("shelf-board-{row_idx}"))
        .w_full()
        .h(12.0)
        .radius(4.0)
        .gradient(top_c, bot_c)
        .border_sides([1.0, 0.0, 0.0, 0.0], edge_top)
        .shadow(5.0, 14.0, shadow_c)
}

fn shelf_book_cover_inner(
    g: &GlassTheme,
    idx: usize,
    item: &BookshelfItem,
    selected: bool,
    edit_mode: bool,
    show_pose_btn: bool,
) -> El {
    let (plat_label, _) = platform_meta(g, &item.platform);
    let (jacket_top, jacket_bot, accent_line) = book_jacket_palette(&item.album_id, &item.title);
    let plat_key = item.platform.clone();
    let album_id = item.album_id.clone();

    let paper_bg = if g.dark {
        rgb(52, 56, 68)
    } else {
        rgb(232, 229, 220)
    };
    let paper_edge = if g.dark {
        Color::WHITE.alpha(0.14)
    } else {
        rgb(180, 174, 160)
    };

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
            .fill(Color::BLACK.alpha(0.36))
            .hover(g.accent_solid)
            .cursor(Cursor::Pointer)
            .motion(motion::SNAPPY)
            .on_press(move |s: &mut AppState| {
                s.bookshelf_pose_target = Some(idx);
            })
            .child(
                text("⋮")
                    .font(TextStyle::new(12.0, 700.0))
                    .color(Color::WHITE.alpha(0.92)),
            )
    } else {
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
                s.remove_from_bookshelf(&plat_key, &album_id);
            })
            .child(
                text("×")
                    .font(TextStyle::new(12.0, 600.0))
                    .color(Color::WHITE.alpha(0.90)),
            )
    };

    let front_cover = el()
        .size(BOOK_COVER_W, BOOK_COVER_H)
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
        .cursor(Cursor::Pointer)
        .motion(motion::SNAPPY)
        .hover(jacket_top.alpha(0.92))
        .on_press(move |s: &mut AppState| {
            if edit_mode {
                s.bookshelf_pose_target = Some(idx);
            } else {
                s.open_bookshelf_item(idx);
            }
        })
        // 左侧立体书脊折痕与高光带
        .child(
            el().pin(Some(0.0), Some(0.0), None, Some(0.0))
                .w(11.0)
                .gradient(Color::WHITE.alpha(0.16), Color::BLACK.alpha(0.22))
                .border_sides([0.0, 1.0, 0.0, 0.0], Color::BLACK.alpha(0.28)),
        )
        .child(
            col()
                .w_full()
                .h_full()
                .pl(18.0)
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
                                        .font(TextStyle::new(9.5, 600.0))
                                        .color(Color::WHITE.alpha(0.94)),
                                ),
                        )
                        .child(top_right_btn),
                )
                .child(
                    col()
                        .w_full()
                        .gap(8.0)
                        .child(
                            text(&item.title)
                                .font(TextStyle::new(13.5, 700.0))
                                .color(Color::WHITE)
                                .wrap()
                                .w_full(),
                        )
                        .child(el().w(30.0).h(2.5).radius(1.5).fill(accent_line)),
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
                                        .font(TextStyle::new(9.5, 600.0).features("'tnum' 1"))
                                        .color(Color::WHITE.alpha(0.92)),
                                ),
                        ),
                ),
        );

    el().size(BOOK_COVER_W + 6.0, BOOK_COVER_H)
        .child(
            el().pin(None, Some(4.0), Some(0.0), Some(4.0))
                .w(8.0)
                .radius(3.0)
                .fill(paper_bg)
                .border(1.0, paper_edge),
        )
        .child(front_cover)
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
// 3. 经典列表视图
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
                        s.remove_from_bookshelf(&plat_key, &album_id);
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

fn platform_meta(g: &GlassTheme, platform: &str) -> (&'static str, Color) {
    match platform {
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
            s.config.bookshelf_view_mode = mode.to_string();
            if mode != "spine" {
                s.bookshelf_edit_pose = false;
                s.bookshelf_pose_target = None;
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
        .px(13.0)
        .on_press(move |s: &mut AppState| s.bookshelf_filter = value.to_string())
        .child(
            text(label)
                .font(TextStyle::new(12.0, if active { 600.0 } else { 500.0 }))
                .color(if active { g.accent_contrast } else { g.text_primary }),
        )
}
