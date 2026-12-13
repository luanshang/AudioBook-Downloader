//! 喜马拉雅液态玻璃页面：专辑解析、试听、批量下载、Cookie/扫码登录。

use crate::core::ximalaya_api::XimalayaThirdParty;
use crate::ui::glass::{GlassTheme, glass_badge, glass_card, glass_modal_panel, glass_pill, glass_row};
use crate::ui::state::{AppState, OpenSelect, XimalayaLoginTab};
use crate::ui::{
    album_cover_thumb, fmt_duration, player_bar, scrollable_box, scrollable_box_xy,
    track_table_header,
};
use rune::{Color, Cursor, El, TextStyle, Tx, col, el, row, text};
use rune_kit::{
    Button, ButtonVariant, Checkbox, ControlSize, Dialog, Kit, RadioItem, Select,
    SelectAppearance, Spinner, TextArea, TextInput,
};

const XM_QUALITIES: [&str; 4] = [
    "标准音质（每条声音约1-5M）",
    "高清音质（每条声音约2-10M）",
    "超高音质（每条约4-20M）【VIP专享】",
    "无损音质（每条约5-25M）【VIP专享】",
];

fn fit_select_width(label: &str) -> f32 {
    let text_w: f32 = label
        .chars()
        .map(|c| if c.is_ascii() { 7.4 } else { 13.4 })
        .sum();
    (text_w + 52.0).max(140.0)
}

pub fn view(s: &AppState, k: &Kit, g: &GlassTheme, layer: &mut Vec<El>) -> El {
    let q_idx = (s.xm_quality.clamp(1, 4) - 1) as usize;
    let trigger_w = fit_select_width(XM_QUALITIES[q_idx]);
    let menu_w = XM_QUALITIES
        .iter()
        .map(|l| fit_select_width(l))
        .fold(trigger_w, f32::max);
    let quality_select = Select::new("xm-quality", &XM_QUALITIES)
        .label("音质选择")
        .appearance(SelectAppearance::Field)
        .width(trigger_w)
        .menu_width(menu_w)
        .current(Some(XM_QUALITIES[q_idx]))
        .open(s.open_select == Some(OpenSelect::XimalayaQuality))
        .on_toggle(|s: &mut AppState| {
            s.open_select = if s.open_select == Some(OpenSelect::XimalayaQuality) {
                None
            } else {
                Some(OpenSelect::XimalayaQuality)
            };
        })
        .on_close(|s: &mut AppState| s.open_select = None)
        .on_choose(|s: &mut AppState, val: &str, _: &mut Tx| {
            if let Some(pos) = XM_QUALITIES.iter().position(|&x| x == val) {
                s.xm_quality = (pos + 1) as i32;
            }
            s.open_select = None;
        })
        .build(k, layer);

    let mode_label = if !s.xm_user_name.is_empty() {
        if s.config.ximalaya_mode == "pc_client" {
            format!("PC · {}", s.xm_user_name)
        } else {
            s.xm_user_name.clone()
        }
    } else if !s.config.ximalaya_cookie.is_empty() {
        if s.config.ximalaya_mode == "pc_client" {
            "PC 模式".to_string()
        } else {
            "网页模式".to_string()
        }
    } else {
        "免登录".to_string()
    };

    let toolbar = glass_card(g)
        .key("xm-toolbar")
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
                    text("喜马拉雅")
                        .font(TextStyle::new(16.0, 600.0))
                        .color(g.text_primary),
                )
                .child(glass_badge(
                    g,
                    &mode_label,
                    if !s.config.ximalaya_cookie.is_empty() {
                        Some(g.accent)
                    } else {
                        None
                    },
                ))
                .child(
                    glass_pill(g, false)
                        .key("xm-login-btn")
                        .h(30.0)
                        .px(12.0)
                        .on_press(|s: &mut AppState| s.xm_open_login())
                        .child(text("用户登录").font(TextStyle::new(12.0, 500.0)).color(g.text_primary)),
                )
                .child(
                    glass_pill(g, false)
                        .key("xm-open-dir")
                        .h(30.0)
                        .px(12.0)
                        .on_press_tx(|s: &mut AppState, tx: &mut Tx| {
                            let title = s.xm_album_title.clone();
                            s.open_download_dir(&title, tx);
                        })
                        .child(text("打开下载目录").font(TextStyle::new(12.0, 500.0)).color(g.text_primary)),
                )
                .child(el().grow(1.0))
                .child(quality_select)
                .child(
                    TextInput::new(&s.xm_range_start)
                        .label("起始集")
                        .placeholder("起始集")
                        .width(Some(64.0))
                        .on_edit(|s: &mut AppState| &mut s.xm_range_start)
                        .build(k)
                        .key("xm-range-start"),
                )
                .child(text("-").font(k.ty.ui).color(g.text_muted))
                .child(
                    TextInput::new(&s.xm_range_end)
                        .label("结束集")
                        .placeholder("结束集")
                        .width(Some(64.0))
                        .on_edit(|s: &mut AppState| &mut s.xm_range_end)
                        .build(k)
                        .key("xm-range-end"),
                )
                .child(
                    glass_pill(g, false)
                        .key("xm-download-range")
                        .h(30.0)
                        .px(12.0)
                        .on_press(|s: &mut AppState| s.xm_download_range())
                        .child(text("分区下载").font(TextStyle::new(12.0, 500.0)).color(g.text_primary)),
                )
                .child(
                    glass_pill(g, true)
                        .key("xm-download-all")
                        .h(30.0)
                        .px(12.0)
                        .on_press(|s: &mut AppState| s.xm_open_download_all_dialog())
                        .child(text("全部下载").font(TextStyle::new(12.0, 600.0)).color(g.accent_contrast)),
                ),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    TextInput::new(&s.xm_url_input)
                        .label("喜马拉雅关键词 / 专辑网址 / ID")
                        .placeholder("输入书名/关键词免登录搜索专辑，或粘贴喜马拉雅专辑网址 / ID")
                        .width(None)
                        .on_edit(|s: &mut AppState| &mut s.xm_url_input)
                        .on_submit(|s: &mut AppState, _| s.xm_do_parse(false))
                        .build(k)
                        .grow(1.0)
                        .key("xm-url-input"),
                )
                .child(
                    glass_pill(g, false)
                        .key("xm-guest-search-btn")
                        .h(32.0)
                        .px(14.0)
                        .on_press(|s: &mut AppState| s.xm_do_guest_search())
                        .child(text("免登录搜索").font(TextStyle::new(12.5, 500.0)).color(g.text_primary)),
                )
                .child(
                    glass_pill(g, true)
                        .key("xm-parse-btn")
                        .h(32.0)
                        .px(16.0)
                        .on_press(|s: &mut AppState| s.xm_do_parse(false))
                        .child(text("搜索 / 解析").font(TextStyle::new(12.5, 600.0)).color(g.accent_contrast)),
                )
                .child(
                    glass_pill(g, false)
                        .key("xm-refresh-btn")
                        .h(32.0)
                        .px(14.0)
                        .on_press(|s: &mut AppState| s.xm_do_parse(true))
                        .child(text("重新搜索").font(TextStyle::new(12.5, 500.0)).color(g.text_primary)),
                ),
        );

    let mut xm_results_col = col().w_full().gap(6.0);
    if s.xm_results.is_empty() {
        xm_results_col = xm_results_col.child(
            glass_row(g, false)
                .padding(12.0)
                .child(
                    text("输入关键词可直接免登录搜索喜马拉雅专辑，或粘贴专辑网址 / ID 解析")
                        .font(TextStyle::new(12.0, 400.0))
                        .color(g.text_muted)
                        .wrap()
                        .w_full(),
                ),
        );
    } else {
        for (idx, item) in s.xm_results.iter().enumerate() {
            let selected = s.xm_selected_result == Some(idx);
            let badge_txt = if item.is_paid { "VIP" } else { "免费" };
            let sub = format!(
                "{} · {} 集",
                if item.anchor.is_empty() { "喜马拉雅主播" } else { &item.anchor },
                item.tracks_count
            );
            xm_results_col = xm_results_col.child(
                glass_row(g, selected)
                    .key(format!("xm-res-{idx}"))
                    .px(10.0)
                    .py(7.0)
                    .gap(10.0)
                    .center_y()
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| s.xm_select_album(idx))
                    .child(album_cover_thumb(s, g, "ximalaya", &item.album_id, 36.0, 48.0))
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
                                    .child(glass_badge(
                                        g,
                                        badge_txt,
                                        if item.is_paid { Some(g.warning) } else { Some(g.accent) },
                                    )),
                            )
                            .child(
                                text(sub)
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
        .key("xm-album-panel")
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
                .child(if s.xm_searching {
                    Spinner::new().size(14.0).build(k)
                } else {
                    el()
                })
                .child(el().grow(1.0))
                .child(if s.xm_results.is_empty() {
                    el()
                } else {
                    glass_badge(g, &format!("{} 条", s.xm_results.len()), None)
                }),
        )
        .child(scrollable_box("xm-results-scroll", k, xm_results_col));

    let page_range = s.xm_page_range();
    let total_pages = s.xm_total_pages();
    let sorted_indices = s.xm_sorted_indices();
    let title_w = s.track_title_col_w;
    let dur_w = s.track_dur_col_w;
    let table_w = 20.0 + 18.0 + 44.0 + title_w + dur_w + 60.0 + 32.0;

    let mut tracks_col = col()
        .w(table_w)
        .gap(5.0)
        .child(track_table_header(
            s,
            k,
            g,
            layer,
            crate::worker::Platform::Ximalaya,
            "xm",
            "标题",
            title_w,
            dur_w,
            s.xm_sort,
            true,
            true,
            table_w,
        ));

    if s.xm_tracks.is_empty() {
        tracks_col = tracks_col.child(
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
            let t = &s.xm_tracks[idx];
            let selected = s.xm_current_track == Some(idx);
            let status_color = match t.status.as_str() {
                "失败" => Some(g.danger),
                "下载中" => Some(g.warning),
                "已完成" => Some(g.success),
                _ => None,
            };
            tracks_col = tracks_col.child(
                glass_row(g, selected)
                    .key(format!("xm-track-{idx}"))
                    .w(table_w)
                    .h(40.0)
                    .px(10.0)
                    .gap(8.0)
                    .center_y()
                    .child(
                        Checkbox::new(t.checked)
                            .on_toggle(move |s: &mut AppState| {
                                if let Some(tr) = s.xm_tracks.get_mut(idx) {
                                    tr.checked = !tr.checked;
                                }
                            })
                            .build(k),
                    )
                    .child(
                        row()
                            .grow(1.0)
                            .min_w(0.0)
                            .h_full()
                            .center_y()
                            .gap(8.0)
                            .cursor(Cursor::Pointer)
                            .on_press(move |s: &mut AppState| s.xm_play_track(idx))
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
                    ),
            );
        }
    }

    let page_options: Vec<String> = (1..=total_pages).map(|i| i.to_string()).collect();
    let cur_page_str = s.xm_page.to_string();
    let page_select = Select::new("xm-page-select", &page_options)
        .label("页码选择")
        .appearance(SelectAppearance::Field)
        .width(68.0)
        .current(Some(cur_page_str.as_str()))
        .open(s.open_select == Some(OpenSelect::XimalayaPage))
        .on_toggle(|s: &mut AppState| {
            s.open_select = if s.open_select == Some(OpenSelect::XimalayaPage) {
                None
            } else {
                Some(OpenSelect::XimalayaPage)
            };
        })
        .on_close(|s: &mut AppState| s.open_select = None)
        .on_choose(|s: &mut AppState, val: &str, _: &mut Tx| {
            if let Ok(p) = val.parse::<usize>() {
                s.xm_page = p.clamp(1, s.xm_total_pages());
            }
            s.open_select = None;
        })
        .build(k, layer);

    let right_panel = glass_card(g)
        .key("xm-tracks-panel")
        .grow(2.0)
        .min_w(0.0)
        .h_full()
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    text(if s.xm_album_title.is_empty() {
                        "节目列表".to_string()
                    } else {
                        format!("节目列表 — {}", s.xm_album_title)
                    })
                    .font(TextStyle::new(14.0, 600.0))
                    .color(g.text_primary)
                    .grow(1.0)
                    .min_w(0.0)
                    .truncate(),
                )
                .child(if s.xm_loading {
                    Spinner::new().size(14.0).build(k)
                } else {
                    el()
                })
                .child(if s.xm_tracks.is_empty() {
                    el()
                } else {
                    glass_badge(g, &format!("共 {} 集", s.xm_tracks.len()), Some(g.accent))
                })
                .child(if s.xm_album_id.is_empty() {
                    el()
                } else {
                    let in_shelf = s.is_in_bookshelf("ximalaya", &s.xm_album_id);
                    glass_pill(g, in_shelf)
                        .key("xm-toggle-bookshelf")
                        .h(26.0)
                        .px(11.0)
                        .on_press(|s: &mut AppState| {
                            let id = s.xm_album_id.clone();
                            let title = s.xm_album_title.clone();
                            let sub = format!("共 {} 集", s.xm_tracks.len());
                            let cover = s.xm_album_cover.clone();
                            s.toggle_bookshelf("ximalaya", id, title, sub, cover);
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
                            .key("xm-reset-cols")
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
        .child(scrollable_box_xy("xm-tracks-scroll", k, tracks_col))
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    Button::new("上一页")
                        .variant(ButtonVariant::Outline)
                        .control_size(ControlSize::Regular)
                        .disabled(s.xm_page <= 1)
                        .on_press(|s: &mut AppState| {
                            if s.xm_page > 1 {
                                s.xm_page -= 1;
                            }
                        })
                        .build(k)
                        .key("xm-prev-page"),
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
                        .disabled(s.xm_page >= total_pages)
                        .on_press(|s: &mut AppState| {
                            if s.xm_page < s.xm_total_pages() {
                                s.xm_page += 1;
                            }
                        })
                        .build(k)
                        .key("xm-next-page"),
                )
                .child(el().grow(1.0))
                .child(
                    glass_pill(g, true)
                        .key("xm-download-selected")
                        .h(30.0)
                        .px(14.0)
                        .on_press(|s: &mut AppState| s.xm_download_selected())
                        .child(text("下载选中").font(TextStyle::new(12.0, 600.0)).color(g.accent_contrast)),
                )
                .child(
                    glass_pill(g, false)
                        .key("xm-update-episodes")
                        .h(30.0)
                        .px(12.0)
                        .on_press(|s: &mut AppState| {
                            if !s.xm_loading {
                                s.xm_update_episodes();
                            }
                        })
                        .child(
                            text(if s.xm_loading { "更新中..." } else { "更新集数" })
                                .font(TextStyle::new(12.0, 500.0))
                                .color(g.text_primary),
                        ),
                )
                .child(
                    glass_pill(g, false)
                        .key("xm-refetch-all")
                        .h(30.0)
                        .px(12.0)
                        .on_press(|s: &mut AppState| {
                            if !s.xm_loading {
                                s.xm_refetch_album();
                            }
                        })
                        .child(
                            text(if s.xm_loading { "获取中..." } else { "重新获取" })
                                .font(TextStyle::new(12.0, 500.0))
                                .color(g.text_primary),
                        ),
                ),
        );

    if s.xm_login_open {
        let tab = s.xm_login_tab;
        let tabs = row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(
                glass_pill(g, tab == XimalayaLoginTab::PcQr)
                    .key("xm-tab-pc-qr")
                    .h(30.0)
                    .px(13.0)
                    .on_press(|s: &mut AppState| s.xm_switch_login_tab(XimalayaLoginTab::PcQr))
                    .child(
                        text("PC 客户端扫码")
                            .font(TextStyle::new(12.0, if tab == XimalayaLoginTab::PcQr { 650.0 } else { 500.0 }))
                            .color(if tab == XimalayaLoginTab::PcQr { g.accent_contrast } else { g.text_primary }),
                    ),
            )
            .child(
                glass_pill(g, tab == XimalayaLoginTab::ThirdParty)
                    .key("xm-tab-thirdparty")
                    .h(30.0)
                    .px(13.0)
                    .on_press(|s: &mut AppState| s.xm_switch_login_tab(XimalayaLoginTab::ThirdParty))
                    .child(
                        text("微信 / QQ 第三方登录")
                            .font(TextStyle::new(12.0, if tab == XimalayaLoginTab::ThirdParty { 650.0 } else { 500.0 }))
                            .color(if tab == XimalayaLoginTab::ThirdParty { g.accent_contrast } else { g.text_primary }),
                    ),
            )
            .child(
                glass_pill(g, tab == XimalayaLoginTab::ClientCapture)
                    .key("xm-tab-capture")
                    .h(30.0)
                    .px(13.0)
                    .on_press(|s: &mut AppState| s.xm_switch_login_tab(XimalayaLoginTab::ClientCapture))
                    .child(
                        text("PC 客户端抓包 / Cookie")
                            .font(TextStyle::new(12.0, if tab == XimalayaLoginTab::ClientCapture { 650.0 } else { 500.0 }))
                            .color(if tab == XimalayaLoginTab::ClientCapture { g.accent_contrast } else { g.text_primary }),
                    ),
            );

        let body = match tab {
            XimalayaLoginTab::PcQr => {
                let qr_box = col()
                    .w(210.0)
                    .center()
                    .gap(10.0)
                    .child(
                        row()
                            .size(184.0, 184.0)
                            .center()
                            .radius(12.0)
                            .fill(Color::WHITE)
                            .border(1.0, g.rim_subtle)
                            .child(if let Some(img) = &s.xm_qr_image {
                                el().size(168.0, 168.0).pixels(img.pixels())
                            } else if s.xm_qr_loading {
                                Spinner::new().size(28.0).build(k)
                            } else {
                                text("点击刷新获取二维码")
                                    .font(TextStyle::new(11.5, 500.0))
                                    .color(Color::BLACK.alpha(0.6))
                            }),
                    )
                    .child(
                        text(if s.xm_qr_status.is_empty() {
                            "请使用手机「喜马拉雅」App 扫码登录（PC 客户端模式）".to_string()
                        } else {
                            s.xm_qr_status.clone()
                        })
                        .font(TextStyle::new(11.5, 500.0))
                        .color(g.text_secondary)
                        .wrap()
                        .w_full(),
                    )
                    .child(
                        glass_pill(g, false)
                            .key("xm-qr-refresh")
                            .h(28.0)
                            .px(12.0)
                            .on_press(|s: &mut AppState| s.xm_refresh_qr())
                            .child(
                                text("刷新二维码")
                                    .font(TextStyle::new(11.5, 500.0))
                                    .color(g.text_primary),
                            ),
                    );

                let info_box = col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(10.0)
                    .child(
                        text("喜马拉雅 PC 客户端官方扫码（推荐）")
                            .font(TextStyle::new(13.0, 600.0))
                            .color(g.text_primary),
                    )
                    .child(
                        text("使用官方「喜马拉雅电脑版」协议（source=喜马拉雅电脑版、1&_device=win32&...&4.0.15）生成二维码。手机扫码确认后，自动提取 1&_token、持久化保存登录态与昵称并自动关闭本窗口。")
                            .font(TextStyle::new(11.5, 400.0))
                            .color(g.text_muted)
                            .wrap()
                            .w_full(),
                    )
                    .child(
                        text("提示：如需使用微信或 QQ 账号登录，请切换到上方「微信 / QQ 第三方登录」标签；如已用 Reqable 抓取了 PC 客户端请求，可直接切换到「PC 客户端抓包 / Cookie」一键智能提取。")
                            .font(TextStyle::new(11.5, 400.0))
                            .color(g.text_secondary)
                            .wrap()
                            .w_full(),
                    )
                    .child(el().grow(1.0))
                    .child(
                        row()
                            .w_full()
                            .justify_end()
                            .gap(8.0)
                            .child(
                                glass_pill(g, false)
                                    .key("xm-login-cancel")
                                    .h(30.0)
                                    .px(14.0)
                                    .on_press(|s: &mut AppState| s.xm_close_login())
                                    .child(text("关闭").font(TextStyle::new(12.0, 500.0)).color(g.text_secondary)),
                            ),
                    );

                row().w_full().gap(18.0).child(qr_box).child(info_box)
            }
            XimalayaLoginTab::ThirdParty => {
                let wx_qr_box = col()
                    .w(210.0)
                    .center()
                    .gap(10.0)
                    .child(
                        row()
                            .size(184.0, 184.0)
                            .center()
                            .radius(12.0)
                            .fill(Color::WHITE)
                            .border(1.0, g.rim_subtle)
                            .child(if let Some(img) = &s.xm_qr_image {
                                el().size(168.0, 168.0).pixels(img.pixels())
                            } else if s.xm_qr_loading {
                                Spinner::new().size(28.0).build(k)
                            } else {
                                text("点击刷新获取微信二维码")
                                    .font(TextStyle::new(11.5, 500.0))
                                    .color(Color::BLACK.alpha(0.6))
                            }),
                    )
                    .child(
                        text(if s.xm_qr_status.is_empty() {
                            "请使用手机「微信」扫一扫授权登录喜马拉雅".to_string()
                        } else {
                            s.xm_qr_status.clone()
                        })
                        .font(TextStyle::new(11.5, 500.0))
                        .color(g.text_secondary)
                        .wrap()
                        .w_full(),
                    )
                    .child(
                        glass_pill(g, false)
                            .key("xm-wx-qr-refresh")
                            .h(28.0)
                            .px(12.0)
                            .on_press(|s: &mut AppState| s.xm_refresh_wechat_qr())
                            .child(
                                text("刷新微信二维码")
                                    .font(TextStyle::new(11.5, 500.0))
                                    .color(g.text_primary),
                            ),
                    );

                let oauth_box = col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(10.0)
                    .child(
                        text("方式一：左侧微信官方扫码（自动提取并关闭）")
                            .font(TextStyle::new(12.5, 600.0))
                            .color(g.text_primary),
                    )
                    .child(
                        text("微信扫一扫确认后，自动回调喜马拉雅换取 1&_token 并持久化保存。")
                            .font(TextStyle::new(11.5, 400.0))
                            .color(g.text_muted)
                            .wrap()
                            .w_full(),
                    )
                    .child(
                        text("方式二：QQ / 微博 官方授权登录")
                            .font(TextStyle::new(12.5, 600.0))
                            .color(g.text_primary)
                            .pt(2.0),
                    )
                    .child(
                        row()
                            .w_full()
                            .gap(8.0)
                            .child(
                                glass_pill(g, true)
                                    .key("xm-oauth-qq")
                                    .h(30.0)
                                    .px(14.0)
                                    .on_press(|s: &mut AppState| {
                                        s.xm_open_thirdparty_browser(XimalayaThirdParty::Qq)
                                    })
                                    .child(
                                        text("打开 QQ 授权登录")
                                            .font(TextStyle::new(12.0, 600.0))
                                            .color(g.accent_contrast),
                                    ),
                            )
                            .child(
                                glass_pill(g, false)
                                    .key("xm-oauth-weibo")
                                    .h(30.0)
                                    .px(14.0)
                                    .on_press(|s: &mut AppState| {
                                        s.xm_open_thirdparty_browser(XimalayaThirdParty::Weibo)
                                    })
                                    .child(
                                        text("打开微博授权登录")
                                            .font(TextStyle::new(12.0, 500.0))
                                            .color(g.text_primary),
                                    ),
                            ),
                    )
                    .child(
                        TextArea::new(&s.xm_cookie_edit)
                            .label("QQ / 微博授权完成后粘贴 Cookie 或抓包请求（自动提取 1&_token）")
                            .placeholder("支持直接粘贴浏览器 Cookie、Reqable 原始 HTTP 请求或 cURL")
                            .width(None)
                            .rows(3)
                            .max_height(88.0)
                            .wrap_anywhere()
                            .scroll_bar(true)
                            .on_edit(|s: &mut AppState| &mut s.xm_cookie_edit)
                            .build(k)
                            .w_full(),
                    )
                    .child(
                        row()
                            .w_full()
                            .justify_end()
                            .gap(8.0)
                            .child(
                                glass_pill(g, false)
                                    .key("xm-login-cancel")
                                    .h(30.0)
                                    .px(14.0)
                                    .on_press(|s: &mut AppState| s.xm_close_login())
                                    .child(text("取消").font(TextStyle::new(12.0, 500.0)).color(g.text_secondary)),
                            )
                            .child(
                                glass_pill(g, true)
                                    .key("xm-login-save-thirdparty")
                                    .h(30.0)
                                    .px(16.0)
                                    .on_press(|s: &mut AppState| {
                                        let raw = s.xm_cookie_edit.text.clone();
                                        s.xm_apply_capture_or_cookie(&raw, true);
                                    })
                                    .child(text("智能解析并保存").font(TextStyle::new(12.0, 600.0)).color(g.accent_contrast)),
                            ),
                    );

                row().w_full().gap(18.0).child(wx_qr_box).child(oauth_box)
            }
            XimalayaLoginTab::ClientCapture => col()
                .w_full()
                .gap(10.0)
                .child(
                    text("喜马拉雅 PC 客户端抓包 / Cookie 智能解析")
                        .font(TextStyle::new(13.0, 600.0))
                        .color(g.text_primary),
                )
                .child(
                    text("直接粘贴 Reqable 捕获的喜马拉雅 PC 客户端原始 HTTP 请求、cURL、JSON 或完整 Cookie。软件将自动提取 1&_token、1&_device、1_l_flag 与 User-Agent，自动过滤第三方跳转噪声，保存至 config/ximalaya_client_auth.json 并联网校验昵称。")
                        .font(TextStyle::new(11.5, 400.0))
                        .color(g.text_muted)
                        .wrap()
                        .w_full(),
                )
                .child(
                    TextArea::new(&s.xm_capture_edit)
                        .label("粘贴原始 HTTP 请求 / cURL / JSON / Cookie")
                        .placeholder("例如直接粘贴 Reqable 复制的 GET /... HTTP/1.1 含 Cookie: 1&_device=win32&...; 1&_token=... 整段文本")
                        .width(None)
                        .rows(6)
                        .max_height(145.0)
                        .wrap_anywhere()
                        .scroll_bar(true)
                        .on_edit(|s: &mut AppState| &mut s.xm_capture_edit)
                        .build(k)
                        .w_full(),
                )
                .child(
                    row()
                        .w_full()
                        .justify_end()
                        .gap(8.0)
                        .child(
                            glass_pill(g, false)
                                .key("xm-login-cancel")
                                .h(30.0)
                                .px(14.0)
                                .on_press(|s: &mut AppState| s.xm_close_login())
                                .child(text("取消").font(TextStyle::new(12.0, 500.0)).color(g.text_secondary)),
                        )
                        .child(
                            glass_pill(g, true)
                                .key("xm-login-save-capture")
                                .h(30.0)
                                .px(16.0)
                                .on_press(|s: &mut AppState| {
                                    let raw = if !s.xm_capture_edit.text.trim().is_empty() {
                                        s.xm_capture_edit.text.clone()
                                    } else {
                                        s.xm_cookie_edit.text.clone()
                                    };
                                    s.xm_apply_capture_or_cookie(&raw, true);
                                })
                                .child(text("智能解析并保存（PC 客户端模式）").font(TextStyle::new(12.0, 600.0)).color(g.accent_contrast)),
                        ),
                ),
        };

        let modal_panel = glass_modal_panel(g)
            .key("xm-login-modal")
            .w(660.0)
            .padding(20.0)
            .gap(14.0)
            .on_press(|_: &mut AppState| {})
            .child(
                row()
                    .w_full()
                    .center_y()
                    .justify_between()
                    .child(
                        row()
                            .center_y()
                            .gap(8.0)
                            .child(
                                text("喜马拉雅登录")
                                    .font(TextStyle::new(15.5, 650.0))
                                    .color(g.text_primary),
                            )
                            .child(glass_badge(g, "PC 客户端 · 微信 / QQ", Some(g.accent))),
                    )
                    .child(
                        row()
                            .key("xm-login-close")
                            .role("button")
                            .size(26.0, 26.0)
                            .center()
                            .radius(7.0)
                            .fill(g.surface_pill)
                            .hover(g.surface_row_hover)
                            .cursor(Cursor::Pointer)
                            .on_press(|s: &mut AppState| s.xm_close_login())
                            .child(text("✕").font(TextStyle::new(11.5, 600.0)).color(g.text_secondary)),
                    ),
            )
            .child(tabs)
            .child(body);

        layer.push(
            row()
                .key("xm-login-backdrop")
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .center()
                .fill(Color::BLACK.alpha(if g.dark { 0.36 } else { 0.18 }))
                .on_press(|s: &mut AppState| s.xm_close_login())
                .child(modal_panel),
        );
    }

    build_download_all_dialog(s, k, g, layer);

    let bar = player_bar(
        s,
        k,
        g,
        &s.xm_status,
        |s| s.xm_play_relative(-1),
        |s| {
            if s.player.is_playing {
                s.player.toggle();
            } else if let Some(idx) = s.xm_current_track {
                if s.player.platform == Some(crate::worker::Platform::Ximalaya)
                    && s.player.track_index == Some(idx)
                {
                    s.player.toggle();
                } else {
                    s.xm_play_track(idx);
                }
            } else if !s.xm_tracks.is_empty() {
                s.xm_play_track(0);
            }
        },
        |s| s.xm_play_relative(1),
    );

    col()
        .key("page-ximalaya")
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

fn build_download_all_dialog(s: &AppState, k: &Kit, g: &GlassTheme, layer: &mut Vec<El>) {
    let downgrade_note = if s.config.ximalaya_auto_downgrade {
        "当前已开启「喜马拉雅音质自动降级」：若所选音质返回加密音频（.xm）或无权限，将自动降级获取普通音质。"
    } else {
        "当前已关闭「喜马拉雅音质自动降级」（默认）：将优先按所选最高音质下载，支持保留与转换 XM 文件（可在设置中修改）。"
    };

    let body = col()
        .w_full()
        .px(20.0)
        .pb(20.0)
        .gap(14.0)
        .child(
            text(format!(
                "即将下载当前专辑全部 {} 集，请选择下载音质（默认最高音质）：",
                s.xm_tracks.len()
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
                .children(XM_QUALITIES.iter().enumerate().map(|(i, label)| {
                    let q = (i + 1) as i32;
                    RadioItem::new(*label, s.xm_download_all_quality == q)
                        .on_select(move |s: &mut AppState| s.xm_download_all_quality = q)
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
                        .on_press(|s: &mut AppState| s.xm_download_all_open = false)
                        .build(k),
                )
                .child(
                    Button::new("开始全部下载")
                        .variant(ButtonVariant::Contrast)
                        .on_press(|s: &mut AppState| {
                            s.xm_quality = s.xm_download_all_quality.clamp(1, 4);
                            s.xm_download_all_open = false;
                            s.xm_download_all();
                        })
                        .build(k),
                ),
        );

    Dialog::new("xm-download-all-dialog", "喜马拉雅全部下载 — 选择音质")
        .open(s.xm_download_all_open)
        .width(460.0)
        .fit()
        .on_close(|s: &mut AppState| s.xm_download_all_open = false)
        .child(body)
        .build(k, layer);
}
