//! 起点听书液态玻璃页面：书籍搜索、章节加载、试听与 Cookie 登录弹窗。

use crate::ui::glass::{GlassTheme, glass_badge, glass_card, glass_pill, glass_row};
use crate::ui::state::{AppState, OpenSelect, QidianLoginMode};
use crate::ui::{
    album_cover_thumb, player_bar, scrollable_box, scrollable_box_xy, track_table_header,
};
use rune::{Cursor, El, TextStyle, Tx, col, el, row, text};
use rune_kit::{
    Button, ButtonVariant, Checkbox, ControlSize, Dialog, Kit, RadioItem, Select,
    SelectAppearance, Spinner, TextArea, TextInput,
};

pub fn view(s: &AppState, k: &Kit, g: &GlassTheme, layer: &mut Vec<El>) -> El {
    let mode_label = if s.config.qidian_mode == "app" && !s.config.qidian_auth.is_empty() {
        "App 模式"
    } else if !s.config.qidian_cookie.is_empty() {
        "网页模式"
    } else {
        "未登录"
    };

    let toolbar = glass_card(g)
        .key("qd-toolbar")
        .w_full()
        .py(10.0)
        .px(14.0)
        .gap(8.0)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    text("起点听书")
                        .font(TextStyle::new(16.0, 600.0))
                        .color(g.text_primary),
                )
                .child(glass_badge(
                    g,
                    mode_label,
                    if !s.config.qidian_cookie.is_empty() || !s.config.qidian_auth.is_empty() {
                        Some(g.accent)
                    } else {
                        None
                    },
                ))
                .child(
                    glass_pill(g, false)
                        .key("qd-login-btn")
                        .h(30.0)
                        .px(12.0)
                        .on_press(|s: &mut AppState| s.qd_login_open = true)
                        .child(text("用户登录").font(TextStyle::new(12.0, 500.0)).color(g.text_primary)),
                )
                .child(
                    glass_pill(g, false)
                        .key("qd-open-dir")
                        .h(30.0)
                        .px(12.0)
                        .on_press_tx(|s: &mut AppState, tx: &mut Tx| {
                            let title = s.qd_current_title.clone();
                            s.open_download_dir(&title, tx);
                        })
                        .child(text("打开下载目录").font(TextStyle::new(12.0, 500.0)).color(g.text_primary)),
                )
                .child(el().grow(1.0)),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    TextInput::new(&s.qd_search_input)
                        .label("搜索起点听书书籍")
                        .placeholder("搜索起点听书书籍名称或作者...")
                        .width(None)
                        .on_edit(|s: &mut AppState| &mut s.qd_search_input)
                        .on_submit(|s: &mut AppState, _| s.qd_do_search(false))
                        .build(k)
                        .grow(1.0)
                        .key("qd-search-input"),
                )
                .child(
                    glass_pill(g, true)
                        .key("qd-search-btn")
                        .h(32.0)
                        .px(16.0)
                        .on_press(|s: &mut AppState| s.qd_do_search(false))
                        .child(text("搜索（缓存）").font(TextStyle::new(12.5, 600.0)).color(g.accent_contrast)),
                )
                .child(
                    glass_pill(g, false)
                        .key("qd-refresh-btn")
                        .h(32.0)
                        .px(14.0)
                        .on_press(|s: &mut AppState| s.qd_do_search(true))
                        .child(text("重新搜索").font(TextStyle::new(12.5, 500.0)).color(g.text_primary)),
                ),
        );

    let mut books_col = col().w_full().gap(6.0);
    if s.qd_books.is_empty() {
        books_col = books_col.child(
            glass_row(g, false)
                .padding(12.0)
                .child(
                    text("输入书名搜索起点听书")
                        .font(TextStyle::new(12.5, 400.0))
                        .color(g.text_muted),
                ),
        );
    } else {
        for (idx, b) in s.qd_books.iter().enumerate() {
            let selected = s.qd_selected_book == Some(idx);
            books_col = books_col.child(
                glass_row(g, selected)
                    .key(format!("qd-book-{idx}"))
                    .px(10.0)
                    .py(7.0)
                    .gap(10.0)
                    .center_y()
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| s.qd_select_book(idx))
                    .child(album_cover_thumb(s, g, "qidian", &b.adid, 36.0, 48.0))
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(3.0)
                            .child(
                                text(&b.title)
                                    .font(TextStyle::new(13.0, 500.0))
                                    .color(g.text_primary)
                                    .wrap()
                                    .w_full(),
                            )
                            .child(
                                text(&b.author)
                                    .font(TextStyle::new(11.0, 400.0))
                                    .color(g.text_muted)
                                    .wrap()
                                    .w_full(),
                            ),
                    ),
            );
        }
    }

    let left_panel = glass_card(g)
        .key("qd-results-panel")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    text("专辑")
                        .font(TextStyle::new(14.0, 600.0))
                        .color(g.text_primary),
                )
                .child(if s.qd_searching {
                    Spinner::new().size(14.0).build(k)
                } else {
                    el()
                })
                .child(el().grow(1.0))
                .child(if s.qd_books.is_empty() {
                    el()
                } else {
                    glass_badge(g, &format!("{} 条", s.qd_books.len()), None)
                }),
        )
        .child(scrollable_box("qd-results-scroll", k, books_col));

    let page_range = s.qd_page_range();
    let total_pages = s.qd_total_pages();
    let sorted_indices = s.qd_sorted_indices();
    let title_w = s.track_title_col_w;
    let table_w = (20.0 + 18.0 + 8.0 + 44.0 + title_w + 180.0).max(606.0);
    let mut ch_col = col()
        .w(table_w)
        .gap(5.0)
        .child(track_table_header(
            s,
            k,
            g,
            layer,
            crate::worker::Platform::Qidian,
            "qd",
            "标题",
            title_w,
            s.track_dur_col_w,
            s.qd_sort,
            true,
            false,
            table_w,
        ));

    if s.qd_chapters.is_empty() {
        ch_col = ch_col.child(
            glass_row(g, false)
                .w(table_w)
                .padding(12.0)
                .child(
                    text("点击左侧专辑加载节目列表")
                        .font(TextStyle::new(12.5, 400.0))
                        .color(g.text_muted),
                ),
        );
    } else {
        for &idx in &sorted_indices[page_range] {
            let ch = &s.qd_chapters[idx];
            let selected = s.qd_current_chapter == Some(idx);
            ch_col = ch_col.child(
                glass_row(g, selected)
                    .key(format!("qd-ch-{idx}"))
                    .w(table_w)
                    .h(38.0)
                    .px(10.0)
                    .gap(8.0)
                    .center_y()
                    .child(
                        Checkbox::new(ch.checked)
                            .on_toggle(move |s: &mut AppState| {
                                if let Some(c) = s.qd_chapters.get_mut(idx) {
                                    c.checked = !c.checked;
                                }
                            })
                            .build(k)
                            .key(format!("qd-chk-{idx}")),
                    )
                    .child(
                        row()
                            .grow(1.0)
                            .min_w(0.0)
                            .h_full()
                            .center_y()
                            .gap(8.0)
                            .cursor(Cursor::Pointer)
                            .on_press(move |s: &mut AppState| s.qd_play_chapter(idx))
                            .child(
                                text(format!("{:03}", idx + 1))
                                    .font(TextStyle::new(11.5, 500.0).features("'tnum' 1"))
                                    .color(g.text_muted)
                                    .w(44.0),
                            )
                            .child(
                                text(&ch.title)
                                    .font(TextStyle::new(13.0, if selected { 600.0 } else { 400.0 }))
                                    .color(g.text_primary)
                                    .w(title_w)
                                    .truncate(),
                            ),
                    ),
            );
        }
    }

    let page_options: Vec<String> = (1..=total_pages).map(|i| i.to_string()).collect();
    let cur_page_str = s.qd_page.to_string();
    let page_select = Select::new("qd-page-select", &page_options)
        .label("页码选择")
        .appearance(SelectAppearance::Field)
        .width(68.0)
        .current(Some(cur_page_str.as_str()))
        .open(s.open_select == Some(OpenSelect::QidianPage))
        .on_toggle(|s: &mut AppState| {
            s.open_select = if s.open_select == Some(OpenSelect::QidianPage) {
                None
            } else {
                Some(OpenSelect::QidianPage)
            };
        })
        .on_close(|s: &mut AppState| s.open_select = None)
        .on_choose(|s: &mut AppState, val: &str, _: &mut Tx| {
            if let Ok(p) = val.parse::<usize>() {
                s.qd_page = p.clamp(1, s.qd_total_pages());
            }
            s.open_select = None;
        })
        .build(k, layer);

    let right_panel = glass_card(g)
        .key("qd-chapters-panel")
        .grow(2.0)
        .min_w(0.0)
        .h_full()
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    text(if s.qd_current_title.is_empty() {
                        "节目列表".to_string()
                    } else {
                        format!("节目列表 — {}", s.qd_current_title)
                    })
                    .font(TextStyle::new(14.0, 600.0))
                    .color(g.text_primary)
                    .grow(1.0)
                    .min_w(0.0)
                    .truncate(),
                )
                .child(if s.qd_loading_book {
                    Spinner::new().size(14.0).build(k)
                } else {
                    el()
                })
                .child(if s.qd_chapters.is_empty() {
                    el()
                } else {
                    glass_badge(g, &format!("共 {} 集", s.qd_chapters.len()), Some(g.accent))
                })
                .child(if s.qd_current_adid.is_empty() {
                    el()
                } else {
                    let in_shelf = s.is_in_bookshelf("qidian", &s.qd_current_adid);
                    glass_pill(g, in_shelf)
                        .key("qd-toggle-bookshelf")
                        .h(26.0)
                        .px(11.0)
                        .on_press(|s: &mut AppState| {
                            let id = s.qd_current_adid.clone();
                            let title = s.qd_current_title.clone();
                            let cover = if !s.qd_current_cover.trim().is_empty() {
                                s.qd_current_cover.clone()
                            } else {
                                s.qd_books
                                    .iter()
                                    .find(|b| b.adid == id)
                                    .map(|b| b.cover.clone())
                                    .unwrap_or_default()
                            };
                            let sub = format!("共 {} 集", s.qd_chapters.len());
                            s.toggle_bookshelf("qidian", id, title, sub, cover);
                        })
                        .child(
                            text(if in_shelf { "★ 已在书架" } else { "+ 加入书架" })
                                .font(TextStyle::new(11.5, 600.0))
                                .color(if in_shelf { g.accent_contrast } else { g.text_primary }),
                        )
                }),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .gap(10.0)
                .child(
                    text("每页 50 集 · 拖动表头竖线可调列宽 · Shift+滚轮横向滚动")
                        .font(TextStyle::new(11.5, 400.0))
                        .color(g.text_muted)
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                )
                .child(
                    if (s.track_title_col_w - 440.0).abs() > 1.0
                        || (s.track_dur_col_w - 72.0).abs() > 1.0
                    {
                        glass_pill(g, false)
                            .key("qd-reset-cols")
                            .h(22.0)
                            .px(8.0)
                            .on_press(|s: &mut AppState| s.reset_track_col_widths())
                            .child(
                                text("重置列宽")
                                    .font(TextStyle::new(10.5, 500.0))
                                    .color(g.text_secondary),
                            )
                    } else {
                        el()
                    },
                ),
        )
        .child(scrollable_box_xy("qd-chapters-scroll", k, ch_col))
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    Button::new("上一页")
                        .variant(ButtonVariant::Outline)
                        .control_size(ControlSize::Regular)
                        .disabled(s.qd_page <= 1)
                        .on_press(|s: &mut AppState| {
                            if s.qd_page > 1 {
                                s.qd_page -= 1;
                            }
                        })
                        .build(k)
                        .key("qd-prev-page"),
                )
                .child(page_select)
                .child(
                    text(format!("/ {total_pages}"))
                        .font(TextStyle::new(12.0, 500.0))
                        .color(g.text_muted),
                )
                .child(
                    Button::new("下一页")
                        .variant(ButtonVariant::Outline)
                        .control_size(ControlSize::Regular)
                        .disabled(s.qd_page >= total_pages)
                        .on_press(|s: &mut AppState| {
                            if s.qd_page < s.qd_total_pages() {
                                s.qd_page += 1;
                            }
                        })
                        .build(k)
                        .key("qd-next-page"),
                )
                .child(el().grow(1.0))
                .child(
                    glass_pill(g, false)
                        .key("qd-refetch-all")
                        .h(30.0)
                        .px(12.0)
                        .on_press(|s: &mut AppState| {
                            if !s.qd_loading_book {
                                s.qd_refetch_book();
                            }
                        })
                        .child(
                            text(if s.qd_loading_book { "获取中..." } else { "重新获取" })
                                .font(TextStyle::new(12.0, 500.0))
                                .color(g.text_primary),
                        ),
                ),
        );

    build_login_dialog(s, k, layer);

    let bar = player_bar(
        s,
        k,
        g,
        &s.qd_status,
        |s| s.qd_play_relative(-1),
        |s| {
            if s.player.is_playing {
                s.player.toggle();
            } else if let Some(idx) = s.qd_current_chapter {
                if s.player.platform == Some(crate::worker::Platform::Qidian)
                    && s.player.track_index == Some(idx)
                {
                    s.player.toggle();
                } else {
                    s.qd_play_chapter(idx);
                }
            } else if !s.qd_chapters.is_empty() {
                s.qd_play_chapter(0);
            }
        },
        |s| s.qd_play_relative(1),
    );

    col()
        .key("page-qidian")
        .w_full()
        .h_full()
        .min_h(0.0)
        .gap(12.0)
        .child(toolbar)
        .child(
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(12.0)
                .child(left_panel)
                .child(right_panel),
        )
        .child(bar)
}

fn build_login_dialog(s: &AppState, k: &Kit, layer: &mut Vec<El>) {
    let modes = col()
        .w(168.0)
        .gap(10.0)
        .child(
            RadioItem::new("网页账密 / 验证码", s.qd_login_mode == QidianLoginMode::WebQr)
                .on_select(|s: &mut AppState| s.qd_login_mode = QidianLoginMode::WebQr)
                .build(k),
        )
        .child(
            RadioItem::new("手动粘贴 Cookie", s.qd_login_mode == QidianLoginMode::Cookie)
                .on_select(|s: &mut AppState| s.qd_login_mode = QidianLoginMode::Cookie)
                .build(k),
        )
        .child(
            RadioItem::new("App 抓包登录", s.qd_login_mode == QidianLoginMode::App)
                .on_select(|s: &mut AppState| s.qd_login_mode = QidianLoginMode::App)
                .build(k),
        );

    let detail = match s.qd_login_mode {
        QidianLoginMode::WebQr => col()
            .grow(1.0)
            .gap(10.0)
            .child(
                text("起点网页端支持「账号密码」与「手机短信验证码」登录。在浏览器完成登录后，按 F12 复制起点域名请求中的 Cookie，切换到左侧「手动粘贴 Cookie」（或侧栏「登录配置 → 智能解析」）保存应用。起点认证与懒人听书相互独立。")
                    .font(k.ty.text_small)
                    .color(k.c.text_muted)
                    .wrap()
                    .w_full(),
            )
            .child(
                row().gap(8.0).child(
                    Button::new("打开起点登录页（账密 / 验证码）")
                        .variant(ButtonVariant::Neutral)
                        .on_press_tx(|_: &mut AppState, tx: &mut Tx| {
                            let _ = tx.open_url("https://my.qidian.com/");
                        })
                        .build(k),
                ),
            )
            .child(
                text(&s.qd_login_status)
                    .font(k.ty.text_small)
                    .color(k.c.text_muted)
                    .wrap()
                    .w_full(),
            ),
        QidianLoginMode::Cookie => col()
            .grow(1.0)
            .min_w(0.0)
            .gap(10.0)
            .child(
                text("粘贴浏览器或抓包中起点域名的 Cookie（仅用于起点，不影响懒人听书）：")
                    .font(k.ty.text_small)
                    .color(k.c.text_muted)
                    .wrap()
                    .w_full(),
            )
            .child(
                TextArea::new(&s.qd_cookie_edit)
                    .label("起点 Cookie")
                    .placeholder("粘贴起点 Cookie")
                    .width(None)
                    .rows(7)
                    .max_height(160.0)
                    .wrap_anywhere()
                    .scroll_bar(true)
                    .on_edit(|s: &mut AppState| &mut s.qd_cookie_edit)
                    .build(k)
                    .w_full(),
            ),
        QidianLoginMode::App => col()
            .grow(1.0)
            .min_w(0.0)
            .gap(10.0)
            .child(
                row()
                    .w_full()
                    .center_y()
                    .justify_between()
                    .gap(8.0)
                    .child(
                        text("粘贴起点 App 抓包整理的认证 JSON（保存至 config/qidian_app_auth.json）：")
                            .font(k.ty.text_small)
                            .color(k.c.text_muted)
                            .wrap()
                            .grow(1.0)
                            .min_w(0.0),
                    )
                    .child(
                        Button::new("智能解析填充")
                            .variant(ButtonVariant::Neutral)
                            .on_press(|s: &mut AppState| {
                                s.qd_login_open = false;
                                s.open_login_config(Some(
                                    crate::ui::login_config::LoginConfigPlatform::QidianApp,
                                ));
                            })
                            .build(k),
                    ),
            )
            .child(
                TextArea::new(&s.qd_auth_edit)
                    .label("起点 App 认证 JSON")
                    .placeholder("{\"Cookie\":\"...\",\"YWGuid\":\"...\",\"QIMEI36\":\"...\",\"User-Agent\":\"...\"}")
                    .width(None)
                    .rows(6)
                    .max_height(150.0)
                    .wrap_anywhere()
                    .scroll_bar(true)
                    .on_edit(|s: &mut AppState| &mut s.qd_auth_edit)
                    .build(k)
                    .w_full(),
            )
            .child(
                text(&s.qd_login_status)
                    .font(k.ty.text_small)
                    .color(k.c.text_muted)
                    .wrap()
                    .w_full(),
            ),
    };

    let body = col()
        .w_full()
        .px(20.0)
        .pb(20.0)
        .gap(16.0)
        .child(
            row()
                .w_full()
                .gap(16.0)
                .child(modes)
                .child(el().w(1.0).h(140.0).fill(k.c.border_base))
                .child(detail),
        )
        .child(
            row()
                .w_full()
                .justify_end()
                .gap(8.0)
                .child(
                    Button::new("取消")
                        .variant(ButtonVariant::Outline)
                        .on_press(|s: &mut AppState| s.qd_login_open = false)
                        .build(k),
                )
                .child(
                    Button::new(if s.qd_login_mode == QidianLoginMode::WebQr {
                        "完成"
                    } else {
                        "应用 Cookie"
                    })
                    .variant(ButtonVariant::Contrast)
                    .on_press(|s: &mut AppState| {
                        if s.qd_login_mode == QidianLoginMode::Cookie {
                            s.qd_apply_cookie();
                        } else {
                            s.qd_login_open = false;
                        }
                    })
                    .build(k),
                ),
        );

    Dialog::new("qd-login", "起点登录")
        .open(s.qd_login_open)
        .width(640.0)
        .fit()
        .on_close(|s: &mut AppState| s.qd_login_open = false)
        .child(body)
        .build(k, layer);
}
