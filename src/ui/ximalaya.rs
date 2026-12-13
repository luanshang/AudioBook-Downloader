//! 喜马拉雅液态玻璃页面：专辑解析、试听、批量下载、Cookie/扫码登录。

use crate::core::settings::normalize_cookie;
use crate::ui::glass::{GlassTheme, glass_badge, glass_card, glass_pill, glass_row};
use crate::ui::state::{AppState, OpenSelect};
use crate::ui::{
    album_cover_thumb, fmt_duration, player_bar, scrollable_box_xy, track_table_header,
};
use rune::{Color, Cursor, El, TextStyle, Tx, col, el, row, text};
use rune_kit::{
    Button, ButtonVariant, Checkbox, Dialog, Kit, Select, SelectAppearance, Spinner, TextArea,
    TextInput,
};

const XM_QUALITIES: [&str; 2] = ["标准音质", "高清音质"];

pub fn view(s: &AppState, k: &Kit, g: &GlassTheme, layer: &mut Vec<El>) -> El {
    let q_idx = if s.xm_quality >= 2 { 1 } else { 0 };
    let quality_select = Select::new("xm-quality", &XM_QUALITIES)
        .label("音质选择")
        .appearance(SelectAppearance::Field)
        .width(120.0)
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
            s.xm_quality = if val == XM_QUALITIES[1] { 2 } else { 1 };
            s.open_select = None;
        })
        .build(k, layer);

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
                .child(
                    glass_pill(g, false)
                        .key("xm-login-btn")
                        .h(30.0)
                        .px(12.0)
                        .on_press(|s: &mut AppState| s.xm_login_open = true)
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
                    glass_pill(g, true)
                        .key("xm-download-selected")
                        .h(30.0)
                        .px(14.0)
                        .on_press(|s: &mut AppState| s.xm_download_selected())
                        .child(text("下载选中").font(TextStyle::new(12.0, 600.0)).color(g.accent_contrast)),
                )
                .child(
                    glass_pill(g, false)
                        .key("xm-show-all")
                        .h(30.0)
                        .px(14.0)
                        .on_press(|s: &mut AppState| s.xm_show_all = true)
                        .child(text("加载全部").font(TextStyle::new(12.0, 500.0)).color(g.text_primary)),
                ),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    TextInput::new(&s.xm_url_input)
                        .label("喜马拉雅专辑网址或ID")
                        .placeholder("输入喜马拉雅专辑网址或 ID（如 https://www.ximalaya.com/album/12345678）")
                        .width(None)
                        .on_edit(|s: &mut AppState| &mut s.xm_url_input)
                        .on_submit(|s: &mut AppState, _| s.xm_do_parse(false))
                        .build(k)
                        .grow(1.0)
                        .key("xm-url-input"),
                )
                .child(
                    glass_pill(g, true)
                        .key("xm-parse-btn")
                        .h(32.0)
                        .px(16.0)
                        .on_press(|s: &mut AppState| s.xm_do_parse(false))
                        .child(text("分析专辑").font(TextStyle::new(12.5, 600.0)).color(g.accent_contrast)),
                )
                .child(
                    glass_pill(g, false)
                        .key("xm-refresh-btn")
                        .h(32.0)
                        .px(14.0)
                        .on_press(|s: &mut AppState| s.xm_do_parse(true))
                        .child(text("刷新").font(TextStyle::new(12.5, 500.0)).color(g.text_primary)),
                ),
        );

    let left_panel = glass_card(g)
        .key("xm-album-panel")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .child(
            text("专辑信息")
                .font(TextStyle::new(14.0, 600.0))
                .color(g.text_primary),
        )
        .child(
            glass_row(g, false)
                .padding(12.0)
                .gap(12.0)
                .child(if s.xm_album_id.is_empty() {
                    el()
                } else {
                    album_cover_thumb(s, g, "ximalaya", &s.xm_album_id, 52.0, 68.0)
                })
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(6.0)
                        .child(
                            text(if s.xm_album_title.is_empty() {
                                "输入专辑网址或 ID 后点击分析".to_string()
                            } else {
                                s.xm_album_title.clone()
                            })
                            .font(TextStyle::new(14.0, 600.0))
                            .color(g.text_primary)
                            .wrap()
                            .w_full(),
                        )
                        .child(
                            text(&s.xm_album_intro)
                                .font(TextStyle::new(12.0, 400.0))
                                .color(g.text_secondary)
                                .wrap()
                                .w_full(),
                        )
                        .child(if s.xm_album_id.is_empty() {
                            el()
                        } else {
                            let in_shelf = s.is_in_bookshelf("ximalaya", &s.xm_album_id);
                            row().w_full().pt(4.0).child(
                                glass_pill(g, in_shelf)
                                    .key("xm-toggle-bookshelf")
                                    .h(28.0)
                                    .px(12.0)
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
                                    ),
                            )
                        }),
                ),
        );

    let visible_len = if s.xm_show_all {
        s.xm_tracks.len()
    } else {
        s.xm_tracks.len().min(30)
    };
    let sorted_indices = s.xm_sorted_indices();
    let title_w = s.track_title_col_w;
    let dur_w = s.track_dur_col_w;
    let table_w = 20.0 + 18.0 + 44.0 + title_w + dur_w + 60.0 + 32.0;

    let mut tracks_col = col()
        .w(table_w)
        .gap(5.0)
        .child(track_table_header(
            g,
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
                    text("暂无曲目，请先分析专辑")
                        .font(TextStyle::new(12.5, 400.0))
                        .color(g.text_muted),
                ),
        );
    } else {
        for &idx in sorted_indices.iter().take(visible_len) {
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
                    text("专辑曲目")
                        .font(TextStyle::new(14.0, 600.0))
                        .color(g.text_primary),
                )
                .child(if s.xm_loading {
                    Spinner::new().size(14.0).build(k)
                } else {
                    el()
                })
                .child(
                    text("拖动表头竖线可调列宽 · Shift+滚轮横移")
                        .font(TextStyle::new(11.0, 400.0))
                        .color(g.text_muted)
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                )
                .child(if s.xm_tracks.is_empty() {
                    el()
                } else {
                    glass_badge(g, &format!("显示 {visible_len} / 共 {} 集", s.xm_tracks.len()), Some(g.accent))
                }),
        )
        .child(scrollable_box_xy("xm-tracks-scroll", k, tracks_col));

    let xm_dialog_body = col()
        .w_full()
        .px(20.0)
        .pb(20.0)
        .gap(12.0)
        .child(
            text("可在浏览器打开喜马拉雅登录页完成扫码，或粘贴浏览器 Cookie 用于会员曲目。")
                .font(k.ty.text_small)
                .color(k.c.text_muted)
                .wrap()
                .w_full(),
        )
        .child(
            Button::new("打开喜马拉雅扫码登录")
                .variant(ButtonVariant::Neutral)
                .on_press_tx(|_: &mut AppState, tx: &mut Tx| {
                    let _ = tx.open_url("https://www.ximalaya.com/");
                })
                .build(k),
        )
        .child(
            TextArea::new(&s.xm_cookie_edit)
                .label("喜马拉雅 Cookie")
                .placeholder("粘贴喜马拉雅 Cookie（可选）")
                .width(None)
                .rows(4)
                .max_height(110.0)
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
                    Button::new("取消")
                        .variant(ButtonVariant::Outline)
                        .on_press(|s: &mut AppState| s.xm_login_open = false)
                        .build(k),
                )
                .child(
                    Button::new("保存 Cookie")
                        .variant(ButtonVariant::Contrast)
                        .on_press(|s: &mut AppState| {
                            s.config.ximalaya_cookie = normalize_cookie(&s.xm_cookie_edit.text);
                            s.worker.save_config_async(s.config.clone());
                            s.xm_status = "喜马拉雅 Cookie 已保存".into();
                            s.xm_login_open = false;
                        })
                        .build(k),
                ),
        );

    Dialog::new("xm-login", "喜马拉雅登录")
        .open(s.xm_login_open)
        .width(520.0)
        .fit()
        .on_close(|s: &mut AppState| s.xm_login_open = false)
        .child(xm_dialog_body)
        .build(k, layer);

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
