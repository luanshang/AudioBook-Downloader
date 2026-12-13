//! 独立「下载进度」页面：支持按专辑分组或平铺列表，实时展示字节进度、单专辑暂停/继续/停止控制与具体失败错误详情。

use crate::ui::glass::{GlassTheme, glass_badge, glass_card, glass_pill, glass_row};
use crate::ui::scrollable_box;
use crate::ui::state::AppState;
use crate::worker::{DownloadTaskRecord, Platform};
use rune::{El, TextStyle, Tx, col, el, row, text};
use rune_kit::Kit;
use std::collections::HashMap;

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
        format!("{:.2} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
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

fn render_task_row(g: &GlassTheme, key: String, task: &DownloadTaskRecord, show_album: bool) -> El {
    let status_color = if task.status == "失败" {
        Some(g.danger)
    } else if task.status == "下载中" || task.status.starts_with("转码") {
        Some(g.warning)
    } else if task.status == "已暂停" {
        Some(g.info)
    } else if task.status.starts_with("已完成") {
        Some(g.success)
    } else {
        None
    };

    let progress_ratio = if task.status.starts_with("已完成") {
        1.0f32
    } else if task.total_bytes > 0 {
        (task.downloaded_bytes as f64 / task.total_bytes as f64).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    let size_label = if task.total_bytes > 0 {
        format!(
            "{} / {} ({:.0}%)",
            fmt_bytes(task.downloaded_bytes),
            fmt_bytes(task.total_bytes),
            progress_ratio * 100.0
        )
    } else if task.downloaded_bytes > 0 {
        fmt_bytes(task.downloaded_bytes)
    } else {
        String::new()
    };

    let mut head = row().w_full().center_y().gap(8.0);
    if show_album {
        head = head.child(glass_badge(g, platform_label(task.platform), Some(g.accent)));
    }
    head = head
        .child(
            text(&task.track_title)
                .font(TextStyle::new(13.0, 600.0))
                .color(g.text_primary)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
        .child(if task.quality_label.is_empty() {
            el()
        } else {
            glass_badge(g, &task.quality_label, None)
        })
        .child(if size_label.is_empty() {
            el()
        } else {
            text(size_label)
                .font(TextStyle::new(11.5, 500.0).features("'tnum' 1"))
                .color(g.text_muted)
        })
        .child(glass_badge(g, &task.status, status_color));

    if task.status == "失败" || task.status == "已停止" {
        let retry_key = task.key.clone();
        head = head.child(
            glass_pill(g, false)
                .key(format!("dl-task-retry-{}", task.key))
                .h(24.0)
                .px(10.0)
                .on_press(move |s: &mut AppState| {
                    s.retry_download_task(&retry_key);
                })
                .child(
                    text("重试")
                        .font(TextStyle::new(11.0, 600.0))
                        .color(g.accent),
                ),
        );
    }

    let mut item_col = col().w_full().gap(6.0).child(head);
    if show_album {
        item_col = item_col.child(
            text(format!("专辑：{}", task.album_title))
                .font(TextStyle::new(11.5, 400.0))
                .color(g.text_muted)
                .truncate()
                .w_full(),
        );
    }

    if task.status == "下载中" || task.status.starts_with("转码") || task.status == "已暂停" {
        let filled = (progress_ratio * 100.0).clamp(4.0, 100.0);
        let remain = (100.0 - filled).max(0.0);
        item_col = item_col.child(
            row()
                .w_full()
                .h(5.0)
                .radius(3.0)
                .fill(g.surface_sunken)
                .child(
                    el().h_full()
                        .grow(filled)
                        .radius(3.0)
                        .fill(if task.status == "已暂停" { g.warning } else { g.accent_solid }),
                )
                .child(el().h_full().grow(remain)),
        );
    }

    if !task.error_msg.trim().is_empty() {
        item_col = item_col.child(
            row()
                .w_full()
                .px(10.0)
                .py(6.0)
                .radius(6.0)
                .fill(g.danger.alpha(0.10))
                .border(1.0, g.danger.alpha(0.28))
                .child(
                    text(format!("错误详情：{}", task.error_msg))
                        .font(TextStyle::new(11.5, 500.0))
                        .color(g.danger)
                        .wrap()
                        .w_full(),
                ),
        );
    }

    glass_row(g, false)
        .key(key)
        .px(12.0)
        .py(9.0)
        .child(item_col)
}

pub fn view(s: &AppState, k: &Kit, g: &GlassTheme) -> El {
    let total = s.download_tasks.len();
    let active_cnt = s
        .download_tasks
        .iter()
        .filter(|t| t.status == "下载中" || t.status.starts_with("转码") || t.status == "已暂停")
        .count();
    let done_cnt = s
        .download_tasks
        .iter()
        .filter(|t| t.status.starts_with("已完成"))
        .count();
    let failed_cnt = s
        .download_tasks
        .iter()
        .filter(|t| t.status == "失败")
        .count();
    let grouped = s.config.downloads_group_by_album;
    let unique_albums: std::collections::HashSet<&str> = s
        .download_tasks
        .iter()
        .map(|t| t.album_key.as_str())
        .collect();
    let all_collapsed = !unique_albums.is_empty()
        && unique_albums
            .iter()
            .all(|k| s.collapsed_download_albums.contains(*k));

    let toolbar = glass_card(g)
        .key("downloads-toolbar")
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
                    text("下载进度")
                        .font(TextStyle::new(16.0, 600.0))
                        .color(g.text_primary),
                )
                .child(glass_badge(
                    g,
                    &format!("进行中 {active_cnt}"),
                    if active_cnt > 0 { Some(g.warning) } else { None },
                ))
                .child(glass_badge(
                    g,
                    &format!("已完成 {done_cnt}"),
                    if done_cnt > 0 { Some(g.success) } else { None },
                ))
                .child(glass_badge(
                    g,
                    &format!("失败 {failed_cnt}"),
                    if failed_cnt > 0 { Some(g.danger) } else { None },
                ))
                .child(el().grow(1.0))
                .child(if failed_cnt > 0 {
                    glass_pill(g, false)
                        .key("downloads-retry-all-failed")
                        .h(30.0)
                        .px(12.0)
                        .on_press(|s: &mut AppState| {
                            s.retry_all_failed_downloads();
                        })
                        .child(
                            text(format!("重试全部失败 ({failed_cnt})"))
                                .font(TextStyle::new(12.0, 600.0))
                                .color(g.accent),
                        )
                } else {
                    el()
                })
                .child(if grouped && !unique_albums.is_empty() {
                    let next_collapse = !all_collapsed;
                    glass_pill(g, false)
                        .key("downloads-toggle-collapse-all")
                        .h(30.0)
                        .px(12.0)
                        .on_press(move |s: &mut AppState| {
                            s.set_all_download_albums_collapsed(next_collapse);
                        })
                        .child(
                            text(if all_collapsed { "全部展开" } else { "全部收起" })
                                .font(TextStyle::new(12.0, 500.0))
                                .color(g.text_primary),
                        )
                } else {
                    el()
                })
                .child(
                    glass_pill(g, grouped)
                        .key("downloads-toggle-group")
                        .h(30.0)
                        .px(12.0)
                        .on_press(|s: &mut AppState| {
                            s.config.downloads_group_by_album = !s.config.downloads_group_by_album;
                            s.worker.save_config_async(s.config.clone());
                        })
                        .child(
                            text(if grouped { "按专辑分组" } else { "平铺列表" })
                                .font(TextStyle::new(12.0, if grouped { 600.0 } else { 500.0 }))
                                .color(if grouped { g.accent_contrast } else { g.text_primary }),
                        ),
                )
                .child(
                    glass_pill(g, false)
                        .key("downloads-open-dir")
                        .h(30.0)
                        .px(12.0)
                        .on_press_tx(|s: &mut AppState, tx: &mut Tx| {
                            s.open_download_dir("", tx);
                        })
                        .child(
                            text("打开下载目录")
                                .font(TextStyle::new(12.0, 500.0))
                                .color(g.text_primary),
                        ),
                )
                .child(
                    glass_pill(g, false)
                        .key("downloads-clear-done")
                        .h(30.0)
                        .px(12.0)
                        .on_press(|s: &mut AppState| {
                            s.download_tasks
                                .retain(|t| !t.status.starts_with("已完成"));
                        })
                        .child(
                            text("清除已完成")
                                .font(TextStyle::new(12.0, 500.0))
                                .color(g.text_primary),
                        ),
                )
                .child(
                    glass_pill(g, false)
                        .key("downloads-clear-all")
                        .h(30.0)
                        .px(12.0)
                        .on_press(|s: &mut AppState| {
                            s.download_tasks.clear();
                        })
                        .child(
                            text("清空记录")
                                .font(TextStyle::new(12.0, 500.0))
                                .color(g.text_secondary),
                        ),
                ),
        );

    let mut list_col = col().w_full().gap(10.0);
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
                            text("在「懒人听书」或「喜马拉雅」中点击「下载选中 / 分区下载 / 全部下载」后，将在此按专辑分组显示每集下载进度，并支持一键暂停、继续或停止下载。")
                                .font(TextStyle::new(12.0, 400.0))
                                .color(g.text_muted)
                                .wrap()
                                .w_full(),
                        ),
                ),
        );
    } else if grouped {
        // 按专辑分组（保持最新活跃专辑在前）
        let mut order: Vec<String> = Vec::new();
        let mut groups: HashMap<String, Vec<&DownloadTaskRecord>> = HashMap::new();
        for task in s.download_tasks.iter().rev() {
            if !groups.contains_key(&task.album_key) {
                order.push(task.album_key.clone());
            }
            groups.entry(task.album_key.clone()).or_default().push(task);
        }

        for (_g_idx, akey) in order.into_iter().enumerate() {
            let Some(tasks) = groups.get(&akey) else { continue };
            let first = tasks[0];
            let g_total = tasks.len();
            let g_done = tasks
                .iter()
                .filter(|t| t.status.starts_with("已完成"))
                .count();
            let g_failed = tasks.iter().filter(|t| t.status == "失败").count();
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
                .gap(8.0)
                .child(
                    glass_pill(g, false)
                        .key(format!("dl-album-collapse-{akey}"))
                        .h(26.0)
                        .px(9.0)
                        .on_press(move |s: &mut AppState| {
                            s.toggle_download_album_collapsed(&akey_collapse);
                        })
                        .child(
                            text(if is_collapsed { "▸ 展开" } else { "▾ 收起" })
                                .font(TextStyle::new(11.5, 500.0))
                                .color(g.text_secondary),
                        ),
                )
                .child(glass_badge(g, platform_label(first.platform), Some(g.accent)))
                .child(
                    text(&first.album_title)
                        .font(TextStyle::new(14.0, 650.0))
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
                    .child(glass_badge(
                        g,
                        &format!("{g_failed} 失败"),
                        Some(g.danger),
                    ))
                    .child(
                        glass_pill(g, false)
                            .key(format!("dl-album-retry-{akey}"))
                            .h(26.0)
                            .px(10.0)
                            .on_press(move |s: &mut AppState| {
                                s.retry_album_failed_downloads(&akey_retry);
                            })
                            .child(
                                text("重试失败")
                                    .font(TextStyle::new(11.5, 600.0))
                                    .color(g.accent),
                            ),
                    );
            }

            if g_active {
                header_row = header_row
                    .child(
                        glass_pill(g, g_paused)
                            .key(format!("dl-album-pause-{akey}"))
                            .h(26.0)
                            .px(11.0)
                            .on_press(move |s: &mut AppState| {
                                s.toggle_album_download_pause(&akey_pause);
                            })
                            .child(
                                text(if g_paused { "继续" } else { "暂停" })
                                    .font(TextStyle::new(11.5, 600.0))
                                    .color(if g_paused { g.accent_contrast } else { g.text_primary }),
                            ),
                    )
                    .child(
                        glass_pill(g, false)
                            .key(format!("dl-album-stop-{akey}"))
                            .h(26.0)
                            .px(11.0)
                            .on_press(move |s: &mut AppState| {
                                s.stop_album_download(&akey_stop);
                            })
                            .child(
                                text("停止")
                                    .font(TextStyle::new(11.5, 600.0))
                                    .color(g.danger),
                            ),
                    );
            }

            header_row = header_row.child(
                glass_pill(g, false)
                    .key(format!("dl-album-open-{akey}"))
                    .h(26.0)
                    .px(10.0)
                    .on_press_tx(move |s: &mut AppState, tx: &mut Tx| {
                        s.open_download_dir(&album_dir_title, tx);
                    })
                    .child(
                        text("打开目录")
                            .font(TextStyle::new(11.5, 500.0))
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
                .padding(12.0)
                .gap(8.0)
                .child(header_row)
                .child(
                    row()
                        .w_full()
                        .h(4.0)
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
                for (t_idx, task) in tasks.iter().enumerate() {
                    group_card = group_card.child(render_task_row(
                        g,
                        format!("dl-g-{akey}-t-{t_idx}"),
                        task,
                        false,
                    ));
                }
            }
            list_col = list_col.child(group_card);
        }
    } else {
        for (idx, task) in s.download_tasks.iter().rev().enumerate() {
            list_col = list_col.child(render_task_row(g, format!("dl-task-{idx}"), task, true));
        }
    }

    let list_card = glass_card(g)
        .key("downloads-list-card")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    text(if grouped { "专辑下载队列" } else { "任务列表" })
                        .font(TextStyle::new(14.0, 600.0))
                        .color(g.text_primary),
                )
                .child(glass_badge(g, &format!("共 {total} 条"), None)),
        )
        .child(scrollable_box("downloads-list-scroll", k, list_col));

    col()
        .key("page-downloads")
        .w_full()
        .h_full()
        .min_h(0.0)
        .gap(12.0)
        .child(toolbar)
        .child(list_card)
}
