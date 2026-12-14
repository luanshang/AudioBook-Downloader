//! 独立「下载进度」页面：紧凑表格视图，支持按专辑分组/收起、按 ID/时长/大小/状态排序、按失败/状态筛选、单集/单专辑/全部重试与暂停/停止控制。

use crate::ui::glass::{GlassTheme, glass_badge, glass_card, glass_pill, glass_row};
use crate::ui::scrollable_box;
use crate::ui::state::{AppState, DownloadFilter, DownloadSortKey};
use crate::worker::{DownloadTaskRecord, Platform};
use rune::{Color, Cursor, El, TextStyle, Tx, col, el, row, text};
use rune_kit::Kit;
use std::collections::{HashMap, HashSet};

fn fmt_bytes(bytes: u64) -> String {
    if bytes == 0 {
        return "0 B".into();
    }
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

fn fmt_duration(sec: u64) -> String {
    if sec == 0 {
        return "--:--".into();
    }
    let h = sec / 3600;
    let m = (sec % 3600) / 60;
    let s = sec % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

fn platform_label(p: Platform) -> &'static str {
    match p {
        Platform::Lrts => "懒人听书",
        Platform::Ximalaya => "喜马拉雅",
        Platform::Qidian => "起点听书",
        Platform::Local => "本地",
    }
}

fn is_active_status(st: &str) -> bool {
    st == "下载中" || st.starts_with("重试") || st.starts_with("转码") || st == "已暂停"
}

fn is_done_status(st: &str) -> bool {
    st.starts_with("已完成")
}

fn is_failed_status(st: &str) -> bool {
    st == "失败" || st == "已停止"
}

fn status_rank(st: &str) -> u8 {
    if st == "失败" {
        0
    } else if st == "已停止" {
        1
    } else if st == "下载中" || st.starts_with("重试") || st.starts_with("转码") {
        2
    } else if st == "已暂停" {
        3
    } else if st.starts_with("已完成") {
        4
    } else {
        5
    }
}

fn matches_filter(task: &DownloadTaskRecord, filter: DownloadFilter) -> bool {
    match filter {
        DownloadFilter::All => true,
        DownloadFilter::Active => is_active_status(&task.status),
        DownloadFilter::Done => is_done_status(&task.status),
        DownloadFilter::Failed => is_failed_status(&task.status),
    }
}

fn sort_tasks(tasks: &mut Vec<&DownloadTaskRecord>, key: DownloadSortKey, asc: bool) {
    if key == DownloadSortKey::Order {
        if !asc {
            tasks.reverse();
        }
        return;
    }
    tasks.sort_by(|a, b| {
        let ord = match key {
            DownloadSortKey::Order => std::cmp::Ordering::Equal,
            DownloadSortKey::Id => a
                .section
                .cmp(&b.section)
                .then_with(|| a.track_id.cmp(&b.track_id)),
            DownloadSortKey::Duration => a
                .duration_sec
                .cmp(&b.duration_sec)
                .then_with(|| a.section.cmp(&b.section)),
            DownloadSortKey::Size => {
                let sa = a.total_bytes.max(a.downloaded_bytes);
                let sb = b.total_bytes.max(b.downloaded_bytes);
                sa.cmp(&sb).then_with(|| a.section.cmp(&b.section))
            }
            DownloadSortKey::Status => status_rank(&a.status)
                .cmp(&status_rank(&b.status))
                .then_with(|| a.section.cmp(&b.section)),
        };
        if asc { ord } else { ord.reverse() }
    });
}

fn sort_header_btn(
    g: &GlassTheme,
    key_prefix: &str,
    label: &str,
    sort_key: DownloadSortKey,
    active_key: DownloadSortKey,
    asc: bool,
    width: f32,
) -> El {
    let active = active_key == sort_key;
    let suffix = if active {
        if asc { " ↑" } else { " ↓" }
    } else {
        ""
    };
    row()
        .key(format!("{key_prefix}-sort-{sort_key:?}"))
        .w(width)
        .h(24.0)
        .px(4.0)
        .center_y()
        .radius(5.0)
        .fill(if active { g.accent_soft } else { Color::TRANSPARENT })
        .hover(g.surface_row_hover)
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut AppState| s.toggle_download_sort(sort_key))
        .child(
            text(format!("{label}{suffix}"))
                .font(TextStyle::new(11.0, if active { 650.0 } else { 550.0 }))
                .color(if active { g.accent } else { g.text_muted }),
        )
}

fn render_table_header(
    g: &GlassTheme,
    key_prefix: &str,
    sort_key: DownloadSortKey,
    sort_asc: bool,
) -> El {
    row()
        .key(format!("{key_prefix}-thead"))
        .w_full()
        .h(28.0)
        .px(8.0)
        .gap(8.0)
        .center_y()
        .radius(6.0)
        .fill(g.surface_sunken)
        .child(sort_header_btn(
            g,
            key_prefix,
            "序号/ID",
            DownloadSortKey::Id,
            sort_key,
            sort_asc,
            78.0,
        ))
        .child(
            text("标题")
                .font(TextStyle::new(11.0, 550.0))
                .color(g.text_muted)
                .grow(1.0)
                .min_w(0.0),
        )
        .child(sort_header_btn(
            g,
            key_prefix,
            "时长",
            DownloadSortKey::Duration,
            sort_key,
            sort_asc,
            64.0,
        ))
        .child(
            text("音质")
                .font(TextStyle::new(11.0, 550.0))
                .color(g.text_muted)
                .w(62.0),
        )
        .child(sort_header_btn(
            g,
            key_prefix,
            "进度/大小",
            DownloadSortKey::Size,
            sort_key,
            sort_asc,
            138.0,
        ))
        .child(sort_header_btn(
            g,
            key_prefix,
            "状态",
            DownloadSortKey::Status,
            sort_key,
            sort_asc,
            88.0,
        ))
        .child(
            text("操作")
                .font(TextStyle::new(11.0, 550.0))
                .color(g.text_muted)
                .w(52.0),
        )
}

fn render_compact_row(
    g: &GlassTheme,
    key: String,
    task: &DownloadTaskRecord,
    show_album: bool,
    zebra: bool,
) -> El {
    let status_color = if task.status == "失败" {
        g.danger
    } else if task.status == "下载中" || task.status.starts_with("重试") || task.status.starts_with("转码") {
        g.warning
    } else if task.status == "已暂停" {
        g.info
    } else if task.status.starts_with("已完成") {
        g.success
    } else {
        g.text_muted
    };

    let progress_ratio = if task.status.starts_with("已完成") {
        1.0f32
    } else if task.total_bytes > 0 {
        (task.downloaded_bytes as f64 / task.total_bytes as f64).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };

    let id_text = if task.section > 0 {
        format!("#{:04}", task.section)
    } else if !task.track_id.is_empty() {
        task.track_id.clone()
    } else {
        "--".into()
    };

    let size_text = if task.total_bytes > 0 {
        if task.status.starts_with("已完成") {
            fmt_bytes(task.total_bytes)
        } else {
            format!(
                "{}/{} {:.0}%",
                fmt_bytes(task.downloaded_bytes),
                fmt_bytes(task.total_bytes),
                progress_ratio * 100.0
            )
        }
    } else if task.downloaded_bytes > 0 {
        fmt_bytes(task.downloaded_bytes)
    } else {
        "--".into()
    };

    let title_display = if show_album {
        format!("[{} · {}] {}", platform_label(task.platform), task.album_title, task.track_title)
    } else {
        task.track_title.clone()
    };

    let progress_cell = if is_active_status(&task.status) {
        let filled = (progress_ratio * 100.0).clamp(6.0, 100.0);
        let remain = (100.0 - filled).max(0.0);
        col()
            .w(138.0)
            .gap(3.0)
            .child(
                text(size_text)
                    .font(TextStyle::new(10.5, 500.0).features("'tnum' 1"))
                    .color(g.text_secondary)
                    .truncate(),
            )
            .child(
                row()
                    .w_full()
                    .h(3.5)
                    .radius(2.0)
                    .fill(g.surface_sunken)
                    .child(
                        el().h_full()
                            .grow(filled)
                            .radius(2.0)
                            .fill(if task.status == "已暂停" { g.warning } else { g.accent_solid }),
                    )
                    .child(el().h_full().grow(remain)),
            )
    } else {
        row().w(138.0).center_y().child(
            text(size_text)
                .font(TextStyle::new(11.0, 450.0).features("'tnum' 1"))
                .color(g.text_muted)
                .truncate(),
        )
    };

    let action_cell = if is_failed_status(&task.status) {
        let retry_key = task.key.clone();
        row().w(52.0).center_y().child(
            glass_pill(g, false)
                .key(format!("dl-task-retry-{}", task.key))
                .h(22.0)
                .px(8.0)
                .on_press(move |s: &mut AppState| {
                    s.retry_download_task(&retry_key);
                })
                .child(
                    text("重试")
                        .font(TextStyle::new(10.5, 600.0))
                        .color(g.accent),
                ),
        )
    } else {
        el().w(52.0)
    };

    let main_row = row()
        .w_full()
        .center_y()
        .gap(8.0)
        .child(
            text(id_text)
                .font(TextStyle::new(11.5, 500.0).features("'tnum' 1"))
                .color(g.text_muted)
                .w(78.0)
                .truncate(),
        )
        .child(
            text(title_display)
                .font(TextStyle::new(12.0, 500.0))
                .color(g.text_primary)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
        .child(
            text(fmt_duration(task.duration_sec))
                .font(TextStyle::new(11.0, 450.0).features("'tnum' 1"))
                .color(g.text_muted)
                .w(64.0),
        )
        .child(
            text(if task.quality_label.is_empty() {
                "--"
            } else {
                &task.quality_label
            })
            .font(TextStyle::new(11.0, 450.0))
            .color(g.text_muted)
            .w(62.0)
            .truncate(),
        )
        .child(progress_cell)
        .child(
            row().w(88.0).center_y().child(
                text(&task.status)
                    .font(TextStyle::new(11.0, 600.0))
                    .color(status_color)
                    .truncate(),
            ),
        )
        .child(action_cell);

    let mut wrapper = col()
        .key(key)
        .w_full()
        .px(8.0)
        .py(5.0)
        .gap(4.0)
        .radius(6.0)
        .fill(if zebra {
            g.surface_sunken.alpha(0.42)
        } else {
            Color::TRANSPARENT
        })
        .hover(g.surface_row_hover)
        .child(main_row);

    if !task.error_msg.trim().is_empty() {
        wrapper = wrapper.child(
            row()
                .w_full()
                .pl(86.0)
                .pr(8.0)
                .py(3.0)
                .radius(5.0)
                .fill(g.danger.alpha(0.08))
                .child(
                    text(format!("错误：{}", task.error_msg))
                        .font(TextStyle::new(11.0, 500.0))
                        .color(g.danger)
                        .wrap()
                        .w_full(),
                ),
        );
    }

    wrapper
}

pub fn view(s: &AppState, k: &Kit, g: &GlassTheme) -> El {
    let total = s.download_tasks.len();
    let active_cnt = s
        .download_tasks
        .iter()
        .filter(|t| is_active_status(&t.status))
        .count();
    let done_cnt = s
        .download_tasks
        .iter()
        .filter(|t| is_done_status(&t.status))
        .count();
    let failed_cnt = s
        .download_tasks
        .iter()
        .filter(|t| is_failed_status(&t.status))
        .count();
    let grouped = s.config.downloads_group_by_album;
    let cur_filter = s.download_filter;
    let unique_albums: HashSet<&str> = s
        .download_tasks
        .iter()
        .map(|t| t.album_key.as_str())
        .collect();
    let all_collapsed = !unique_albums.is_empty()
        && unique_albums
            .iter()
            .all(|ak| s.collapsed_download_albums.contains(*ak));

    let filter_pill = |label: String, target: DownloadFilter, key: &str, tint: Option<Color>| {
        let active = cur_filter == target;
        glass_pill(g, active)
            .key(key)
            .h(28.0)
            .px(11.0)
            .on_press(move |s: &mut AppState| {
                s.download_filter = target;
            })
            .child(
                text(label)
                    .font(TextStyle::new(11.5, if active { 650.0 } else { 500.0 }))
                    .color(if active {
                        g.accent_contrast
                    } else {
                        tint.unwrap_or(g.text_primary)
                    }),
            )
    };

    let toolbar = glass_card(g)
        .key("downloads-toolbar")
        .w_full()
        .py(9.0)
        .px(14.0)
        .gap(8.0)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(6.0)
                .child(
                    text("下载进度")
                        .font(TextStyle::new(15.5, 650.0))
                        .color(g.text_primary),
                )
                .child(filter_pill(format!("全部 {total}"), DownloadFilter::All, "dl-filter-all", None))
                .child(filter_pill(
                    format!("进行中 {active_cnt}"),
                    DownloadFilter::Active,
                    "dl-filter-active",
                    if active_cnt > 0 { Some(g.warning) } else { None },
                ))
                .child(filter_pill(
                    format!("已完成 {done_cnt}"),
                    DownloadFilter::Done,
                    "dl-filter-done",
                    if done_cnt > 0 { Some(g.success) } else { None },
                ))
                .child(filter_pill(
                    format!("仅看失败 {failed_cnt}"),
                    DownloadFilter::Failed,
                    "dl-filter-failed",
                    if failed_cnt > 0 { Some(g.danger) } else { None },
                ))
                .child(el().grow(1.0))
                .child(if failed_cnt > 0 {
                    glass_pill(g, false)
                        .key("downloads-retry-all-failed")
                        .h(28.0)
                        .px(11.0)
                        .on_press(|s: &mut AppState| {
                            s.retry_all_failed_downloads();
                        })
                        .child(
                            text(format!("重试全部失败 ({failed_cnt})"))
                                .font(TextStyle::new(11.5, 600.0))
                                .color(g.accent),
                        )
                } else {
                    el()
                })
                .child(if grouped && !unique_albums.is_empty() {
                    let next_collapse = !all_collapsed;
                    glass_pill(g, false)
                        .key("downloads-toggle-collapse-all")
                        .h(28.0)
                        .px(10.0)
                        .on_press(move |s: &mut AppState| {
                            s.set_all_download_albums_collapsed(next_collapse);
                        })
                        .child(
                            text(if all_collapsed { "全部展开" } else { "全部收起" })
                                .font(TextStyle::new(11.5, 500.0))
                                .color(g.text_primary),
                        )
                } else {
                    el()
                })
                .child(
                    glass_pill(g, grouped)
                        .key("downloads-toggle-group")
                        .h(28.0)
                        .px(10.0)
                        .on_press(|s: &mut AppState| {
                            s.config.downloads_group_by_album = !s.config.downloads_group_by_album;
                            s.worker.save_config_async(s.config.clone());
                        })
                        .child(
                            text(if grouped { "按专辑分组" } else { "平铺表格" })
                                .font(TextStyle::new(11.5, if grouped { 600.0 } else { 500.0 }))
                                .color(if grouped { g.accent_contrast } else { g.text_primary }),
                        ),
                )
                .child(
                    glass_pill(g, false)
                        .key("downloads-open-dir")
                        .h(28.0)
                        .px(10.0)
                        .on_press_tx(|s: &mut AppState, tx: &mut Tx| {
                            s.open_download_dir("", tx);
                        })
                        .child(
                            text("下载目录")
                                .font(TextStyle::new(11.5, 500.0))
                                .color(g.text_primary),
                        ),
                )
                .child(
                    glass_pill(g, false)
                        .key("downloads-clear-done")
                        .h(28.0)
                        .px(10.0)
                        .on_press(|s: &mut AppState| {
                            s.download_tasks.retain(|t| !is_done_status(&t.status));
                            s.persist_download_history();
                        })
                        .child(
                            text("清除已完成")
                                .font(TextStyle::new(11.5, 500.0))
                                .color(g.text_primary),
                        ),
                )
                .child(
                    glass_pill(g, false)
                        .key("downloads-clear-all")
                        .h(28.0)
                        .px(10.0)
                        .on_press(|s: &mut AppState| {
                            s.download_tasks.clear();
                            s.persist_download_history();
                        })
                        .child(
                            text("清空")
                                .font(TextStyle::new(11.5, 500.0))
                                .color(g.text_secondary),
                        ),
                ),
        );

    let mut list_col = col().w_full().gap(8.0);
    let mut visible_total = 0usize;

    if s.download_tasks.is_empty() {
        list_col = list_col.child(
            glass_row(g, false)
                .padding(18.0)
                .child(
                    col()
                        .w_full()
                        .gap(6.0)
                        .child(
                            text("暂无下载任务")
                                .font(TextStyle::new(14.0, 600.0))
                                .color(g.text_primary),
                        )
                        .child(
                            text("在「懒人听书」或「喜马拉雅」中点击「下载选中 / 分区下载 / 全部下载」后，将在此以紧凑表格展示各专辑下载进度，支持按序号/时长/大小/状态排序、一键筛选失败集数与重试。")
                                .font(TextStyle::new(12.0, 400.0))
                                .color(g.text_muted)
                                .wrap()
                                .w_full(),
                        ),
                ),
        );
    } else if grouped {
        let mut order: Vec<String> = Vec::new();
        let mut groups: HashMap<String, Vec<&DownloadTaskRecord>> = HashMap::new();
        for task in s.download_tasks.iter().rev() {
            if !groups.contains_key(&task.album_key) {
                order.push(task.album_key.clone());
            }
            groups.entry(task.album_key.clone()).or_default().push(task);
        }

        for akey in order {
            let Some(all_tasks) = groups.get(&akey) else { continue };
            let mut shown: Vec<&DownloadTaskRecord> = all_tasks
                .iter()
                .copied()
                .filter(|t| matches_filter(t, cur_filter))
                .collect();
            if shown.is_empty() {
                continue;
            }
            sort_tasks(&mut shown, s.download_sort_key, s.download_sort_asc);
            visible_total += shown.len();

            let first = all_tasks[0];
            let g_total = all_tasks.len();
            let g_done = all_tasks.iter().filter(|t| is_done_status(&t.status)).count();
            let g_failed = all_tasks.iter().filter(|t| is_failed_status(&t.status)).count();
            let g_running = s.worker.is_album_download_active(&akey);
            let g_paused = s.worker.is_album_download_paused(&akey);
            let g_active = g_running || g_paused;
            let is_collapsed = s.collapsed_download_albums.contains(&akey);

            let akey_collapse = akey.clone();
            let akey_pause = akey.clone();
            let akey_stop = akey.clone();
            let album_dir_title = first.album_title.clone();

            let mut header_row = row()
                .w_full()
                .center_y()
                .gap(7.0)
                .child(
                    glass_pill(g, false)
                        .key(format!("dl-album-collapse-{akey}"))
                        .h(24.0)
                        .px(8.0)
                        .on_press(move |s: &mut AppState| {
                            s.toggle_download_album_collapsed(&akey_collapse);
                        })
                        .child(
                            text(if is_collapsed { "▸ 展开" } else { "▾ 收起" })
                                .font(TextStyle::new(11.0, 500.0))
                                .color(g.text_secondary),
                        ),
                )
                .child(glass_badge(g, platform_label(first.platform), Some(g.accent)))
                .child(
                    text(&first.album_title)
                        .font(TextStyle::new(13.5, 650.0))
                        .color(g.text_primary)
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                )
                .child(glass_badge(
                    g,
                    &format!("{g_done} / {g_total} 集"),
                    if !g_active && g_done == g_total { Some(g.success) } else { None },
                ));

            if g_paused {
                header_row = header_row.child(glass_badge(g, "已暂停", Some(g.warning)));
            }

            if g_failed > 0 {
                let akey_retry = akey.clone();
                header_row = header_row
                    .child(glass_badge(g, &format!("{g_failed} 失败"), Some(g.danger)))
                    .child(
                        glass_pill(g, false)
                            .key(format!("dl-album-retry-{akey}"))
                            .h(24.0)
                            .px(9.0)
                            .on_press(move |s: &mut AppState| {
                                s.retry_album_failed_downloads(&akey_retry);
                            })
                            .child(
                                text("重试失败")
                                    .font(TextStyle::new(11.0, 600.0))
                                    .color(g.accent),
                            ),
                    );
            }

            if g_active {
                header_row = header_row
                    .child(
                        glass_pill(g, g_paused)
                            .key(format!("dl-album-pause-{akey}"))
                            .h(24.0)
                            .px(10.0)
                            .on_press(move |s: &mut AppState| {
                                s.toggle_album_download_pause(&akey_pause);
                            })
                            .child(
                                text(if g_paused { "继续" } else { "暂停" })
                                    .font(TextStyle::new(11.0, 600.0))
                                    .color(if g_paused { g.accent_contrast } else { g.text_primary }),
                            ),
                    )
                    .child(
                        glass_pill(g, false)
                            .key(format!("dl-album-stop-{akey}"))
                            .h(24.0)
                            .px(10.0)
                            .on_press(move |s: &mut AppState| {
                                s.stop_album_download(&akey_stop);
                            })
                            .child(
                                text("停止")
                                    .font(TextStyle::new(11.0, 600.0))
                                    .color(g.danger),
                            ),
                    );
            }

            header_row = header_row.child(
                glass_pill(g, false)
                    .key(format!("dl-album-open-{akey}"))
                    .h(24.0)
                    .px(9.0)
                    .on_press_tx(move |s: &mut AppState, tx: &mut Tx| {
                        s.open_download_dir(&album_dir_title, tx);
                    })
                    .child(
                        text("打开目录")
                            .font(TextStyle::new(11.0, 500.0))
                            .color(g.text_secondary),
                    ),
            );

            let group_pct = if g_total > 0 {
                ((g_done as f32 / g_total as f32) * 100.0).clamp(0.0, 100.0)
            } else {
                0.0
            };

            let mut group_card = glass_card(g)
                .key(format!("dl-album-group-{akey}"))
                .w_full()
                .padding(10.0)
                .gap(6.0)
                .child(header_row)
                .child(
                    row()
                        .w_full()
                        .h(3.5)
                        .radius(2.0)
                        .fill(g.surface_sunken)
                        .child(
                            el().h_full()
                                .grow(group_pct.max(2.0))
                                .radius(2.0)
                                .fill(if g_paused { g.warning } else { g.accent_solid }),
                        )
                        .child(el().h_full().grow((100.0 - group_pct.max(2.0)).max(0.0))),
                );

            if !is_collapsed {
                let mut tbl = col().w_full().gap(2.0).child(render_table_header(
                    g,
                    &format!("dl-g-{akey}"),
                    s.download_sort_key,
                    s.download_sort_asc,
                ));
                for (t_idx, task) in shown.iter().enumerate() {
                    tbl = tbl.child(render_compact_row(
                        g,
                        format!("dl-g-{akey}-r-{}", task.key),
                        task,
                        false,
                        t_idx % 2 == 1,
                    ));
                }
                group_card = group_card.child(tbl);
            }
            list_col = list_col.child(group_card);
        }
    } else {
        let mut shown: Vec<&DownloadTaskRecord> = s
            .download_tasks
            .iter()
            .rev()
            .filter(|t| matches_filter(t, cur_filter))
            .collect();
        sort_tasks(&mut shown, s.download_sort_key, s.download_sort_asc);
        visible_total = shown.len();

        if !shown.is_empty() {
            let mut tbl = col().w_full().gap(2.0).child(render_table_header(
                g,
                "dl-flat",
                s.download_sort_key,
                s.download_sort_asc,
            ));
            for (idx, task) in shown.iter().enumerate() {
                tbl = tbl.child(render_compact_row(
                    g,
                    format!("dl-flat-r-{}", task.key),
                    task,
                    true,
                    idx % 2 == 1,
                ));
            }
            list_col = list_col.child(tbl);
        }
    }

    if !s.download_tasks.is_empty() && visible_total == 0 {
        list_col = list_col.child(
            glass_row(g, false).padding(16.0).child(
                row()
                    .w_full()
                    .center_y()
                    .justify_between()
                    .child(
                        text("当前筛选条件下没有匹配的下载记录")
                            .font(TextStyle::new(13.0, 500.0))
                            .color(g.text_muted),
                    )
                    .child(
                        glass_pill(g, false)
                            .key("dl-filter-reset")
                            .h(26.0)
                            .px(10.0)
                            .on_press(|s: &mut AppState| {
                                s.download_filter = DownloadFilter::All;
                            })
                            .child(
                                text("显示全部")
                                    .font(TextStyle::new(11.5, 600.0))
                                    .color(g.accent),
                            ),
                    ),
            ),
        );
    }

    let list_card = glass_card(g)
        .key("downloads-list-card")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(12.0)
        .gap(8.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    text(if grouped { "专辑下载队列" } else { "下载任务表格" })
                        .font(TextStyle::new(13.5, 600.0))
                        .color(g.text_primary),
                )
                .child(glass_badge(
                    g,
                    &if cur_filter == DownloadFilter::All {
                        format!("共 {total} 条")
                    } else {
                        format!("筛选显示 {visible_total} / {total} 条")
                    },
                    None,
                )),
        )
        .child(scrollable_box("downloads-list-scroll", k, list_col));

    col()
        .key("page-downloads")
        .w_full()
        .h_full()
        .min_h(0.0)
        .gap(10.0)
        .child(toolbar)
        .child(list_card)
}
