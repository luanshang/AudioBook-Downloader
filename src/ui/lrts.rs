//! 懒人听书液态玻璃页面与登录弹窗。

use crate::ui::glass::{GlassTheme, glass_badge, glass_card, glass_pill, glass_row};
use crate::ui::state::{AppState, LrtsLoginMode, OpenSelect};
use crate::ui::{
    album_cover_thumb, fmt_duration, player_bar, scrollable_box, scrollable_box_xy,
    track_table_header,
};
use rune::{Color, Cursor, El, TextStyle, Tx, col, el, row, text};
use rune_kit::{
    Button, ButtonVariant, Checkbox, ControlSize, Dialog, Kit, RadioItem, Select,
    SelectAppearance, Spinner, TextArea, TextInput,
};

const LRTS_QUALITIES: [&str; 3] = [
    "标准（约 1.6 MB）",
    "高清（约 6.2 MB）",
    "极致（约 9.0 MB）",
];

pub fn view(s: &AppState, k: &Kit, g: &GlassTheme, layer: &mut Vec<El>) -> El {
    let mode_label = match s.config.lrts_mode.as_str() {
        "wechat" => "微信模式",
        "web" => "网页模式",
        _ => "App 模式",
    };

    // 顶部玻璃工具条
    let q_idx = (s.lrts_quality.clamp(1, 3) - 1) as usize;
    let fit_w = |lbl: &str| -> f32 {
        let tw: f32 = lbl
            .chars()
            .map(|c| if c.is_ascii() { 7.4 } else { 13.4 })
            .sum();
        (tw + 52.0).max(152.0)
    };
    let trigger_w = fit_w(LRTS_QUALITIES[q_idx]);
    let menu_w = LRTS_QUALITIES
        .iter()
        .map(|l| fit_w(l))
        .fold(trigger_w, f32::max);
    let quality_select = Select::new("lrts-quality", &LRTS_QUALITIES)
        .label("音质选择")
        .appearance(SelectAppearance::Field)
        .width(trigger_w)
        .menu_width(menu_w)
        .current(Some(LRTS_QUALITIES[q_idx]))
        .open(s.open_select == Some(OpenSelect::LrtsQuality))
        .on_toggle(|s: &mut AppState| {
            s.open_select = if s.open_select == Some(OpenSelect::LrtsQuality) {
                None
            } else {
                Some(OpenSelect::LrtsQuality)
            };
        })
        .on_close(|s: &mut AppState| s.open_select = None)
        .on_choose(|s: &mut AppState, val: &str, _: &mut Tx| {
            if let Some(pos) = LRTS_QUALITIES.iter().position(|&x| x == val) {
                s.lrts_quality = (pos + 1) as i32;
            }
            s.open_select = None;
        })
        .build(k, layer);

    let toolbar_card = glass_card(g)
        .key("lrts-toolbar")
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
                    text("懒人听书")
                        .font(TextStyle::new(16.0, 600.0))
                        .color(g.text_primary),
                )
                .child(glass_badge(g, mode_label, Some(g.accent)))
                .child(
                    glass_pill(g, false)
                        .key("lrts-login-btn")
                        .h(30.0)
                        .px(12.0)
                        .on_press(|s: &mut AppState| s.lrts_login_open = true)
                        .child(text("用户登录").font(TextStyle::new(12.0, 500.0)).color(g.text_primary)),
                )
                .child(
                    glass_pill(g, false)
                        .key("lrts-open-dir")
                        .h(30.0)
                        .px(12.0)
                        .on_press_tx(|s: &mut AppState, tx: &mut Tx| {
                            let title = s.lrts_album_title.clone();
                            s.open_download_dir(&title, tx);
                        })
                        .child(text("打开下载目录").font(TextStyle::new(12.0, 500.0)).color(g.text_primary)),
                )
                .child(el().grow(1.0))
                .child(quality_select)
                .child(
                    TextInput::new(&s.lrts_range_start)
                        .label("起始集")
                        .placeholder("起始集")
                        .width(Some(64.0))
                        .on_edit(|s: &mut AppState| &mut s.lrts_range_start)
                        .build(k)
                        .key("lrts-range-start"),
                )
                .child(text("-").font(k.ty.ui).color(g.text_muted))
                .child(
                    TextInput::new(&s.lrts_range_end)
                        .label("结束集")
                        .placeholder("结束集")
                        .width(Some(64.0))
                        .on_edit(|s: &mut AppState| &mut s.lrts_range_end)
                        .build(k)
                        .key("lrts-range-end"),
                )
                .child(
                    glass_pill(g, false)
                        .key("lrts-download-range")
                        .h(30.0)
                        .px(12.0)
                        .on_press(|s: &mut AppState| s.lrts_download_range())
                        .child(text("分区下载").font(TextStyle::new(12.0, 500.0)).color(g.text_primary)),
                )
                .child(
                    glass_pill(g, true)
                        .key("lrts-download-all")
                        .h(30.0)
                        .px(12.0)
                        .on_press(|s: &mut AppState| s.lrts_open_download_all_dialog())
                        .child(text("全部下载").font(TextStyle::new(12.0, 600.0)).color(g.accent_contrast)),
                ),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    TextInput::new(&s.lrts_search_input)
                        .label("搜索关键字")
                        .placeholder("输入书名、演播者或关键词搜索懒人听书...")
                        .width(None)
                        .on_edit(|s: &mut AppState| &mut s.lrts_search_input)
                        .on_submit(|s: &mut AppState, _| s.lrts_do_search(false))
                        .build(k)
                        .grow(1.0)
                        .key("lrts-search-input"),
                )
                .child(
                    glass_pill(g, true)
                        .key("lrts-search-btn")
                        .h(32.0)
                        .px(16.0)
                        .on_press(|s: &mut AppState| s.lrts_do_search(false))
                        .child(text("搜索（缓存）").font(TextStyle::new(12.5, 600.0)).color(g.accent_contrast)),
                )
                .child(
                    glass_pill(g, false)
                        .key("lrts-refresh-btn")
                        .h(32.0)
                        .px(14.0)
                        .on_press(|s: &mut AppState| s.lrts_do_search(true))
                        .child(text("重新搜索").font(TextStyle::new(12.5, 500.0)).color(g.text_primary)),
                ),
        );

    // 左侧：搜索结果列表（内嵌液态玻璃行）
    let mut results_col = col().w_full().gap(6.0);
    if s.lrts_results.is_empty() {
        results_col = results_col.child(
            glass_row(g, false)
                .padding(12.0)
                .child(
                    text("输入关键词搜索有声书或主播")
                        .font(TextStyle::new(12.5, 400.0))
                        .color(g.text_muted),
                ),
        );
    } else {
        for (idx, item) in s.lrts_results.iter().enumerate() {
            let selected = s.lrts_selected_result == Some(idx);
            let tag = if item.is_anchor { "主播" } else { "专辑" };
            let row_el = glass_row(g, selected)
                .key(format!("lrts-res-{idx}"))
                .px(10.0)
                .py(7.0)
                .gap(10.0)
                .center_y()
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| s.lrts_select_book(idx))
                .child(album_cover_thumb(s, g, "lrts", &item.book_id, 36.0, 48.0))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(3.0)
                        .child(
                            row()
                                .w_full()
                                .center_y()
                                .gap(6.0)
                                .child(
                                    text(&item.title)
                                        .font(TextStyle::new(13.0, 500.0))
                                        .color(g.text_primary)
                                        .wrap()
                                        .grow(1.0)
                                        .min_w(0.0),
                                )
                                .child(glass_badge(g, tag, if selected { Some(g.accent) } else { None })),
                        )
                        .child(
                            text(&item.subtitle)
                                .font(TextStyle::new(11.0, 400.0))
                                .color(g.text_muted)
                                .wrap()
                                .w_full(),
                        ),
                );
            results_col = results_col.child(row_el);
        }
    }

    let left_panel = glass_card(g)
        .key("lrts-results-panel")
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
                .child(if s.lrts_searching {
                    Spinner::new().size(14.0).build(k)
                } else {
                    el()
                })
                .child(el().grow(1.0))
                .child(if s.lrts_results.is_empty() {
                    el()
                } else {
                    glass_badge(g, &format!("{} 条", s.lrts_results.len()), None)
                }),
        )
        .child(scrollable_box("lrts-results-scroll", k, results_col));

    // 右侧：曲目列表（每页 50 集，支持表头序号/时长点击排序、拖拽调列宽 + Shift+滚轮横移）
    let page_range = s.lrts_page_range();
    let sorted_indices = s.lrts_sorted_indices();
    let total_pages = s.lrts_total_pages();
    let title_w = s.track_title_col_w;
    let dur_w = s.track_dur_col_w;
    // 总表宽 = 内边距(20) + 复选框(18) + 序号(44) + 标题(title_w) + 时长(dur_w) + 状态(60) + 4*间距(32)
    let table_w = 20.0 + 18.0 + 44.0 + title_w + dur_w + 60.0 + 32.0;

    let mut tracks_col = col()
        .w(table_w)
        .gap(5.0)
        .child(track_table_header(
            s,
            k,
            g,
            layer,
            crate::worker::Platform::Lrts,
            "lrts",
            "标题",
            title_w,
            dur_w,
            s.lrts_sort,
            true,
            true,
            table_w,
        ));

    if s.lrts_tracks.is_empty() {
        tracks_col = tracks_col.child(
            glass_row(g, false)
                .w(table_w)
                .padding(12.0)
                .child(
                    text("点击左侧专辑加载曲目列表")
                        .font(TextStyle::new(12.5, 400.0))
                        .color(g.text_muted),
                ),
        );
    } else {
        for &idx in &sorted_indices[page_range] {
            let t = &s.lrts_tracks[idx];
            let selected = s.lrts_current_track == Some(idx);
            let status_color = match t.status.as_str() {
                "无权限" => Some(g.danger),
                "下载中" => Some(g.warning),
                "已完成" => Some(g.success),
                _ => None,
            };
            let track_row = glass_row(g, selected)
                .key(format!("lrts-track-{idx}"))
                .w(table_w)
                .h(40.0)
                .px(10.0)
                .gap(8.0)
                .center_y()
                .child(
                    Checkbox::new(t.checked)
                        .on_toggle(move |s: &mut AppState| {
                            if let Some(tr) = s.lrts_tracks.get_mut(idx) {
                                tr.checked = !tr.checked;
                            }
                        })
                        .build(k)
                        .key(format!("lrts-chk-{idx}")),
                )
                .child(
                    row()
                        .grow(1.0)
                        .min_w(0.0)
                        .h_full()
                        .center_y()
                        .gap(8.0)
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut AppState| s.lrts_play_track(idx))
                        .child(
                            text(format!("{:03}", idx + 1))
                                .font(TextStyle::new(11.5, 500.0).features("'tnum' 1"))
                                .color(g.text_muted)
                                .w(44.0),
                        )
                        .child(
                            text(&t.title)
                                .font(TextStyle::new(13.0, if selected { 600.0 } else { 400.0 }))
                                .color(g.text_primary)
                                .w(title_w)
                                .truncate(),
                        )
                        .child(
                            text(fmt_duration(t.duration_sec))
                                .font(TextStyle::new(11.5, 400.0).features("'tnum' 1"))
                                .color(g.text_muted)
                                .w(dur_w),
                        )
                        .child(
                            row()
                                .w(60.0)
                                .center_y()
                                .child(if t.status.is_empty() {
                                    el()
                                } else {
                                    glass_badge(g, &t.status, status_color)
                                }),
                        ),
                );
            tracks_col = tracks_col.child(track_row);
        }
    }

    let page_options: Vec<String> = (1..=total_pages).map(|i| i.to_string()).collect();
    let cur_page_str = s.lrts_page.to_string();
    let page_select = Select::new("lrts-page-select", &page_options)
        .label("页码选择")
        .appearance(SelectAppearance::Field)
        .width(68.0)
        .current(Some(cur_page_str.as_str()))
        .open(s.open_select == Some(OpenSelect::LrtsPage))
        .on_toggle(|s: &mut AppState| {
            s.open_select = if s.open_select == Some(OpenSelect::LrtsPage) {
                None
            } else {
                Some(OpenSelect::LrtsPage)
            };
        })
        .on_close(|s: &mut AppState| s.open_select = None)
        .on_choose(|s: &mut AppState, val: &str, _: &mut Tx| {
            if let Ok(p) = val.parse::<usize>() {
                s.lrts_page = p.clamp(1, s.lrts_total_pages());
            }
            s.open_select = None;
        })
        .build(k, layer);

    let right_panel = glass_card(g)
        .key("lrts-tracks-panel")
        .grow(2.0)
        .min_w(0.0)
        .h_full()
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    text(if s.lrts_album_title.is_empty() {
                        "节目列表".to_string()
                    } else {
                        format!("节目列表 — {}", s.lrts_album_title)
                    })
                    .font(TextStyle::new(14.0, 600.0))
                    .color(g.text_primary)
                    .grow(1.0)
                    .min_w(0.0)
                    .truncate(),
                )
                .child(if s.lrts_loading_album {
                    Spinner::new().size(14.0).build(k)
                } else {
                    el()
                })
                .child(if s.lrts_tracks.is_empty() {
                    el()
                } else {
                    glass_badge(g, &format!("共 {} 集", s.lrts_tracks.len()), Some(g.accent))
                })
                .child(if s.lrts_album_id.is_empty() {
                    el()
                } else {
                    let in_shelf = s.is_in_bookshelf("lrts", &s.lrts_album_id);
                    glass_pill(g, in_shelf)
                        .key("lrts-toggle-bookshelf")
                        .h(26.0)
                        .px(11.0)
                        .on_press(|s: &mut AppState| {
                            let id = s.lrts_album_id.clone();
                            let title = if !s.lrts_album_title.trim().is_empty() {
                                s.lrts_album_title.clone()
                            } else if let Some(found) =
                                s.lrts_results.iter().find(|r| r.book_id == id)
                            {
                                found.title.clone()
                            } else {
                                id.clone()
                            };
                            let cover = if !s.lrts_album_cover.trim().is_empty() {
                                s.lrts_album_cover.clone()
                            } else {
                                s.lrts_results
                                    .iter()
                                    .find(|r| r.book_id == id)
                                    .map(|r| r.cover.clone())
                                    .unwrap_or_default()
                            };
                            let sub = format!("共 {} 集", s.lrts_tracks.len());
                            s.toggle_bookshelf("lrts", id, title, sub, cover);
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
                .child(if (s.track_title_col_w - 440.0).abs() > 1.0 || (s.track_dur_col_w - 72.0).abs() > 1.0 {
                    glass_pill(g, false)
                        .key("lrts-reset-cols")
                        .h(22.0)
                        .px(8.0)
                        .on_press(|s: &mut AppState| s.reset_track_col_widths())
                        .child(text("重置列宽").font(TextStyle::new(10.5, 500.0)).color(g.text_secondary))
                } else {
                    el()
                }),
        )
        .child(scrollable_box_xy("lrts-tracks-scroll", k, tracks_col))
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    Button::new("上一页")
                        .variant(ButtonVariant::Outline)
                        .control_size(ControlSize::Regular)
                        .disabled(s.lrts_page <= 1)
                        .on_press(|s: &mut AppState| {
                            if s.lrts_page > 1 {
                                s.lrts_page -= 1;
                            }
                        })
                        .build(k)
                        .key("lrts-prev-page"),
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
                        .disabled(s.lrts_page >= total_pages)
                        .on_press(|s: &mut AppState| {
                            if s.lrts_page < s.lrts_total_pages() {
                                s.lrts_page += 1;
                            }
                        })
                        .build(k)
                        .key("lrts-next-page"),
                )
                .child(el().grow(1.0))
                .child(
                    glass_pill(g, true)
                        .key("lrts-download-selected")
                        .h(30.0)
                        .px(14.0)
                        .on_press(|s: &mut AppState| s.lrts_download_selected())
                        .child(text("下载选中").font(TextStyle::new(12.0, 600.0)).color(g.accent_contrast)),
                )
                .child(
                    glass_pill(g, false)
                        .key("lrts-update-episodes")
                        .h(30.0)
                        .px(12.0)
                        .on_press(|s: &mut AppState| {
                            if !s.lrts_loading_album {
                                s.lrts_update_episodes();
                            }
                        })
                        .child(
                            text(if s.lrts_loading_album { "更新中..." } else { "更新集数" })
                                .font(TextStyle::new(12.0, 500.0))
                                .color(g.text_primary),
                        ),
                )
                .child(
                    glass_pill(g, false)
                        .key("lrts-refetch-all")
                        .h(30.0)
                        .px(12.0)
                        .on_press(|s: &mut AppState| {
                            if !s.lrts_loading_album {
                                s.lrts_refetch_all();
                            }
                        })
                        .child(
                            text(if s.lrts_loading_album { "获取中..." } else { "重新获取" })
                                .font(TextStyle::new(12.0, 500.0))
                                .color(g.text_primary),
                        ),
                ),
        );

    build_login_dialog(s, k, layer);
    build_download_all_dialog(s, k, g, layer);

    let bar = player_bar(
        s,
        k,
        g,
        &s.lrts_status,
        |s| s.lrts_play_relative(-1),
        |s| {
            if s.player.is_playing {
                s.player.toggle();
            } else if let Some(idx) = s.lrts_current_track {
                if s.player.platform == Some(crate::worker::Platform::Lrts)
                    && s.player.track_index == Some(idx)
                {
                    s.player.toggle();
                } else {
                    s.lrts_play_track(idx);
                }
            } else if !s.lrts_tracks.is_empty() {
                s.lrts_play_track(0);
            } else {
                s.lrts_status = "请先选择曲目".into();
            }
        },
        |s| s.lrts_play_relative(1),
    );

    col()
        .key("page-lrts")
        .w_full()
        .h_full()
        .min_h(0.0)
        .gap(12.0)
        .child(toolbar_card)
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
    let mode_list = col()
        .w(150.0)
        .gap(10.0)
        .child(
            RadioItem::new("微信小程序", s.lrts_login_mode == LrtsLoginMode::Wechat)
                .on_select(|s: &mut AppState| {
                    s.lrts_login_mode = LrtsLoginMode::Wechat;
                    s.config.lrts_mode = "wechat".into();
                })
                .build(k),
        )
        .child(
            RadioItem::new("移动端 App", s.lrts_login_mode == LrtsLoginMode::App)
                .on_select(|s: &mut AppState| {
                    s.lrts_login_mode = LrtsLoginMode::App;
                    s.config.lrts_mode = "app".into();
                })
                .build(k),
        );

    let detail = match s.lrts_login_mode {
        LrtsLoginMode::App => col()
            .grow(1.0)
            .min_w(0.0)
            .gap(8.0)
            .child(
                text("粘贴抓包导出的 App 认证 JSON（自动同步 config/lrts_app_auth.json）：")
                    .font(k.ty.text_small)
                    .color(k.c.text_muted)
                    .wrap()
                    .w_full(),
            )
            .child(
                TextArea::new(&s.lrts_auth_edit)
                    .label("App 认证 JSON")
                    .placeholder("{\"token\": \"...\", \"sc\": \"...\", ...}")
                    .width(None)
                    .rows(8)
                    .max_height(180.0)
                    .wrap_anywhere()
                    .scroll_bar(true)
                    .on_edit(|s: &mut AppState| &mut s.lrts_auth_edit)
                    .build(k)
                    .w_full(),
            ),
        LrtsLoginMode::Wechat => col()
            .grow(1.0)
            .min_w(0.0)
            .gap(8.0)
            .child(
                row().gap(8.0).child(
                    Button::new("在浏览器打开 H5 登录")
                        .variant(ButtonVariant::Neutral)
                        .on_press_tx(|_: &mut AppState, tx: &mut Tx| {
                            let _ = tx.open_url("https://m.lrts.me/login?redirectUrl=%2Fuser");
                        })
                        .build(k),
                ),
            )
            .child(
                text("完成登录后复制 m.lrts.me 的 Cookie 粘贴到下方：")
                    .font(k.ty.text_small)
                    .color(k.c.text_muted)
                    .wrap()
                    .w_full(),
            )
            .child(
                TextArea::new(&s.lrts_wechat_cookie_edit)
                    .label("微信小程序 Cookie")
                    .placeholder("粘贴从微信懒人听书小程序请求中获取的 Cookie")
                    .width(None)
                    .rows(5)
                    .max_height(130.0)
                    .wrap_anywhere()
                    .scroll_bar(true)
                    .on_edit(|s: &mut AppState| &mut s.lrts_wechat_cookie_edit)
                    .build(k)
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
                .child(mode_list)
                .child(el().w(1.0).h(150.0).fill(k.c.border_base))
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
                        .on_press(|s: &mut AppState| s.lrts_login_open = false)
                        .build(k),
                )
                .child(
                    Button::new("应用")
                        .variant(ButtonVariant::Contrast)
                        .on_press(|s: &mut AppState| s.lrts_apply_login())
                        .build(k),
                ),
        );

    Dialog::new("lrts-login", "懒人听书登录配置")
        .open(s.lrts_login_open)
        .width(680.0)
        .fit()
        .on_close(|s: &mut AppState| s.lrts_login_open = false)
        .child(body)
        .build(k, layer);
}

fn build_download_all_dialog(s: &AppState, k: &Kit, g: &GlassTheme, layer: &mut Vec<El>) {
    let downgrade_note = if s.config.lrts_auto_downgrade {
        "当前已开启「懒人听书音质自动降级」：若所选音质返回加密音频，将自动降级获取普通音质。"
    } else {
        "当前已关闭「懒人听书音质自动降级」：若所选音质为加密格式将按原样保留（可在设置中修改）。"
    };

    let body = col()
        .w_full()
        .px(20.0)
        .pb(20.0)
        .gap(14.0)
        .child(
            text(format!(
                "即将下载当前专辑全部 {} 集，请确认默认下载音质：",
                s.lrts_tracks.len()
            ))
            .font(TextStyle::new(13.0, 500.0))
            .color(g.text_primary)
            .wrap()
            .w_full(),
        )
        .child(
            col()
                .w_full()
                .gap(8.0)
                .children(LRTS_QUALITIES.iter().enumerate().map(|(i, label)| {
                    let q = (i + 1) as i32;
                    RadioItem::new(*label, s.lrts_download_all_quality == q)
                        .on_select(move |s: &mut AppState| s.lrts_download_all_quality = q)
                        .build(k)
                })),
        )
        .child(
            text(downgrade_note)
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
                    Button::new("取消")
                        .variant(ButtonVariant::Outline)
                        .on_press(|s: &mut AppState| s.lrts_download_all_open = false)
                        .build(k),
                )
                .child(
                    Button::new("开始全部下载")
                        .variant(ButtonVariant::Contrast)
                        .on_press(|s: &mut AppState| {
                            s.lrts_quality = s.lrts_download_all_quality.clamp(1, 3);
                            s.lrts_download_all_open = false;
                            s.lrts_download_all();
                        })
                        .build(k),
                ),
        );

    Dialog::new("lrts-download-all-dialog", "全部下载 — 选择默认音质")
        .open(s.lrts_download_all_open)
        .width(420.0)
        .fit()
        .on_close(|s: &mut AppState| s.lrts_download_all_open = false)
        .child(body)
        .build(k, layer);
}
