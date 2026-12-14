//! 独立「音频转码」页面：支持通用音频互转，以及 QQ 音乐 / 酷狗音乐 / 酷我音乐 / 网易云音乐加密格式一键解密与转码。

use crate::core::converter::{
    CONVERT_FORMAT_OPTIONS, CONVERT_PLATFORM_OPTIONS, QUALITY_OPTIONS, SPEED_OPTIONS,
};
use crate::ui::glass::{GlassTheme, glass_badge, glass_card, glass_pill, glass_row};
use crate::ui::scrollable_box;
use crate::ui::state::{AppState, OpenSelect};
use rune::{El, FileDialogOptions, TextEdit, TextStyle, Tx, col, el, row, text};
use rune_kit::{Kit, Select, SelectAppearance, Spinner, TextInput};

pub fn view(s: &AppState, k: &Kit, g: &GlassTheme, layer: &mut Vec<El>) -> El {
    let conv_fmt_labels: Vec<&str> = CONVERT_FORMAT_OPTIONS.iter().map(|(l, _)| *l).collect();
    let q_labels: Vec<&str> = QUALITY_OPTIONS.iter().map(|(l, _)| *l).collect();
    let s_labels: Vec<&str> = SPEED_OPTIONS.iter().map(|(l, _)| *l).collect();

    let conv_fmt_select = Select::new("conv-format", &conv_fmt_labels)
        .label("目标格式")
        .appearance(SelectAppearance::Field)
        .width(196.0)
        .current(conv_fmt_labels.get(s.convert_format_idx).copied())
        .open(s.open_select == Some(OpenSelect::ConvertFormat))
        .on_toggle(|s: &mut AppState| {
            s.open_select = if s.open_select == Some(OpenSelect::ConvertFormat) {
                None
            } else {
                Some(OpenSelect::ConvertFormat)
            };
        })
        .on_close(|s: &mut AppState| s.open_select = None)
        .on_choose(|s: &mut AppState, val: &str, _: &mut Tx| {
            if let Some(pos) = CONVERT_FORMAT_OPTIONS.iter().position(|(l, _)| *l == val) {
                s.convert_format_idx = pos;
            }
            s.open_select = None;
        })
        .build(k, layer);

    let conv_q_select = Select::new("conv-quality", &q_labels)
        .label("输出码率")
        .appearance(SelectAppearance::Field)
        .width(184.0)
        .current(q_labels.get(s.convert_quality_idx).copied())
        .open(s.open_select == Some(OpenSelect::ConvertQuality))
        .on_toggle(|s: &mut AppState| {
            s.open_select = if s.open_select == Some(OpenSelect::ConvertQuality) {
                None
            } else {
                Some(OpenSelect::ConvertQuality)
            };
        })
        .on_close(|s: &mut AppState| s.open_select = None)
        .on_choose(|s: &mut AppState, val: &str, _: &mut Tx| {
            if let Some(pos) = QUALITY_OPTIONS.iter().position(|(l, _)| *l == val) {
                s.convert_quality_idx = pos;
            }
            s.open_select = None;
        })
        .build(k, layer);

    let conv_s_select = Select::new("conv-speed", &s_labels)
        .label("输出倍速")
        .appearance(SelectAppearance::Field)
        .width(120.0)
        .current(s_labels.get(s.convert_speed_idx).copied())
        .open(s.open_select == Some(OpenSelect::ConvertSpeed))
        .on_toggle(|s: &mut AppState| {
            s.open_select = if s.open_select == Some(OpenSelect::ConvertSpeed) {
                None
            } else {
                Some(OpenSelect::ConvertSpeed)
            };
        })
        .on_close(|s: &mut AppState| s.open_select = None)
        .on_choose(|s: &mut AppState, val: &str, _: &mut Tx| {
            if let Some(pos) = SPEED_OPTIONS.iter().position(|(l, _)| *l == val) {
                s.convert_speed_idx = pos;
            }
            s.open_select = None;
        })
        .build(k, layer);

    let toolbar = glass_card(g)
        .key("convert-toolbar")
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
                    text("音频转码")
                        .font(TextStyle::new(16.0, 600.0))
                        .color(g.text_primary),
                )
                .child(glass_badge(
                    g,
                    if s.convert_running { "转换中" } else { "FFmpeg 就绪" },
                    if s.convert_running { Some(g.warning) } else { Some(g.accent) },
                ))
                .child(el().grow(1.0))
                .child(
                    glass_pill(g, false)
                        .key("convert-open-dir")
                        .h(30.0)
                        .px(12.0)
                        .on_press_tx(|s: &mut AppState, tx: &mut Tx| {
                            let out_dir = s.convert_out_dir_edit.text.trim().to_string();
                            let src_dir = s.convert_dir_edit.text.trim().to_string();
                            let target = if !out_dir.is_empty() { out_dir } else { src_dir };
                            if !target.is_empty() {
                                let _ = tx.open_path(std::path::Path::new(&target));
                            } else {
                                s.open_download_dir("", tx);
                            }
                        })
                        .child(
                            text("打开输出目录")
                                .font(TextStyle::new(12.0, 500.0))
                                .color(g.text_primary),
                        ),
                ),
        );

    let active_plat = s.convert_platform_filter.as_str();
    let active_plat_desc = CONVERT_PLATFORM_OPTIONS
        .iter()
        .find(|(_, k, _)| *k == active_plat)
        .map(|(_, _, d)| *d)
        .unwrap_or(CONVERT_PLATFORM_OPTIONS[0].2);

    let mut plat_pills = row().grow(1.0).min_w(0.0).center_y().gap(6.0);
    for (label, key, _) in CONVERT_PLATFORM_OPTIONS {
        let selected = active_plat == *key;
        let key_str = *key;
        plat_pills = plat_pills.child(
            glass_pill(g, selected)
                .key(format!("convert-plat-{key_str}"))
                .h(28.0)
                .px(11.0)
                .on_press(move |s: &mut AppState| {
                    s.convert_platform_filter = key_str.to_string();
                })
                .child(
                    text(*label)
                        .font(TextStyle::new(12.0, if selected { 600.0 } else { 500.0 }))
                        .color(if selected {
                            g.accent_contrast
                        } else {
                            g.text_primary
                        }),
                ),
        );
    }

    let show_qmc_ekey = active_plat == "all" || active_plat == "qmc";

    let body = col()
        .w_full()
        .gap(14.0)
        .child(
            text("多平台加密解密与音频批量转码")
                .font(TextStyle::new(15.0, 600.0))
                .color(g.text_primary),
        )
        .child(
            text("内置纯 Rust 解密引擎，支持 QQ 音乐 (.mflac/.mgg/.qmc*/.tkm)、酷狗音乐 (.kgm/.kgma/.vpr)、酷我音乐 (.kwm)、网易云音乐 (.ncm) 一键解密还原，并可无缝调用 FFmpeg 转为 M4A / MP3 / FLAC / WAV / WMA / AAC / OGG / OPUS（选择「保持原容器（仅解密）」可无损直出，无需重编码）。")
                .font(TextStyle::new(12.0, 400.0))
                .color(g.text_secondary)
                .wrap()
                .w_full(),
        )
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(10.0)
                        .child(
                            text("来源平台")
                                .font(TextStyle::new(13.0, 500.0))
                                .color(g.text_primary)
                                .w(110.0),
                        )
                        .child(plat_pills),
                )
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(10.0)
                        .child(el().w(110.0))
                        .child(
                            text(format!("当前扫描范围：{active_plat_desc}"))
                                .font(TextStyle::new(11.5, 400.0))
                                .color(g.text_muted)
                                .wrap()
                                .grow(1.0),
                        ),
                ),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .gap(10.0)
                .child(
                    text("源音频目录")
                        .font(TextStyle::new(13.0, 500.0))
                        .color(g.text_primary)
                        .w(110.0),
                )
                .child(
                    TextInput::new(&s.convert_dir_edit)
                        .label("源音频目录")
                        .placeholder("选择包含常规音频或 .mflac / .kgm / .kwm / .ncm 的文件夹")
                        .width(None)
                        .on_edit(|s: &mut AppState| &mut s.convert_dir_edit)
                        .build(k)
                        .grow(1.0)
                        .key("convert-dir-input"),
                )
                .child(
                    glass_pill(g, false)
                        .key("convert-pick-dir")
                        .h(32.0)
                        .px(14.0)
                        .on_press_tx(|_: &mut AppState, tx: &mut Tx| {
                            let opts = FileDialogOptions {
                                title: "选择音频目录".into(),
                                ..Default::default()
                            };
                            tx.open_folder(opts, |s: &mut AppState, res, _| {
                                if let Ok(Some(path)) = res {
                                    let p = path.to_string_lossy().to_string();
                                    s.convert_dir_edit = TextEdit::new(&p);
                                }
                            });
                        })
                        .child(
                            text("选择目录")
                                .font(TextStyle::new(12.0, 500.0))
                                .color(g.text_primary),
                        ),
                ),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .gap(10.0)
                .child(
                    text("输出目录")
                        .font(TextStyle::new(13.0, 500.0))
                        .color(g.text_primary)
                        .w(110.0),
                )
                .child(
                    TextInput::new(&s.convert_out_dir_edit)
                        .label("输出目录")
                        .placeholder("留空默认与输入目录相同，可手动输入或点击右侧选择")
                        .width(None)
                        .on_edit(|s: &mut AppState| &mut s.convert_out_dir_edit)
                        .build(k)
                        .grow(1.0)
                        .key("convert-out-dir-input"),
                )
                .child(
                    glass_pill(g, false)
                        .key("convert-pick-out-dir")
                        .h(32.0)
                        .px(14.0)
                        .on_press_tx(|_: &mut AppState, tx: &mut Tx| {
                            let opts = FileDialogOptions {
                                title: "选择输出目录".into(),
                                ..Default::default()
                            };
                            tx.open_folder(opts, |s: &mut AppState, res, _| {
                                if let Ok(Some(path)) = res {
                                    let p = path.to_string_lossy().to_string();
                                    s.convert_out_dir_edit = TextEdit::new(&p);
                                }
                            });
                        })
                        .child(
                            text("选择目录")
                                .font(TextStyle::new(12.0, 500.0))
                                .color(g.text_primary),
                        ),
                )
                .child(if !s.convert_out_dir_edit.text.trim().is_empty() {
                    glass_pill(g, false)
                        .key("convert-reset-out-dir")
                        .h(32.0)
                        .px(10.0)
                        .on_press(|s: &mut AppState| {
                            s.convert_out_dir_edit = TextEdit::new("");
                        })
                        .child(
                            text("同输入目录")
                                .font(TextStyle::new(11.5, 500.0))
                                .color(g.text_secondary),
                        )
                } else {
                    el()
                }),
        )
        .child(if show_qmc_ekey {
            row()
                .key("convert-qmc-ekey-row")
                .w_full()
                .center_y()
                .gap(10.0)
                .child(
                    text("QQ 音乐 EKey")
                        .font(TextStyle::new(13.0, 500.0))
                        .color(g.text_primary)
                        .w(110.0),
                )
                .child(
                    TextInput::new(&s.convert_qmc_ekey_edit)
                        .label("QQ 音乐 EKey")
                        .placeholder("可选：含内嵌密钥的 .mflac / .mgg / .qmc* 留空自动解密；仅无内嵌密钥的新版文件需填写")
                        .width(None)
                        .on_edit(|s: &mut AppState| &mut s.convert_qmc_ekey_edit)
                        .build(k)
                        .grow(1.0)
                        .key("convert-qmc-ekey-input"),
                )
        } else {
            el()
        })
        .child(
            row()
                .w_full()
                .center_y()
                .gap(10.0)
                .child(
                    text("格式 / 码率 / 倍速")
                        .font(TextStyle::new(13.0, 500.0))
                        .color(g.text_primary)
                        .w(110.0),
                )
                .child(conv_fmt_select)
                .child(conv_q_select)
                .child(conv_s_select)
                .child(
                    glass_pill(g, true)
                        .key("convert-start-btn")
                        .h(32.0)
                        .px(16.0)
                        .on_press(|s: &mut AppState| {
                            if !s.convert_running {
                                s.start_convert_folder();
                            }
                        })
                        .child(
                            text(if s.convert_running { "转换中..." } else { "开始批量转换" })
                                .font(TextStyle::new(12.5, 600.0))
                                .color(g.accent_contrast),
                        ),
                )
                .child(if s.convert_running {
                    Spinner::new().size(14.0).build(k)
                } else {
                    el()
                }),
        )
        .child(
            glass_row(g, false)
                .padding(14.0)
                .child({
                    let mut log_col = col()
                        .w_full()
                        .gap(6.0)
                        .child(
                            row()
                                .w_full()
                                .center_y()
                                .justify_between()
                                .child(
                                    text("转换状态与输出日志")
                                        .font(TextStyle::new(12.5, 600.0))
                                        .color(g.text_primary),
                                )
                                .child(if !s.convert_logs.is_empty() {
                                    glass_pill(g, false)
                                        .key("convert-clear-logs")
                                        .h(24.0)
                                        .px(10.0)
                                        .on_press(|s: &mut AppState| {
                                            s.convert_logs.clear();
                                            s.convert_status.clear();
                                        })
                                        .child(
                                            text("清空日志")
                                                .font(TextStyle::new(11.0, 500.0))
                                                .color(g.text_secondary),
                                        )
                                } else {
                                    el()
                                }),
                        )
                        .child(
                            text(if s.convert_status.trim().is_empty() {
                                "就绪：请选择源音频目录并点击「开始批量转换」".to_string()
                            } else {
                                s.convert_status.clone()
                            })
                            .font(TextStyle::new(12.0, 550.0))
                            .color(if s.convert_status.contains("失败") && !s.convert_status.contains("失败 0") {
                                g.danger
                            } else {
                                g.text_primary
                            })
                            .wrap()
                            .w_full(),
                        );

                    if !s.convert_logs.is_empty() {
                        let mut lines = col()
                            .w_full()
                            .padding(10.0)
                            .gap(4.0)
                            .radius(8.0)
                            .fill(g.surface_sunken);
                        for line in &s.convert_logs {
                            let c = if line.contains("失败") && !line.contains("失败 0") {
                                g.danger
                            } else if line.contains("完成") {
                                g.success
                            } else {
                                g.text_secondary
                            };
                            lines = lines.child(
                                text(line)
                                    .font(TextStyle::new(11.5, 400.0))
                                    .color(c)
                                    .wrap()
                                    .w_full(),
                            );
                        }
                        log_col = log_col.child(lines);
                    }
                    log_col
                }),
        );

    let main_card = glass_card(g)
        .key("convert-main-card")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(20.0)
        .child(scrollable_box("convert-scroll", k, body));

    col()
        .key("page-convert")
        .w_full()
        .h_full()
        .min_h(0.0)
        .gap(12.0)
        .child(toolbar)
        .child(main_card)
}
