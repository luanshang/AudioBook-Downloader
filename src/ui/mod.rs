pub mod bookshelf;
pub mod convert;
pub mod downloads;
pub mod glass;
pub mod guide;
pub mod login_config;
pub mod lrts;
pub mod overview;
pub mod qidian;
pub mod settings;
pub mod shell;
pub mod state;
pub mod wallpaper;
pub mod wallpaper_page;
pub mod ximalaya;

use crate::core::settings::cover_cache_key;
use crate::player::format_seconds;
use crate::ui::glass::{GlassTheme, eq_bars, glass_pill, glass_squircle, icon_playlist};
use crate::ui::state::{AppState, TrackSort, TrackSortField};
use crate::worker::Platform;
use rune::tok::motion;
use rune::{Color, Cursor, Drag, El, Image, ScrollSpec, SurfaceFit, TextStyle, Tx, col, el, row, text};
use rune_kit::{Checkbox, Kit, ScrollBar, Slider, Tooltip, TooltipAppearance};

pub const DISCLAIMER_SHORT: &str = "本软件仅提供网络资料检索、播放和下载工具。用户必须确保所有操作及下载内容合法合规，并自行承担因侵权、传播、商业使用、账号共享、第三方网站或网络服务引发的全部责任。下载内容仅限合法的学习交流用途，请尊重作者版权并支持原创。完整条款可在设置页面的“版权与免责声明”中查看。使用本软件即表示你已阅读并同意相关声明。";

pub const DISCLAIMER_FULL: &str = "\
一、用户责任声明
用户在使用本软件进行下载等操作时，需自行承担因自身行为而直接或间接引发的一切民事或刑事法律责任。此类责任涵盖但不限于侵权赔偿责任、因违反法律法规而产生的罚款责任，以及因传播非法内容所导致的法律后果等。特别需要强调的是，若用户故意利用本软件下载受版权保护且明确禁止下载的内容，并用于商业盈利、恶意传播等侵权行为，除需承担民事赔偿外，还可能面临刑事诉讼及侵犯著作权罪相关法律责任。

二、版权声明
（1）本软件所涉及的下载资料（包括但不限于文字、数据、图片、图表、照片、软件、音像），其版权完全归原所有者所有。未经版权所有者书面许可，用户不得对下载资料进行修改、复制、分发、传播、展示或嵌入其他作品等操作，否则将构成侵权行为。
（2）若本软件部分内容涉及开源协议，将在相关文档中另行说明开源内容的版权和使用条件，用户应仔细阅读并遵守。

三、损害免责声明
本软件对任何直接、间接、偶然、特殊及继起的损害不承担责任，包括因不正当使用网络服务、网络交易、用户传送的信息变动，或链接网站提供的资料和服务的合法性、完整性、时效性等引发的损害。用户不得利用软件漏洞攻击服务器、传播恶意软件或垃圾邮件。

四、担保免责声明
本软件不提供任何明示或默示担保，不保证服务满足用户要求、持续不中断、及时、安全或无错误。用户通过本软件取得的信息资料的可信性由用户自行判断，并自行承担系统受损或资料丢失的风险。

五、特定情况免责细则
（1）因用户泄露密码、共享账号导致的个人资料泄露，本软件不承担责任，用户应定期更改密码并设置强密码。
（2）因计算机问题、黑客攻击、病毒、政府管制等不可抗力导致的资料泄露、丢失、盗用或篡改，本软件将尽力保护用户资料，但无法对不可抗力后果完全负责。
（3）因第三方网站造成的资料泄露、法律争议，以及使用第三方内容、信息和服务受到的侵害，本软件不承担责任。

六、版权问题与使用限制
因使用本软件产生的版权问题由使用者自行负责。本软件提供的内容仅可在合法合规前提下用于学习交流，禁止未经授权用于教学培训收费等商业活动。若发现软件内有侵犯版权的内容，请及时向软件开发者反馈。

七、下载后处理与支持原创倡议
（1）请用户在下载内容后的24小时内删除。软件可能采取合法合规的技术手段检查用户是否遵守此规定，发现违规时可能限制使用。
（2）为尊重作者版权，请前往资源原始发布网站观看或收听以支持原创，并通过合法打赏、推荐等方式支持作者。";

pub fn fmt_duration(sec: u64) -> String {
    let m = sec / 60;
    let s = sec % 60;
    format!("{m:02}:{s:02}")
}

pub fn album_cover_thumb(
    s: &AppState,
    g: &GlassTheme,
    platform: &str,
    album_id: &str,
    w: f32,
    h: f32,
) -> El {
    let key = cover_cache_key(platform, album_id);
    if let Some(img) = s.book_covers.get(&key) {
        el().size(w, h)
            .radius(6.0)
            .border(1.0, g.rim_subtle)
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .radius(6.0)
                    .pixels_fit(img.pixels(), SurfaceFit::Fill),
            )
    } else {
        row()
            .size(w, h)
            .center()
            .radius(6.0)
            .fill(g.surface_sunken)
            .border(1.0, g.rim_subtle)
            .child(
                text("♫")
                    .font(TextStyle::new((w * 0.38).clamp(12.0, 18.0), 500.0))
                    .color(g.text_muted),
            )
    }
}

pub fn svg_icon(img: Option<&Image>, size: f32, fallback_label: &str, k: &Kit) -> El {
    if let Some(image) = img {
        el().size(size, size).pixels(image.pixels())
    } else {
        text(fallback_label)
            .font(TextStyle { size: (size * 0.7).max(11.0), ..k.ty.ui_medium })
            .color(k.c.text_base)
    }
}

pub fn scrollable_box(key: &str, k: &Kit, content: El) -> El {
    col()
        .key(key)
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .child(content)
        .scroll_bar(k)
}

/// 双向滚动容器（支持纵向滚动 + 横向滚动条 + Windows 原生 Shift+鼠标滚轮横向查看），
/// 彻底防止长标题撑破父面板或超出窗口边缘。
pub fn scrollable_box_xy(key: &str, k: &Kit, content: El) -> El {
    col()
        .key(key)
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .scroll_xy()
        .child(content)
        .scroll_bars_xy(k)
}

/// 可拖拽调整列宽的表头分隔手柄（悬停高亮，拖动实时改变对应列宽）。
pub fn col_resize_handle(
    g: &GlassTheme,
    key: &'static str,
    on_drag: fn(&mut AppState, &mut Drag, &mut Tx),
) -> El {
    row()
        .key(key)
        .w(10.0)
        .h_full()
        .center()
        .cursor(Cursor::ResizeColumn)
        .hover(g.accent_soft)
        .radius(3.0)
        .on_drag(on_drag)
        .child(
            el().w(1.5)
                .h(14.0)
                .radius(1.0)
                .fill(g.rim_subtle),
        )
}

/// 曲目/章节列表粘性可拉伸表头（含表头「全选本页」勾选框与悬停说明、可排序「序号」「时长」、可拖拽拉伸「标题」「时长」及「状态」，横向滚动时与下方行严格对齐）。
#[allow(clippy::too_many_arguments)]
pub fn track_table_header(
    s: &AppState,
    k: &Kit,
    g: &GlassTheme,
    layer: &mut Vec<El>,
    platform: Platform,
    key_prefix: &'static str,
    title_label: &'static str,
    title_w: f32,
    dur_w: f32,
    sort: TrackSort,
    has_checkbox: bool,
    has_dur_and_status: bool,
    table_w: f32,
) -> El {
    let idx_active = sort.field == TrackSortField::Index;
    let idx_arrow = if idx_active {
        if sort.asc { "↑" } else { "↓" }
    } else {
        "↕"
    };
    let dur_active = sort.field == TrackSortField::Duration;
    let dur_arrow = if dur_active {
        if sort.asc { "↑" } else { "↓" }
    } else {
        "↕"
    };

    let idx_sort_btn = row()
        .key(format!("{key_prefix}-sort-index"))
        .role("button")
        .label("按序号排序（再次点击切换顺序/逆序）")
        .w(44.0)
        .h(24.0)
        .px(4.0)
        .gap(2.0)
        .center_y()
        .radius(5.0)
        .fill(if idx_active { g.accent_soft } else { Color::TRANSPARENT })
        .hover(g.surface_row_hover)
        .cursor(Cursor::Pointer)
        .motion(motion::SNAPPY)
        .on_press(move |s: &mut AppState| s.toggle_track_sort(platform, TrackSortField::Index))
        .child(
            text("序号")
                .font(TextStyle::new(11.0, if idx_active { 650.0 } else { 600.0 }))
                .color(if idx_active { g.accent } else { g.text_muted }),
        )
        .child(
            text(idx_arrow)
                .font(TextStyle::new(10.0, 700.0))
                .color(if idx_active { g.accent } else { g.text_muted }),
        );

    let mut hdr = row()
        .key(format!("{key_prefix}-table-header"))
        .w(table_w)
        .h(32.0)
        .px(10.0)
        .gap(8.0)
        .center_y()
        .radius(7.0)
        .fill(g.surface_sunken)
        .border(1.0, g.rim_subtle)
        .sticky_top(0.0);

    if has_checkbox {
        let checked = s.is_page_all_checked(platform);
        let tip_text = "全选本页：勾选或取消当前页的全部节目，便于批量操作或下载选中（仅影响当前页）。";
        let chk = row()
            .key(format!("{key_prefix}-select-page-all"))
            .w(18.0)
            .h(24.0)
            .center()
            .on_hover_change(move |s: &mut AppState, hovered: bool, _: &mut Tx| {
                if hovered {
                    s.select_all_hover = Some(platform);
                } else if s.select_all_hover == Some(platform) {
                    s.select_all_hover = None;
                }
            })
            .child(
                Checkbox::new(checked)
                    .on_toggle(move |s: &mut AppState| s.toggle_page_all_checked(platform))
                    .build(k),
            );
        let chk_with_tip = Tooltip::new(format!("{key_prefix}-select-page-all-tip"))
            .appearance(TooltipAppearance::Compact)
            .label(tip_text)
            .open(s.select_all_hover == Some(platform))
            .trigger(chk)
            .build(k, layer);
        hdr = hdr.child(chk_with_tip);
    }

    hdr = hdr
        .child(idx_sort_btn)
        .child(
            row()
                .w(title_w)
                .h_full()
                .center_y()
                .justify_between()
                .child(
                    text(title_label)
                        .font(TextStyle::new(11.0, 600.0))
                        .color(g.text_secondary),
                )
                .child(col_resize_handle(
                    g,
                    if key_prefix == "lrts" {
                        "lrts-col-resize-title"
                    } else if key_prefix == "xm" {
                        "xm-col-resize-title"
                    } else {
                        "qd-col-resize-title"
                    },
                    |s, d, tx| s.handle_track_title_col_resize(d, tx),
                )),
        );

    if has_dur_and_status {
        let dur_sort_btn = row()
            .key(format!("{key_prefix}-sort-duration"))
            .role("button")
            .label("按时长排序（再次点击切换顺序/逆序）")
            .grow(1.0)
            .h(24.0)
            .px(4.0)
            .gap(2.0)
            .center_y()
            .radius(5.0)
            .fill(if dur_active { g.accent_soft } else { Color::TRANSPARENT })
            .hover(g.surface_row_hover)
            .cursor(Cursor::Pointer)
            .motion(motion::SNAPPY)
            .on_press(move |s: &mut AppState| s.toggle_track_sort(platform, TrackSortField::Duration))
            .child(
                text("时长")
                    .font(TextStyle::new(11.0, if dur_active { 650.0 } else { 600.0 }))
                    .color(if dur_active { g.accent } else { g.text_secondary }),
            )
            .child(
                text(dur_arrow)
                    .font(TextStyle::new(10.0, 700.0))
                    .color(if dur_active { g.accent } else { g.text_muted }),
            );

        hdr = hdr
            .child(
                row()
                    .w(dur_w)
                    .h_full()
                    .center_y()
                    .justify_between()
                    .child(dur_sort_btn)
                    .child(col_resize_handle(
                        g,
                        if key_prefix == "lrts" {
                            "lrts-col-resize-dur"
                        } else {
                            "xm-col-resize-dur"
                        },
                        |s, d, tx| s.handle_track_dur_col_resize(d, tx),
                    )),
            )
            .child(
                text("状态")
                    .font(TextStyle::new(11.0, 600.0))
                    .color(g.text_secondary)
                    .w(60.0),
            );
    } else {
        hdr = hdr.child(
            text("点击「序号」排序 · 拖动竖线可调宽")
                .font(TextStyle::new(10.5, 400.0))
                .color(g.text_muted)
                .truncate(),
        );
    }

    hdr
}

/// 底部无外壳融合播放控制栏（直接融于液态玻璃背景，无外框/阴影，保留律动波形与弹性交互）
pub fn player_bar(
    s: &AppState,
    k: &Kit,
    g: &GlassTheme,
    _status_text: &str,
    on_prev: fn(&mut AppState),
    on_play_or_pause: fn(&mut AppState),
    on_next: fn(&mut AppState),
) -> El {
    let playing = s.player.is_playing;
    let pos = s.player.position_sec as f32;
    let dur = (s.player.duration_sec as f32).max(1.0);
    let vol = s.player.volume;
    let rate = s.player.rate;
    let rate_active = (rate - 1.0).abs() > 0.05;
    let rate_label = format!("{rate:.1}x");

    let display_status = if !s.player.title.is_empty() {
        format!(
            "{}：{}",
            if playing { "正在播放" } else { "已暂停" },
            s.player.title
        )
    } else {
        "未播放".to_string()
    };

    let controls = row()
        .w_full()
        .center_y()
        .gap(12.0)
        .child(
            row()
                .grow(1.0)
                .min_w(0.0)
                .center_y()
                .gap(8.0)
                .child(eq_bars(g, playing, s.bg_phase))
                .child(
                    text(display_status)
                        .font(TextStyle::new(12.0, 500.0))
                        .color(g.text_secondary)
                        .grow(1.0)
                        .truncate(),
                ),
        )
        .child(
            row()
                .gap(10.0)
                .center_y()
                .child(
                    glass_squircle(g, 34.0)
                        .key("player-prev")
                        .radius(17.0)
                        .on_press(on_prev)
                        .child(text("⏮").font(TextStyle::new(13.0, 600.0)).color(g.text_primary)),
                )
                .child(
                    glass_pill(g, true)
                        .key("player-toggle")
                        .h(38.0)
                        .px(22.0)
                        .on_press(move |s: &mut AppState| {
                            let was_playing = s.player.is_playing;
                            on_play_or_pause(s);
                            if was_playing {
                                s.save_current_playback_progress(true);
                            }
                        })
                        .child(
                            text(if playing { "❚❚ 暂停" } else { "▶ 播放" })
                                .font(TextStyle::new(12.5, 600.0))
                                .color(g.accent_contrast),
                        ),
                )
                .child(
                    glass_squircle(g, 34.0)
                        .key("player-next")
                        .radius(17.0)
                        .on_press(on_next)
                        .child(text("⏭").font(TextStyle::new(13.0, 600.0)).color(g.text_primary)),
                ),
        )
        .child(
            row()
                .grow(1.0)
                .justify_end()
                .center_y()
                .gap(8.0)
                .child(
                    glass_pill(g, s.playlist_open)
                        .key("player-playlist-btn")
                        .label("打开 / 关闭播放列表")
                        .h(28.0)
                        .px(10.0)
                        .gap(5.0)
                        .on_press(|s: &mut AppState| s.playlist_open = !s.playlist_open)
                        .child(icon_playlist(
                            13.5,
                            if s.playlist_open { g.accent_contrast } else { g.text_primary },
                        ))
                        .child(
                            text("播放列表")
                                .font(TextStyle::new(11.5, 500.0))
                                .color(if s.playlist_open { g.accent_contrast } else { g.text_primary }),
                        ),
                )
                .child(
                    glass_pill(g, rate_active)
                        .key("player-speed")
                        .label("切换播放倍速（0.5x - 3.0x）")
                        .h(28.0)
                        .px(10.0)
                        .on_press(|s: &mut AppState| {
                            let next = s.player.cycle_rate();
                            s.config.playback_rate = next;
                            s.worker.save_config_async(s.config.clone());
                            s.push_toast_now(format!("播放倍速已切换为 {next:.1}x（已记忆）"));
                        })
                        .child(
                            text(rate_label)
                                .font(TextStyle::new(11.5, 600.0).features("'tnum' 1"))
                                .color(if rate_active { g.accent_contrast } else { g.text_primary }),
                        ),
                )
                .child(
                    text(format!("🔊 {:>3}%", (vol * 100.0).round() as i32))
                        .font(TextStyle::new(11.5, 500.0).features("'tnum' 1"))
                        .color(g.text_secondary),
                )
                .child(
                    Slider::new("player-volume", vol)
                        .range(0.0..=1.0)
                        .width(104.0)
                        .label("音量")
                        .hide_label()
                        .on_change(|s: &mut AppState, v, _done| {
                            s.player.set_volume(v);
                        })
                        .build(k),
                ),
        );

    let progress = row()
        .w_full()
        .center()
        .gap(10.0)
        .child(
            text(format_seconds(s.player.position_sec))
                .font(TextStyle::new(11.5, 500.0).features("'tnum' 1"))
                .color(g.text_muted),
        )
        .child(
            Slider::new("player-seek", pos.min(dur))
                .range(0.0..=dur)
                .width(460.0)
                .label("播放进度")
                .hide_label()
                .on_change(|s: &mut AppState, v, done| {
                    if done {
                        s.player.seek(v as f64);
                        s.save_current_playback_progress(true);
                    }
                })
                .build(k),
        )
        .child(
            text(format_seconds(s.player.duration_sec))
                .font(TextStyle::new(11.5, 500.0).features("'tnum' 1"))
                .color(g.text_muted),
        );

    // 无外框、无独立背景与边框，直接融于底层画布
    col()
        .key("player-bar")
        .w_full()
        .px(8.0)
        .pt(6.0)
        .pb(2.0)
        .gap(6.0)
        .motion(motion::SNAPPY)
        .child(controls)
        .child(progress)
}

pub const FONT_SANS_STACK: &str =
    "\"Inter\", \"Segoe UI Variable Text\", \"Microsoft YaHei UI\", \"Microsoft YaHei\", \"Leon Sans\", sans-serif";
pub const FONT_MONO_STACK: &str =
    "Consolas, \"Cascadia Mono\", ui-monospace, monospace";

pub fn apply_chinese_fonts(tx: &mut Tx) {
    tx.set_font_families(FONT_SANS_STACK, FONT_MONO_STACK);
}
