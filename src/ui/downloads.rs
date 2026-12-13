//! 独立「下载进度」页面：实时展示全平台下载队列、字节进度条与具体失败错误详情。

use crate::ui::glass::{GlassTheme, glass_badge, glass_card, glass_pill, glass_row};
use crate::ui::scrollable_box;
use crate::ui::state::AppState;
use crate::worker::Platform;
use rune::{El, TextStyle, Tx, col, el, row, text};
use rune_kit::Kit;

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

pub fn view(s: &AppState, k: &Kit, g: &GlassTheme) -> El {
    let total = s.download_tasks.len();
    let active_cnt = s
        .download_tasks
        .iter()
        .filter(|t| t.status == "下载中" || t.status.starts_with("转码"))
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

    let mut list_col = col().w_full().gap(8.0);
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
                            text("在「懒人听书」或「喜马拉雅」中点击「下载选中 / 分区下载 / 全部下载」后，将在此实时显示每集下载进度、文件大小与失败原因详情。")
                                .font(TextStyle::new(12.0, 400.0))
                                .color(g.text_muted)
                                .wrap()
                                .w_full(),
                        ),
                ),
        );
    } else {
        for (idx, task) in s.download_tasks.iter().rev().enumerate() {
            let status_color = if task.status == "失败" {
                Some(g.danger)
            } else if task.status == "下载中" || task.status.starts_with("转码") {
                Some(g.warning)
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

            let mut item_col = col()
                .w_full()
                .gap(6.0)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(8.0)
                        .child(glass_badge(g, platform_label(task.platform), Some(g.accent)))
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
                        .child(glass_badge(g, &task.status, status_color)),
                )
                .child(
                    text(format!("专辑：{}", task.album_title))
                        .font(TextStyle::new(11.5, 400.0))
                        .color(g.text_muted)
                        .truncate()
                        .w_full(),
                );

            if task.status == "下载中" || task.status.starts_with("转码") {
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
                                .fill(g.accent_solid),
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

            list_col = list_col.child(
                glass_row(g, false)
                    .key(format!("dl-task-{idx}"))
                    .px(12.0)
                    .py(10.0)
                    .child(item_col),
            );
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
                    text("任务列表")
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
