//! 设置液态玻璃页面：通用设置（主题、默认保存目录、日志目录、M4A→MP3 转码）、版权与免责声明、关于。

use crate::core::converter::{DOWNLOAD_FORMAT_OPTIONS, normalize_download_format};
use crate::core::logger;
use crate::ui::glass::{GlassTheme, glass_badge, glass_card, glass_pill, glass_row};
use crate::ui::state::{
    AppState, OpenSelect, SettingsCategory, ShortcutAction, format_shortcut_label,
};
use crate::ui::{DISCLAIMER_FULL, scrollable_box, svg_icon, wallpaper_page};
use rune::{ColorScheme, Cursor, El, FileDialogOptions, TextEdit, TextStyle, Tx, col, el, row, text};
use rune_kit::{Kit, Select, SelectAppearance, Spinner, TextInput};

const THEME_OPTIONS: [&str; 3] = ["跟随系统", "亮色", "暗色"];

pub fn view(s: &AppState, k: &Kit, g: &GlassTheme, layer: &mut Vec<El>) -> El {
    let nav = glass_card(g)
        .key("settings-nav")
        .w(188.0)
        .h_full()
        .gap(8.0)
        .child(
            text("系统设置")
                .font(TextStyle::new(14.0, 600.0))
                .color(g.text_primary)
                .px(6.0),
        )
        .child(cat_item(s, g, SettingsCategory::General, "通用设置", "cat-general"))
        .child(cat_item(s, g, SettingsCategory::Environment, "环境检测", "cat-env"))
        .child(cat_item(s, g, SettingsCategory::Wallpaper, "壁纸与外观", "cat-wallpaper"))
        .child(cat_item(s, g, SettingsCategory::Shortcuts, "快捷键与鼠标侧键", "cat-shortcuts"))
        .child(cat_item(s, g, SettingsCategory::Disclaimer, "版权与免责声明", "cat-disclaimer"))
        .child(cat_item(s, g, SettingsCategory::About, "关于本软件", "cat-about"));

    let right_pane = match s.settings_cat {
        SettingsCategory::Wallpaper => el()
            .grow(1.0)
            .min_w(0.0)
            .h_full()
            .min_h(0.0)
            .child(wallpaper_page::view(s, k, g)),
        SettingsCategory::General => glass_card(g)
            .grow(1.0)
            .min_w(0.0)
            .h_full()
            .padding(20.0)
            .child(general_view(s, k, g, layer)),
        SettingsCategory::Environment => glass_card(g)
            .grow(1.0)
            .min_w(0.0)
            .h_full()
            .padding(20.0)
            .child(environment_view(s, k, g)),
        SettingsCategory::Shortcuts => glass_card(g)
            .grow(1.0)
            .min_w(0.0)
            .h_full()
            .padding(20.0)
            .child(shortcuts_view(s, k, g)),
        SettingsCategory::Disclaimer => glass_card(g)
            .grow(1.0)
            .min_w(0.0)
            .h_full()
            .padding(20.0)
            .child(disclaimer_view(s, k, g)),
        SettingsCategory::About => glass_card(g)
            .grow(1.0)
            .min_w(0.0)
            .h_full()
            .padding(20.0)
            .child(about_view(s, k, g)),
    };

    row()
        .key("page-settings")
        .w_full()
        .h_full()
        .min_h(0.0)
        .gap(14.0)
        .child(nav)
        .child(right_pane)
}

fn cat_item(s: &AppState, g: &GlassTheme, cat: SettingsCategory, label: &str, key: &str) -> El {
    let active = s.settings_cat == cat;
    glass_row(g, active)
        .key(key)
        .h(38.0)
        .px(12.0)
        .center_y()
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut AppState| {
            s.settings_cat = cat;
            s.recording_shortcut = None;
            if cat == SettingsCategory::Environment && s.env_report.is_none() && !s.env_checking {
                s.run_env_check();
            }
        })
        .child(
            text(label)
                .font(TextStyle::new(13.0, if active { 600.0 } else { 500.0 }))
                .color(g.text_primary),
        )
}

fn shortcut_row_item(s: &AppState, g: &GlassTheme, action: ShortcutAction) -> El {
    let recording = s.recording_shortcut == Some(action);
    let cur_code = s.shortcut_code(action);
    let display = if recording {
        if action.is_global() {
            "请按下键盘组合键（Esc 取消）".to_string()
        } else {
            "请按下按键或鼠标侧键（Esc 取消）".to_string()
        }
    } else {
        format_shortcut_label(cur_code)
    };
    row()
        .w_full()
        .padding(12.0)
        .gap(12.0)
        .center_y()
        .radius(10.0)
        .fill(g.surface_sunken)
        .border(1.0, if recording { g.accent } else { g.rim_subtle })
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(action.label())
                        .font(TextStyle::new(13.0, 600.0))
                        .color(g.text_primary),
                )
                .child(
                    text(action.desc())
                        .font(TextStyle::new(11.0, 400.0))
                        .color(g.text_muted)
                        .wrap()
                        .w_full(),
                ),
        )
        .child(
            glass_pill(g, recording)
                .key(format!("shortcut-bind-{action:?}"))
                .h(30.0)
                .px(12.0)
                .on_press(move |s: &mut AppState| {
                    if s.recording_shortcut == Some(action) {
                        s.recording_shortcut = None;
                    } else {
                        s.recording_shortcut = Some(action);
                    }
                })
                .child(
                    text(display)
                        .font(TextStyle::new(11.5, 600.0))
                        .color(if recording {
                            g.accent_contrast
                        } else {
                            g.text_primary
                        }),
                ),
        )
        .child(if cur_code.is_empty() {
            el()
        } else {
            glass_pill(g, false)
                .key(format!("shortcut-clear-{action:?}"))
                .h(30.0)
                .px(9.0)
                .on_press(move |s: &mut AppState| {
                    s.set_shortcut(action, String::new());
                })
                .child(
                    text("清空")
                        .font(TextStyle::new(11.0, 500.0))
                        .color(g.text_muted),
                )
        })
}

fn shortcuts_view(s: &AppState, k: &Kit, g: &GlassTheme) -> El {
    let mut list = col().w_full().gap(8.0).pb(8.0);
    list = list.child(
        text("全局快捷键（最小化或后台运行同样生效 · 默认未设置，按需自定义）")
            .font(TextStyle::new(12.0, 650.0))
            .color(g.accent)
            .pt(2.0),
    );
    for action in ShortcutAction::GLOBAL {
        list = list.child(shortcut_row_item(s, g, action));
    }
    list = list.child(
        text("应用内快捷键与鼠标侧键")
            .font(TextStyle::new(12.0, 650.0))
            .color(g.text_secondary)
            .pt(8.0),
    );
    for action in ShortcutAction::LOCAL {
        list = list.child(shortcut_row_item(s, g, action));
    }

    col()
        .key("page-shortcuts")
        .w_full()
        .h_full()
        .min_h(0.0)
        .gap(12.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    col()
                        .gap(2.0)
                        .child(
                            text("快捷键与鼠标侧键设置")
                                .font(TextStyle::new(16.0, 650.0))
                                .color(g.text_primary),
                        )
                        .child(
                            text("点击右侧按键胶囊即可录制自定义键盘组合键或鼠标侧键（前进 / 后退 / 中键）")
                                .font(TextStyle::new(11.5, 400.0))
                                .color(g.text_muted),
                        ),
                )
                .child(
                    glass_pill(g, false)
                        .key("shortcuts-reset-all")
                        .h(30.0)
                        .px(12.0)
                        .on_press(|s: &mut AppState| s.reset_shortcuts())
                        .child(
                            text("恢复全部默认")
                                .font(TextStyle::new(11.5, 500.0))
                                .color(g.text_primary),
                        ),
                ),
        )
        .child(scrollable_box("shortcuts-scroll", k, list))
}

fn general_view(s: &AppState, k: &Kit, g: &GlassTheme, layer: &mut Vec<El>) -> El {
    let theme_idx = match s.appearance {
        ColorScheme::System => 0,
        ColorScheme::Light => 1,
        ColorScheme::Dark => 2,
    };
    let theme_select = Select::new("settings-theme", &THEME_OPTIONS)
        .label("界面主题")
        .appearance(SelectAppearance::Field)
        .width(140.0)
        .current(Some(THEME_OPTIONS[theme_idx]))
        .open(s.open_select == Some(OpenSelect::Theme))
        .on_toggle(|s: &mut AppState| {
            s.open_select = if s.open_select == Some(OpenSelect::Theme) {
                None
            } else {
                Some(OpenSelect::Theme)
            };
        })
        .on_close(|s: &mut AppState| s.open_select = None)
        .on_choose(|s: &mut AppState, val: &str, tx: &mut Tx| {
            let scheme = match val {
                "亮色" => ColorScheme::Light,
                "暗色" => ColorScheme::Dark,
                _ => ColorScheme::System,
            };
            s.set_appearance(scheme, tx);
            s.settings_status = "主题已更新".into();
            s.open_select = None;
        })
        .build(k, layer);

    let dl_fmt_labels: Vec<&str> = DOWNLOAD_FORMAT_OPTIONS.iter().map(|(l, _)| *l).collect();
    let cur_dl_fmt_code = normalize_download_format(&s.config.default_download_format);
    let cur_dl_fmt_label = DOWNLOAD_FORMAT_OPTIONS
        .iter()
        .find(|(_, code)| *code == cur_dl_fmt_code)
        .map(|(l, _)| *l)
        .or_else(|| dl_fmt_labels.first().copied());

    let dl_format_select = Select::new("settings-dl-format", &dl_fmt_labels)
        .label("默认下载格式")
        .appearance(SelectAppearance::Field)
        .width(176.0)
        .current(cur_dl_fmt_label)
        .open(s.open_select == Some(OpenSelect::DownloadFormat))
        .on_toggle(|s: &mut AppState| {
            s.open_select = if s.open_select == Some(OpenSelect::DownloadFormat) {
                None
            } else {
                Some(OpenSelect::DownloadFormat)
            };
        })
        .on_close(|s: &mut AppState| s.open_select = None)
        .on_choose(|s: &mut AppState, val: &str, _: &mut Tx| {
            if let Some((_, code)) = DOWNLOAD_FORMAT_OPTIONS.iter().find(|(l, _)| *l == val) {
                s.config.default_download_format = (*code).to_string();
                s.worker.save_config_async(s.config.clone());
                s.settings_status = format!("默认下载格式已更新：{val}");
            }
            s.open_select = None;
        })
        .build(k, layer);

    let content = col()
        .w_full()
        .gap(16.0)
        .child(
            text("通用设置")
                .font(TextStyle::new(16.0, 600.0))
                .color(g.text_primary),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .gap(12.0)
                .child(text("背景主题").font(TextStyle::new(13.0, 500.0)).color(g.text_primary).w(110.0))
                .child(theme_select),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .gap(10.0)
                .child(text("默认保存目录").font(TextStyle::new(13.0, 500.0)).color(g.text_primary).w(110.0))
                .child(
                    TextInput::new(&s.save_dir_edit)
                        .label("默认保存目录")
                        .placeholder("留空则默认保存到 音乐/有声书")
                        .width(None)
                        .on_edit(|s: &mut AppState| &mut s.save_dir_edit)
                        .build(k)
                        .grow(1.0)
                        .key("settings-save-dir"),
                )
                .child(
                    glass_pill(g, false)
                        .key("settings-browse-dir")
                        .h(32.0)
                        .px(14.0)
                        .on_press_tx(|_: &mut AppState, tx: &mut Tx| {
                            let opts = FileDialogOptions {
                                title: "选择默认保存目录".into(),
                                ..Default::default()
                            };
                            tx.open_folder(opts, |s: &mut AppState, res, _| {
                                if let Ok(Some(path)) = res {
                                    let p = path.to_string_lossy().to_string();
                                    s.save_dir_edit = TextEdit::new(&p);
                                    s.config.save_dir = p;
                                    s.worker.save_config_async(s.config.clone());
                                    s.settings_status = "默认保存目录已更新".into();
                                }
                            });
                        })
                        .child(text("浏览").font(TextStyle::new(12.0, 500.0)).color(g.text_primary)),
                ),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(text("缓存目录 (TMP)").font(TextStyle::new(13.0, 500.0)).color(g.text_primary).w(110.0))
                .child(
                    TextInput::new(&s.cache_dir_edit)
                        .label("缓存目录")
                        .placeholder("留空默认使用软件根目录 tmp/（存放试听缓冲与转码临时文件）")
                        .width(None)
                        .on_edit(|s: &mut AppState| &mut s.cache_dir_edit)
                        .build(k)
                        .grow(1.0)
                        .min_w(0.0)
                        .key("settings-cache-dir"),
                )
                .child(
                    glass_pill(g, false)
                        .key("settings-browse-cache-dir")
                        .h(32.0)
                        .px(12.0)
                        .on_press_tx(|_: &mut AppState, tx: &mut Tx| {
                            let opts = FileDialogOptions {
                                title: "选择缓存目录 (TMP)".into(),
                                ..Default::default()
                            };
                            tx.open_folder(opts, |s: &mut AppState, res, _| {
                                if let Ok(Some(path)) = res {
                                    let p = path.to_string_lossy().to_string();
                                    s.cache_dir_edit = TextEdit::new(&p);
                                    s.config.cache_dir = p;
                                    s.worker.save_config_async(s.config.clone());
                                    s.settings_status = "缓存目录 (TMP) 已更新".into();
                                }
                            });
                        })
                        .child(text("浏览").font(TextStyle::new(12.0, 500.0)).color(g.text_primary)),
                )
                .child(
                    glass_pill(g, false)
                        .key("settings-save-cache-dir")
                        .h(32.0)
                        .px(12.0)
                        .on_press(|s: &mut AppState| {
                            s.config.cache_dir = s.cache_dir_edit.text.trim().to_string();
                            s.worker.save_config_async(s.config.clone());
                            s.settings_status = if s.config.cache_dir.is_empty() {
                                "缓存目录已恢复默认（软件根目录 tmp/）".into()
                            } else {
                                format!("缓存目录已保存：{}", s.config.cache_dir)
                            };
                        })
                        .child(text("保存").font(TextStyle::new(12.0, 500.0)).color(g.text_primary)),
                )
                .child(
                    glass_pill(g, false)
                        .key("settings-open-cache-dir")
                        .h(32.0)
                        .px(12.0)
                        .on_press_tx(|s: &mut AppState, tx: &mut Tx| {
                            s.open_cache_dir(tx);
                        })
                        .child(text("打开缓存目录").font(TextStyle::new(12.0, 500.0)).color(g.text_primary)),
                )
                .child(
                    glass_pill(g, false)
                        .key("settings-clear-cache-dir")
                        .h(32.0)
                        .px(12.0)
                        .on_press(|s: &mut AppState| {
                            s.clear_cache_dir();
                        })
                        .child(text("清空缓存").font(TextStyle::new(12.0, 500.0)).color(g.text_secondary)),
                ),
        )
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(8.0)
                        .child(
                            text("懒人听书间隔")
                                .font(TextStyle::new(13.0, 500.0))
                                .color(g.text_primary)
                                .w(110.0),
                        )
                        .children(
                            [
                                ("0", "无间隔"),
                                ("1", "1 秒"),
                                ("2", "2 秒"),
                                ("3", "3 秒"),
                                ("random", "随机 1~3 秒"),
                            ]
                            .into_iter()
                            .map(|(val, label)| {
                                let active = s.config.lrts_download_delay == val
                                    || (s.config.lrts_download_delay.is_empty() && val == "random");
                                let val_owned = val.to_string();
                                let label_owned = label.to_string();
                                glass_pill(g, active)
                                    .key(format!("settings-lrts-dl-delay-{val}"))
                                    .h(30.0)
                                    .px(12.0)
                                    .on_press(move |s: &mut AppState| {
                                        s.config.lrts_download_delay = val_owned.clone();
                                        s.worker.save_config_async(s.config.clone());
                                        s.settings_status = format!("懒人听书下载间隔已设为：{label_owned}");
                                    })
                                    .child(
                                        text(label)
                                            .font(TextStyle::new(12.0, if active { 600.0 } else { 500.0 }))
                                            .color(if active { g.accent_contrast } else { g.text_primary }),
                                    )
                            }),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(8.0)
                        .child(
                            text("喜马拉雅间隔")
                                .font(TextStyle::new(13.0, 500.0))
                                .color(g.text_primary)
                                .w(110.0),
                        )
                        .children(
                            [
                                ("0", "无间隔（默认）"),
                                ("1", "1 秒"),
                                ("2", "2 秒"),
                                ("3", "3 秒"),
                                ("random", "随机 1~3 秒"),
                            ]
                            .into_iter()
                            .map(|(val, label)| {
                                let active = s.config.ximalaya_download_delay == val
                                    || (s.config.ximalaya_download_delay.is_empty() && val == "0");
                                let val_owned = val.to_string();
                                let label_owned = label.to_string();
                                glass_pill(g, active)
                                    .key(format!("settings-xm-dl-delay-{val}"))
                                    .h(30.0)
                                    .px(12.0)
                                    .on_press(move |s: &mut AppState| {
                                        s.config.ximalaya_download_delay = val_owned.clone();
                                        s.worker.save_config_async(s.config.clone());
                                        s.settings_status = format!("喜马拉雅下载间隔已设为：{label_owned}");
                                    })
                                    .child(
                                        text(label)
                                            .font(TextStyle::new(12.0, if active { 600.0 } else { 500.0 }))
                                            .color(if active { g.accent_contrast } else { g.text_primary }),
                                    )
                            }),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(8.0)
                        .child(
                            text("起点听书间隔")
                                .font(TextStyle::new(13.0, 500.0))
                                .color(g.text_primary)
                                .w(110.0),
                        )
                        .children(
                            [
                                ("0", "无间隔"),
                                ("1", "1 秒"),
                                ("2", "2 秒"),
                                ("3", "3 秒"),
                                ("random", "随机 1~3 秒"),
                            ]
                            .into_iter()
                            .map(|(val, label)| {
                                let active = s.config.qidian_download_delay == val
                                    || (s.config.qidian_download_delay.is_empty() && val == "random");
                                let val_owned = val.to_string();
                                let label_owned = label.to_string();
                                glass_pill(g, active)
                                    .key(format!("settings-qd-dl-delay-{val}"))
                                    .h(30.0)
                                    .px(12.0)
                                    .on_press(move |s: &mut AppState| {
                                        s.config.qidian_download_delay = val_owned.clone();
                                        s.worker.save_config_async(s.config.clone());
                                        s.settings_status = format!("起点听书下载间隔已设为：{label_owned}");
                                    })
                                    .child(
                                        text(label)
                                            .font(TextStyle::new(12.0, if active { 600.0 } else { 500.0 }))
                                            .color(if active { g.accent_contrast } else { g.text_primary }),
                                    )
                            }),
                        ),
                )
                .child(
                    text("各平台独立配置下载间隔：喜马拉雅凭据有效期较短默认「无间隔」；懒人听书与起点听书默认「随机 1~3 秒」降低风控概率")
                        .font(TextStyle::new(11.5, 400.0))
                        .color(g.text_muted)
                        .pl(118.0),
                ),
        )
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(8.0)
                        .child(
                            text("懒人听书并发")
                                .font(TextStyle::new(13.0, 500.0))
                                .color(g.text_primary)
                                .w(110.0),
                        )
                        .children([1usize, 2, 3, 4, 6, 8].into_iter().map(|n| {
                            let cur = s.config.lrts_download_concurrency.clamp(1, 8);
                            let active = cur == n;
                            let label = if n == 1 {
                                "1（串行）".to_string()
                            } else if n == 2 {
                                "2（默认）".to_string()
                            } else {
                                format!("{n} 并发")
                            };
                            let label_owned = label.clone();
                            glass_pill(g, active)
                                .key(format!("settings-lrts-conc-{n}"))
                                .h(30.0)
                                .px(12.0)
                                .on_press(move |s: &mut AppState| {
                                    s.config.lrts_download_concurrency = n;
                                    s.worker.save_config_async(s.config.clone());
                                    s.settings_status = format!("懒人听书同时下载数已设为：{label_owned}");
                                })
                                .child(
                                    text(label)
                                        .font(TextStyle::new(12.0, if active { 600.0 } else { 500.0 }))
                                        .color(if active { g.accent_contrast } else { g.text_primary }),
                                )
                        })),
                )
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(8.0)
                        .child(
                            text("喜马拉雅并发")
                                .font(TextStyle::new(13.0, 500.0))
                                .color(g.text_primary)
                                .w(110.0),
                        )
                        .children([1usize, 2, 3, 4, 6, 8].into_iter().map(|n| {
                            let cur = s.config.ximalaya_download_concurrency.clamp(1, 8);
                            let active = cur == n;
                            let label = if n == 1 {
                                "1（串行）".to_string()
                            } else if n == 4 {
                                "4（默认）".to_string()
                            } else {
                                format!("{n} 并发")
                            };
                            let label_owned = label.clone();
                            glass_pill(g, active)
                                .key(format!("settings-xm-conc-{n}"))
                                .h(30.0)
                                .px(12.0)
                                .on_press(move |s: &mut AppState| {
                                    s.config.ximalaya_download_concurrency = n;
                                    s.worker.save_config_async(s.config.clone());
                                    s.settings_status = format!("喜马拉雅同时下载数已设为：{label_owned}");
                                })
                                .child(
                                    text(label)
                                        .font(TextStyle::new(12.0, if active { 600.0 } else { 500.0 }))
                                        .color(if active { g.accent_contrast } else { g.text_primary }),
                                )
                        })),
                )
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(8.0)
                        .child(
                            text("起点听书并发")
                                .font(TextStyle::new(13.0, 500.0))
                                .color(g.text_primary)
                                .w(110.0),
                        )
                        .children([1usize, 2, 3, 4, 6, 8].into_iter().map(|n| {
                            let cur = s.config.qidian_download_concurrency.clamp(1, 8);
                            let active = cur == n;
                            let label = if n == 1 {
                                "1（串行）".to_string()
                            } else if n == 2 {
                                "2（默认）".to_string()
                            } else {
                                format!("{n} 并发")
                            };
                            let label_owned = label.clone();
                            glass_pill(g, active)
                                .key(format!("settings-qd-conc-{n}"))
                                .h(30.0)
                                .px(12.0)
                                .on_press(move |s: &mut AppState| {
                                    s.config.qidian_download_concurrency = n;
                                    s.worker.save_config_async(s.config.clone());
                                    s.settings_status = format!("起点听书同时下载数已设为：{label_owned}");
                                })
                                .child(
                                    text(label)
                                        .font(TextStyle::new(12.0, if active { 600.0 } else { 500.0 }))
                                        .color(if active { g.accent_contrast } else { g.text_primary }),
                                )
                        })),
                )
                .child(
                    text("各平台独立配置同时下载数量（1~8）：喜马拉雅默认 4 并发以充分利用短效凭据；若触发平台频控可调低至 1~2 并发")
                        .font(TextStyle::new(11.5, 400.0))
                        .color(g.text_muted)
                        .pl(118.0),
                ),
        )
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(8.0)
                        .child(
                            text("懒人听书降级")
                                .font(TextStyle::new(13.0, 500.0))
                                .color(g.text_primary)
                                .w(110.0),
                        )
                        .child({
                            let active = s.config.lrts_auto_downgrade;
                            glass_pill(g, active)
                                .key("settings-lrts-downgrade-on")
                                .h(30.0)
                                .px(14.0)
                                .on_press(|s: &mut AppState| {
                                    s.config.lrts_auto_downgrade = true;
                                    s.worker.save_config_async(s.config.clone());
                                    s.settings_status = "已开启懒人听书音质自动降级".into();
                                })
                                .child(
                                    text("自动降级")
                                        .font(TextStyle::new(12.0, if active { 600.0 } else { 500.0 }))
                                        .color(if active { g.accent_contrast } else { g.text_primary }),
                                )
                        })
                        .child({
                            let active = !s.config.lrts_auto_downgrade;
                            glass_pill(g, active)
                                .key("settings-lrts-downgrade-off")
                                .h(30.0)
                                .px(14.0)
                                .on_press(|s: &mut AppState| {
                                    s.config.lrts_auto_downgrade = false;
                                    s.worker.save_config_async(s.config.clone());
                                    s.settings_status = "已关闭懒人听书音质自动降级".into();
                                })
                                .child(
                                    text("不降级")
                                        .font(TextStyle::new(12.0, if active { 600.0 } else { 500.0 }))
                                        .color(if active { g.accent_contrast } else { g.text_primary }),
                                )
                        }),
                )
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(8.0)
                        .child(
                            text("喜马拉雅降级")
                                .font(TextStyle::new(13.0, 500.0))
                                .color(g.text_primary)
                                .w(110.0),
                        )
                        .child({
                            let active = s.config.ximalaya_auto_downgrade;
                            glass_pill(g, active)
                                .key("settings-xm-downgrade-on")
                                .h(30.0)
                                .px(14.0)
                                .on_press(|s: &mut AppState| {
                                    s.config.ximalaya_auto_downgrade = true;
                                    s.worker.save_config_async(s.config.clone());
                                    s.settings_status = "已开启喜马拉雅音质自动降级".into();
                                })
                                .child(
                                    text("自动降级")
                                        .font(TextStyle::new(12.0, if active { 600.0 } else { 500.0 }))
                                        .color(if active { g.accent_contrast } else { g.text_primary }),
                                )
                        })
                        .child({
                            let active = !s.config.ximalaya_auto_downgrade;
                            glass_pill(g, active)
                                .key("settings-xm-downgrade-off")
                                .h(30.0)
                                .px(14.0)
                                .on_press(|s: &mut AppState| {
                                    s.config.ximalaya_auto_downgrade = false;
                                    s.worker.save_config_async(s.config.clone());
                                    s.settings_status = "已关闭喜马拉雅音质自动降级（保留最高音质/XM）".into();
                                })
                                .child(
                                    text("不降级（默认）")
                                        .font(TextStyle::new(12.0, if active { 600.0 } else { 500.0 }))
                                        .color(if active { g.accent_contrast } else { g.text_primary }),
                                )
                        }),
                )
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(8.0)
                        .child(
                            text("起点听书降级")
                                .font(TextStyle::new(13.0, 500.0))
                                .color(g.text_primary)
                                .w(110.0),
                        )
                        .child({
                            let active = s.config.qidian_auto_downgrade;
                            glass_pill(g, active)
                                .key("settings-qd-downgrade-on")
                                .h(30.0)
                                .px(14.0)
                                .on_press(|s: &mut AppState| {
                                    s.config.qidian_auto_downgrade = true;
                                    s.worker.save_config_async(s.config.clone());
                                    s.settings_status = "已开启起点听书音质自动降级".into();
                                })
                                .child(
                                    text("自动降级")
                                        .font(TextStyle::new(12.0, if active { 600.0 } else { 500.0 }))
                                        .color(if active { g.accent_contrast } else { g.text_primary }),
                                )
                        })
                        .child({
                            let active = !s.config.qidian_auto_downgrade;
                            glass_pill(g, active)
                                .key("settings-qd-downgrade-off")
                                .h(30.0)
                                .px(14.0)
                                .on_press(|s: &mut AppState| {
                                    s.config.qidian_auto_downgrade = false;
                                    s.worker.save_config_async(s.config.clone());
                                    s.settings_status = "已关闭起点听书音质自动降级".into();
                                })
                                .child(
                                    text("不降级")
                                        .font(TextStyle::new(12.0, if active { 600.0 } else { 500.0 }))
                                        .color(if active { g.accent_contrast } else { g.text_primary }),
                                )
                        }),
                )
                .child(
                    text("各平台独立控制：开启「自动降级」时遇到加密音频（如 .mgg/.xm）或无权限音质会自动降级到普通音质；喜马拉雅默认关闭降级并优先下载最高音质（支持后续转换 XM 文件）。")
                        .font(TextStyle::new(11.5, 400.0))
                        .color(g.text_muted)
                        .wrap()
                        .w_full()
                        .pl(118.0),
                ),
        )
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(12.0)
                        .child(
                            text("默认下载格式")
                                .font(TextStyle::new(13.0, 500.0))
                                .color(g.text_primary)
                                .w(110.0),
                        )
                        .child(dl_format_select),
                )
                .child(
                    text("下载喜马拉雅、懒人听书等平台音频后，自动通过 FFmpeg 转为所选格式（MP3 / M4A / FLAC / WAV / WMA / AAC / OGG / OPUS）并清理原临时文件；选「原格式」则直接保存不转码。")
                        .font(TextStyle::new(11.5, 400.0))
                        .color(g.text_muted)
                        .wrap()
                        .w_full()
                        .pl(118.0),
                ),
        )
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(8.0)
                        .child(
                            text("下载进度展示")
                                .font(TextStyle::new(13.0, 500.0))
                                .color(g.text_primary)
                                .w(110.0),
                        )
                        .child({
                            let active = s.config.downloads_group_by_album;
                            glass_pill(g, active)
                                .key("settings-dl-group-album")
                                .h(30.0)
                                .px(14.0)
                                .on_press(|s: &mut AppState| {
                                    s.config.downloads_group_by_album = true;
                                    s.worker.save_config_async(s.config.clone());
                                    s.settings_status = "下载进度已设为按专辑分组展示".into();
                                })
                                .child(
                                    text("按专辑分组（默认）")
                                        .font(TextStyle::new(12.0, if active { 600.0 } else { 500.0 }))
                                        .color(if active { g.accent_contrast } else { g.text_primary }),
                                )
                        })
                        .child({
                            let active = !s.config.downloads_group_by_album;
                            glass_pill(g, active)
                                .key("settings-dl-group-flat")
                                .h(30.0)
                                .px(14.0)
                                .on_press(|s: &mut AppState| {
                                    s.config.downloads_group_by_album = false;
                                    s.worker.save_config_async(s.config.clone());
                                    s.settings_status = "下载进度已设为平铺任务列表".into();
                                })
                                .child(
                                    text("平铺列表")
                                        .font(TextStyle::new(12.0, if active { 600.0 } else { 500.0 }))
                                        .color(if active { g.accent_contrast } else { g.text_primary }),
                                )
                        }),
                )
                .child(
                    text("开启「按专辑分组」后，下载进度页会按所属专辑聚合任务，并支持针对单个专辑一键暂停、继续或停止下载。")
                        .font(TextStyle::new(11.5, 400.0))
                        .color(g.text_muted)
                        .wrap()
                        .w_full()
                        .pl(118.0),
                ),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .gap(10.0)
                .child(
                    glass_pill(g, true)
                        .key("settings-save-btn")
                        .h(32.0)
                        .px(16.0)
                        .on_press(|s: &mut AppState| {
                            s.config.save_dir = s.save_dir_edit.text.trim().to_string();
                            s.worker.save_config_async(s.config.clone());
                            s.settings_status = "设置已保存".into();
                        })
                        .child(text("保存设置").font(TextStyle::new(12.5, 600.0)).color(g.accent_contrast)),
                )
                .child(
                    glass_pill(g, false)
                        .key("settings-open-logs")
                        .h(32.0)
                        .px(14.0)
                        .on_press_tx(|_: &mut AppState, tx: &mut Tx| {
                            let dir = logger::log_dir();
                            let _ = tx.open_path(&dir);
                        })
                        .child(text("打开日志目录").font(TextStyle::new(12.0, 500.0)).color(g.text_primary)),
                )
                .child(
                    text(&s.settings_status)
                        .font(TextStyle::new(12.0, 400.0))
                        .color(g.text_secondary),
                ),
        );

    scrollable_box("settings-general-scroll", k, content)
}

fn disclaimer_view(s: &AppState, k: &Kit, g: &GlassTheme) -> El {
    let ack_text = if s.config.disclaimer_acked {
        "首次启动声明：已确认"
    } else {
        "首次启动声明：尚未确认"
    };
    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .gap(10.0)
        .child(
            text("版权与免责声明")
                .font(TextStyle::new(16.0, 600.0))
                .color(g.text_primary),
        )
        .child(text(ack_text).font(TextStyle::new(12.0, 400.0)).color(g.text_secondary))
        .child(scrollable_box(
            "disclaimer-scroll",
            k,
            text(DISCLAIMER_FULL)
                .font(TextStyle::new(13.0, 400.0))
                .color(g.text_primary)
                .wrap()
                .selectable(true)
                .selection_color(k.selection())
                .w_full(),
        ))
}

fn about_view(s: &AppState, k: &Kit, g: &GlassTheme) -> El {
    let about_icon = s.icons.as_ref().map(|i| &i.about);
    let mut content = col()
        .w_full()
        .gap(14.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    row()
                        .center_y()
                        .gap(8.0)
                        .child(svg_icon(about_icon, 22.0, "i", k))
                        .child(
                            text("关于本软件")
                                .font(TextStyle::new(16.0, 600.0))
                                .color(g.text_primary),
                        ),
                )
                .child(
                    row()
                        .center_y()
                        .gap(8.0)
                        .child(if s.update_checking {
                            Spinner::new().size(14.0).build(k)
                        } else {
                            el()
                        })
                        .child(
                            glass_pill(g, true)
                                .key("about-check-update-btn")
                                .h(30.0)
                                .px(14.0)
                                .on_press(|s: &mut AppState| s.check_for_updates())
                                .child(
                                    text(if s.update_checking { "检查中..." } else { "检查更新" })
                                        .font(TextStyle::new(12.0, 600.0))
                                        .color(g.accent_contrast),
                                ),
                        )
                        .child(
                            glass_pill(g, false)
                                .key("about-open-releases-btn")
                                .h(30.0)
                                .px(12.0)
                                .on_press_tx(|_: &mut AppState, tx: &mut Tx| {
                                    let _ = tx.open_url(
                                        "https://github.com/luanshang/AudioBook-Downloader/releases",
                                    );
                                })
                                .child(
                                    text("发布页面")
                                        .font(TextStyle::new(12.0, 500.0))
                                        .color(g.text_primary),
                                ),
                        ),
                ),
        )
        .child(
            text("有声书下载器 · 液态玻璃版")
                .font(TextStyle::new(22.0, 600.0))
                .color(g.text_primary),
        )
        .child(
            text(concat!("当前版本 v", env!("CARGO_PKG_VERSION"), "（Rust + Rune 原生 GPU 渲染 · 无边框液态玻璃 UI）"))
                .font(TextStyle::new(13.0, 400.0))
                .color(g.text_secondary),
        );

    if let Some(info) = &s.update_info {
        let rel_url = info.release_url.clone();
        let lite_url = info.lite_download_url.clone();
        let full_url = info.full_download_url.clone();
        let mut update_col = col()
            .w_full()
            .gap(8.0)
            .child(
                row()
                    .w_full()
                    .center_y()
                    .gap(8.0)
                    .child(glass_badge(
                        g,
                        if info.has_update {
                            "发现新版本"
                        } else {
                            "已是最新"
                        },
                        Some(if info.has_update { g.accent } else { g.success }),
                    ))
                    .child(
                        text(if info.published_at.is_empty() {
                            format!("远程最新：v{}", info.latest_version)
                        } else {
                            format!("远程最新：v{}（{}）", info.latest_version, info.published_at)
                        })
                        .font(TextStyle::new(13.0, 600.0))
                        .color(g.text_primary)
                        .grow(1.0),
                    )
                    .child(
                        glass_pill(g, info.has_update)
                            .key("about-open-latest-release")
                            .h(26.0)
                            .px(11.0)
                            .on_press_tx(move |_: &mut AppState, tx: &mut Tx| {
                                let _ = tx.open_url(&rel_url);
                            })
                            .child(
                                text("前往下载")
                                    .font(TextStyle::new(11.5, 600.0))
                                    .color(if info.has_update { g.accent_contrast } else { g.text_primary }),
                            ),
                    ),
            );
        if !lite_url.is_empty() || !full_url.is_empty() {
            let mut dl_row = row().w_full().center_y().gap(8.0);
            if !lite_url.is_empty() {
                dl_row = dl_row.child(
                    glass_pill(g, false)
                        .key("about-dl-lite")
                        .h(26.0)
                        .px(10.0)
                        .on_press_tx(move |_: &mut AppState, tx: &mut Tx| {
                            let _ = tx.open_url(&lite_url);
                        })
                        .child(
                            text("直链下载轻量版")
                                .font(TextStyle::new(11.5, 500.0))
                                .color(g.text_primary),
                        ),
                );
            }
            if !full_url.is_empty() {
                dl_row = dl_row.child(
                    glass_pill(g, false)
                        .key("about-dl-full")
                        .h(26.0)
                        .px(10.0)
                        .on_press_tx(move |_: &mut AppState, tx: &mut Tx| {
                            let _ = tx.open_url(&full_url);
                        })
                        .child(
                            text("直链下载完整版 (含 FFmpeg)")
                                .font(TextStyle::new(11.5, 500.0))
                                .color(g.text_primary),
                        ),
                );
            }
            update_col = update_col.child(dl_row);
        }
        if !info.release_notes.is_empty() {
            let preview: String = info.release_notes.chars().take(360).collect();
            update_col = update_col.child(
                text(preview)
                    .font(TextStyle::new(11.5, 400.0))
                    .color(g.text_secondary)
                    .wrap()
                    .w_full(),
            );
        }
        content = content.child(glass_row(g, false).padding(14.0).child(update_col));
    } else if !s.update_status.trim().is_empty() {
        content = content.child(
            glass_row(g, false).padding(12.0).child(
                text(&s.update_status)
                    .font(TextStyle::new(12.0, 500.0))
                    .color(g.text_secondary)
                    .wrap()
                    .w_full(),
            ),
        );
    }

    content = content
        .child(text("支持平台与特性").font(TextStyle::new(14.0, 600.0)).color(g.text_primary))
        .child(
            text("懒人听书（Web / 微信 / App）、喜马拉雅（PC 客户端抓包 / 扫码 / 临时缓冲转码播放）、起点听书（网页 / App）；支持无边框液态玻璃界面、3D 拟真书架、多线程并发下载、紧凑队列表格、自定义动态/视频壁纸与 FFmpeg 音频转码。")
                .font(TextStyle::new(13.0, 400.0))
                .color(g.text_secondary)
                .wrap()
                .w_full(),
        )
        .child(
            text("本软件仅提供网络资料检索、播放和下载工具。请遵守相关法律法规、平台规则及版权要求，仅在获得合法授权的范围内使用。")
                .font(TextStyle::new(12.0, 400.0))
                .color(g.text_muted)
                .wrap()
                .w_full(),
        );

    scrollable_box("settings-about-scroll", k, content)
}

fn environment_view(s: &AppState, k: &Kit, g: &GlassTheme) -> El {
    let report = s.env_report.as_ref();
    let ffmpeg_ok = report.map(|r| r.ffmpeg_ok).unwrap_or(false);
    let ffmpeg_status_label = if s.env_checking {
        "检测中..."
    } else if report.is_none() {
        "未检测"
    } else if ffmpeg_ok {
        "已就绪"
    } else {
        "缺失 / 不可用"
    };
    let ffmpeg_badge_color = if s.env_checking || report.is_none() {
        Some(g.warning)
    } else if ffmpeg_ok {
        Some(g.success)
    } else {
        Some(g.danger)
    };

    let mut content = col()
        .w_full()
        .gap(14.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    col()
                        .gap(3.0)
                        .child(
                            text("环境检测与依赖管理")
                                .font(TextStyle::new(16.0, 600.0))
                                .color(g.text_primary),
                        )
                        .child(
                            text("检测 FFmpeg 音频转码引擎及关键本地目录权限，支持手动指定、自动检测与一键下载安装")
                                .font(TextStyle::new(12.0, 400.0))
                                .color(g.text_muted),
                        ),
                )
                .child(
                    row()
                        .center_y()
                        .gap(8.0)
                        .child(if s.env_checking || s.env_downloading_ffmpeg {
                            Spinner::new().size(14.0).build(k)
                        } else {
                            el()
                        })
                        .child(
                            glass_pill(g, false)
                                .key("env-recheck-btn")
                                .h(30.0)
                                .px(14.0)
                                .on_press(|s: &mut AppState| {
                                    if !s.env_checking {
                                        s.run_env_check();
                                    }
                                })
                                .child(
                                    text(if s.env_checking { "检测中..." } else { "重新检测" })
                                        .font(TextStyle::new(12.0, 600.0))
                                        .color(g.text_primary),
                                ),
                        ),
                ),
        )
        // FFmpeg 核心依赖卡片
        .child(
            glass_row(g, false)
                .padding(16.0)
                .child(
                    col()
                        .w_full()
                        .gap(12.0)
                        .child(
                            row()
                                .w_full()
                                .center_y()
                                .gap(8.0)
                                .child(
                                    text("FFmpeg 音频转码引擎")
                                        .font(TextStyle::new(14.0, 650.0))
                                        .color(g.text_primary),
                                )
                                .child(glass_badge(g, ffmpeg_status_label, ffmpeg_badge_color))
                                .child(if let Some(r) = report {
                                    glass_badge(g, &r.ffmpeg_source, None)
                                } else {
                                    el()
                                }),
                        )
                        .child(
                            text(if let Some(r) = report {
                                if r.ffmpeg_ok {
                                    format!("当前版本：{}\n解析路径：{}", r.ffmpeg_version, r.ffmpeg_path)
                                } else {
                                    format!("未检测到可用 FFmpeg（{}）。缺少 FFmpeg 时不影响直接下载原格式音频，但「音频转码」与「下载后自动转码」将不可用。", r.ffmpeg_path)
                                }
                            } else {
                                "点击右上角「重新检测」检查本机 FFmpeg 环境。".to_string()
                            })
                            .font(TextStyle::new(12.0, 400.0))
                            .color(if ffmpeg_ok { g.text_secondary } else { g.text_muted })
                            .wrap()
                            .w_full(),
                        )
                        .child(
                            row()
                                .w_full()
                                .center_y()
                                .gap(8.0)
                                .child(
                                    text("FFmpeg 路径")
                                        .font(TextStyle::new(12.5, 500.0))
                                        .color(g.text_primary)
                                        .w(92.0),
                                )
                                .child(
                                    TextInput::new(&s.env_ffmpeg_edit)
                                        .label("FFmpeg 路径")
                                        .placeholder("留空自动检测，或选择/输入 ffmpeg.exe 完整路径")
                                        .width(None)
                                        .on_edit(|s: &mut AppState| &mut s.env_ffmpeg_edit)
                                        .build(k)
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .key("env-ffmpeg-input"),
                                )
                                .child(
                                    glass_pill(g, false)
                                        .key("env-ffmpeg-browse")
                                        .h(32.0)
                                        .px(12.0)
                                        .on_press_tx(|_: &mut AppState, tx: &mut Tx| {
                                            let opts = FileDialogOptions {
                                                title: "选择 ffmpeg.exe".into(),
                                                filters: vec![("可执行文件".into(), vec!["exe".into()])],
                                                ..Default::default()
                                            };
                                            tx.open_file(opts, |s: &mut AppState, res, _| {
                                                if let Ok(Some(path)) = res {
                                                    let p = path.to_string_lossy().to_string();
                                                    s.env_ffmpeg_edit = TextEdit::new(&p);
                                                    s.save_ffmpeg_path();
                                                }
                                            });
                                        })
                                        .child(
                                            text("浏览")
                                                .font(TextStyle::new(12.0, 500.0))
                                                .color(g.text_primary),
                                        ),
                                )
                                .child(
                                    glass_pill(g, false)
                                        .key("env-ffmpeg-save")
                                        .h(32.0)
                                        .px(12.0)
                                        .on_press(|s: &mut AppState| s.save_ffmpeg_path())
                                        .child(
                                            text("保存")
                                                .font(TextStyle::new(12.0, 600.0))
                                                .color(g.text_primary),
                                        ),
                                ),
                        )
                        .child(
                            row()
                                .w_full()
                                .center_y()
                                .gap(8.0)
                                .pl(100.0)
                                .child(
                                    glass_pill(g, false)
                                        .key("env-ffmpeg-autodetect")
                                        .h(30.0)
                                        .px(12.0)
                                        .on_press(|s: &mut AppState| s.auto_detect_ffmpeg())
                                        .child(
                                            text("自动检测路径")
                                                .font(TextStyle::new(12.0, 500.0))
                                                .color(g.text_primary),
                                        ),
                                )
                                .child(
                                    glass_pill(g, true)
                                        .key("env-ffmpeg-download")
                                        .h(30.0)
                                        .px(14.0)
                                        .on_press(|s: &mut AppState| s.start_download_ffmpeg())
                                        .child(
                                            text(if s.env_downloading_ffmpeg {
                                                "正在下载安装..."
                                            } else {
                                                "自动下载 FFmpeg"
                                            })
                                            .font(TextStyle::new(12.0, 600.0))
                                            .color(g.accent_contrast),
                                        ),
                                )
                                .child(if !s.config.ffmpeg_path.is_empty() {
                                    glass_pill(g, false)
                                        .key("env-ffmpeg-clear")
                                        .h(30.0)
                                        .px(10.0)
                                        .on_press(|s: &mut AppState| {
                                            s.env_ffmpeg_edit = TextEdit::new("");
                                            s.save_ffmpeg_path();
                                        })
                                        .child(
                                            text("恢复自动")
                                                .font(TextStyle::new(11.5, 500.0))
                                                .color(g.text_secondary),
                                        )
                                } else {
                                    el()
                                }),
                        ),
                ),
        );

    // 关键目录权限检测卡片
    if let Some(r) = report {
        let cfg_dir_open = r.config_dir.clone();
        let dl_dir_open = r.download_dir.clone();
        content = content.child(
            glass_row(g, false)
                .padding(16.0)
                .child(
                    col()
                        .w_full()
                        .gap(10.0)
                        .child(
                            text("本地目录与写入权限")
                                .font(TextStyle::new(14.0, 650.0))
                                .color(g.text_primary),
                        )
                        .child(
                            row()
                                .w_full()
                                .center_y()
                                .gap(8.0)
                                .child(
                                    text("配置目录")
                                        .font(TextStyle::new(12.5, 500.0))
                                        .color(g.text_primary)
                                        .w(72.0),
                                )
                                .child(glass_badge(
                                    g,
                                    if r.config_writable { "可写" } else { "不可写" },
                                    Some(if r.config_writable { g.success } else { g.danger }),
                                ))
                                .child(
                                    text(&r.config_dir)
                                        .font(TextStyle::new(11.5, 400.0))
                                        .color(g.text_muted)
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .truncate(),
                                )
                                .child(
                                    glass_pill(g, false)
                                        .key("env-open-cfg-dir")
                                        .h(26.0)
                                        .px(10.0)
                                        .on_press_tx(move |_: &mut AppState, tx: &mut Tx| {
                                            let _ = tx.open_path(std::path::Path::new(&cfg_dir_open));
                                        })
                                        .child(
                                            text("打开")
                                                .font(TextStyle::new(11.5, 500.0))
                                                .color(g.text_secondary),
                                        ),
                                ),
                        )
                        .child(
                            row()
                                .w_full()
                                .center_y()
                                .gap(8.0)
                                .child(
                                    text("下载目录")
                                        .font(TextStyle::new(12.5, 500.0))
                                        .color(g.text_primary)
                                        .w(72.0),
                                )
                                .child(glass_badge(
                                    g,
                                    if r.download_writable { "可写" } else { "不可写" },
                                    Some(if r.download_writable { g.success } else { g.danger }),
                                ))
                                .child(
                                    text(&r.download_dir)
                                        .font(TextStyle::new(11.5, 400.0))
                                        .color(g.text_muted)
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .truncate(),
                                )
                                .child(
                                    glass_pill(g, false)
                                        .key("env-open-dl-dir")
                                        .h(26.0)
                                        .px(10.0)
                                        .on_press_tx(move |_: &mut AppState, tx: &mut Tx| {
                                            let _ = tx.open_path(std::path::Path::new(&dl_dir_open));
                                        })
                                        .child(
                                            text("打开")
                                                .font(TextStyle::new(11.5, 500.0))
                                                .color(g.text_secondary),
                                        ),
                                ),
                        ),
                ),
        );
    }

    if !s.env_status.trim().is_empty() {
        content = content.child(
            glass_row(g, false).padding(12.0).child(
                text(&s.env_status)
                    .font(TextStyle::new(12.0, 500.0))
                    .color(g.text_secondary)
                    .wrap()
                    .w_full(),
            ),
        );
    }

    scrollable_box("settings-env-scroll", k, content)
}
