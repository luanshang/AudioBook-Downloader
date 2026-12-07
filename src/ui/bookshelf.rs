//! 「书架」液态玻璃页面：管理已收藏的懒人听书、喜马拉雅与起点专辑，一键打开并加载章节。

use crate::ui::glass::{GlassTheme, glass_badge, glass_card, glass_pill, glass_row};
use crate::ui::scrollable_box;
use crate::ui::state::AppState;
use rune::{Color, Cursor, El, TextStyle, col, el, row, text};
use rune_kit::Kit;

pub fn view(s: &AppState, k: &Kit, g: &GlassTheme) -> El {
    let filter = s.bookshelf_filter.as_str();

    let filters = row()
        .center_y()
        .gap(8.0)
        .child(filter_pill(g, "全部", "", filter == "", "shelf-filter-all"))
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
                )),
        )
        .child(filters);

    let mut list_col = col().w_full().gap(8.0);
    let mut visible_count = 0usize;

    for (idx, item) in s.config.bookshelf.iter().enumerate() {
        if !filter.is_empty() && item.platform != filter {
            continue;
        }
        visible_count += 1;

        let (plat_label, plat_color) = match item.platform.as_str() {
            "lrts" => ("懒人听书", g.accent),
            "ximalaya" => ("喜马拉雅", Color { r: 0.29, g: 0.56, b: 1.0, a: 1.0 }),
            "qidian" => ("起点听书", Color { r: 0.22, g: 0.80, b: 0.62, a: 1.0 }),
            _ => ("其他", g.text_muted),
        };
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

    if visible_count == 0 {
        list_col = list_col.child(
            col()
                .w_full()
                .py(56.0)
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
                ),
        );
    }

    glass_card(g)
        .key("page-bookshelf")
        .w_full()
        .h_full()
        .min_h(0.0)
        .padding(18.0)
        .gap(14.0)
        .child(header)
        .child(scrollable_box("bookshelf-scroll", k, list_col))
        .child(el())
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
