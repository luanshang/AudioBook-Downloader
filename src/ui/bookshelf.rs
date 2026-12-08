//! 「书架」页面：支持「3D 书架」（借鉴 Cmbok 立体封面 + 磨砂架板 + 架下书名）与「列表视图」双模式切换，
//! 管理已收藏的懒人听书、喜马拉雅与起点专辑，一键打开并加载章节。

use crate::core::settings::BookshelfItem;
use crate::ui::glass::{GlassTheme, glass_badge, glass_card, glass_pill, glass_row, rgb};
use crate::ui::scrollable_box;
use crate::ui::state::AppState;
use rune::tok::motion;
use rune::{Color, Cursor, El, TextStyle, col, el, row, text};
use rune_kit::Kit;

const SHELF_COLS: usize = 5;
const BOOK_SLOT_W: f32 = 160.0;
const BOOK_COVER_W: f32 = 144.0;
const BOOK_COVER_H: f32 = 204.0;

pub fn view(s: &AppState, k: &Kit, g: &GlassTheme) -> El {
    let filter = s.bookshelf_filter.as_str();
    let is_3d = s.config.bookshelf_view_mode != "list";

    let view_toggle = row()
        .center_y()
        .gap(4.0)
        .padding(3.0)
        .radius(9.0)
        .fill(g.surface_sunken)
        .border(1.0, g.rim_subtle)
        .child(mode_pill(g, "3D 书架", "3d", is_3d, "shelf-mode-3d"))
        .child(mode_pill(g, "列表", "list", !is_3d, "shelf-mode-list"));

    let filters = row()
        .center_y()
        .gap(6.0)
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
    } else if is_3d {
        build_3d_bookshelf(g, &visible_items)
    } else {
        build_list_bookshelf(g, &visible_items)
    };

    glass_card(g)
        .key("page-bookshelf")
        .w_full()
        .h_full()
        .min_h(0.0)
        .padding(18.0)
        .gap(14.0)
        .child(header)
        .child(scrollable_box("bookshelf-scroll", k, body))
        .child(el())
}

// ========================================================================= //
// Cmbok 风格 3D 书架视图：立体精装封面 + 书脊折痕/纸页厚度 + 磨砂架板 + 架下书名
// ========================================================================= //
fn build_3d_bookshelf(g: &GlassTheme, items: &[(usize, &BookshelfItem)]) -> El {
    let mut shelves = col().w_full().pt(8.0).px(8.0).gap(26.0);

    for (row_idx, chunk) in items.chunks(SHELF_COLS).enumerate() {
        // 1. 封面行（立于架板之上，留 4px 阴影投射间隙）
        let mut cover_row = row().w_full().px(14.0).gap(20.0);
        for &(idx, item) in chunk {
            cover_row = cover_row.child(shelf_book_cover(g, idx, item));
        }

        // 2. 3D 磨砂玻璃架板（顶面高光 1px + 渐变厚度 + 底部投影）
        let board = shelf_board(g, row_idx);

        // 3. 架板下方的书名与副标题行（与上方封面槽严格对齐）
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

fn shelf_book_cover(g: &GlassTheme, idx: usize, item: &BookshelfItem) -> El {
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

    // 精装封面主体（含左侧书脊折痕高光、左上平台角标、右上移除按钮、中央标题、右下集数角标）
    let front_cover = el()
        .size(BOOK_COVER_W, BOOK_COVER_H)
        .radius(6.0)
        .gradient(jacket_top, jacket_bot)
        .border_gradient(1.0, Color::WHITE.alpha(0.28), Color::BLACK.alpha(0.35))
        .shadow(6.0, 16.0, Color { r: 0.0, g: 0.0, b: 0.0, a: if g.dark { 0.56 } else { 0.24 } })
        .cursor(Cursor::Pointer)
        .motion(motion::SNAPPY)
        .hover(jacket_top.alpha(0.92))
        .on_press(move |s: &mut AppState| s.open_bookshelf_item(idx))
        // 左侧立体书脊折痕与高光带
        .child(
            el().pin(Some(0.0), Some(0.0), None, Some(0.0))
                .w(11.0)
                .gradient(Color::WHITE.alpha(0.16), Color::BLACK.alpha(0.22))
                .border_sides([0.0, 1.0, 0.0, 0.0], Color::BLACK.alpha(0.28)),
        )
        // 封面内容排布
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
                                    s.remove_from_bookshelf(&plat_key, &album_id);
                                })
                                .child(
                                    text("×")
                                        .font(TextStyle::new(12.0, 600.0))
                                        .color(Color::WHITE.alpha(0.90)),
                                ),
                        ),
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

    // 立体书本外槽：右侧纸页厚度层 + 前方精装封面
    row()
        .key(format!("shelf-3d-book-{idx}"))
        .w(BOOK_SLOT_W)
        .center()
        .child(
            el().size(BOOK_COVER_W + 6.0, BOOK_COVER_H)
                // 右侧立体纸页厚度块（偏移 6px，模拟真实精装书侧面书页）
                .child(
                    el().pin(None, Some(4.0), Some(0.0), Some(4.0))
                        .w(8.0)
                        .radius(3.0)
                        .fill(paper_bg)
                        .border(1.0, paper_edge),
                )
                .child(front_cover),
        )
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
// 经典列表视图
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

/// 为每本专辑生成稳定且有质感的精装书封配色（顶色, 底色, 装饰线条色）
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
