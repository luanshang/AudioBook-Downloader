//! 液态玻璃「概览」仪表盘页面（融合 SEDELA 4-KPI 卡片、文件夹标签玻璃面板与 RETRADE 分布状态卡）。

use crate::ui::glass::{
    GlassTheme, glass_badge, glass_card, glass_pill, glass_row, glass_squircle, kpi_card,
};
use crate::ui::state::{AppState, NavPage, OverviewTab, SettingsCategory};
use crate::ui::{scrollable_box, svg_icon};
use rune::tok::motion;
use rune::{Color, Cursor, El, TextStyle, Tx, col, el, row, text};
use rune_kit::Kit;

pub fn view(s: &AppState, k: &Kit, g: &GlassTheme) -> El {
    let mb = s.local_audio_bytes as f64 / (1024.0 * 1024.0);
    let checked_count = s.lrts_tracks.iter().filter(|t| t.checked).count();
    let mode_text = match s.config.lrts_mode.as_str() {
        "wechat" => "微信 H5",
        "web" => "网页 Cookie",
        _ => "移动 App",
    };
    let wp_text = match s.config.wallpaper_mode.as_str() {
        "image" => "静态图片",
        "video" => "动态视频",
        _ => "内置流光",
    };

    // Row 1: 4 栏液态玻璃 KPI 卡片
    let kpi_row = row()
        .w_full()
        .gap(12.0)
        .child(kpi_card(
            g,
            k,
            "kpi-downloads",
            "♫",
            "本地有声书库",
            &format!("{}", s.local_audio_count),
            "占用空间",
            &format!("{mb:.1} MB"),
            "最近扫描",
            "已就绪",
            |s| s.worker.scan_local_library(s.config.save_dir.clone()),
        ))
        .child(kpi_card(
            g,
            k,
            "kpi-tracks",
            "≡",
            "当前加载曲目",
            &format!("{}", s.lrts_tracks.len() + s.xm_tracks.len() + s.qd_chapters.len()),
            "已勾选待下载",
            &format!("{checked_count} 集"),
            "懒人 / 喜马",
            &format!("{} / {}", s.lrts_tracks.len(), s.xm_tracks.len()),
            |s| s.page = NavPage::Lrts,
        ))
        .child(kpi_card(
            g,
            k,
            "kpi-cache",
            "⚡",
            "本地搜索缓存",
            &format!("{}", s.cache_entries),
            "秒开命中",
            "支持强制刷新",
            "状态",
            "自动持久化",
            |s| s.page = NavPage::Ximalaya,
        ))
        .child(kpi_card(
            g,
            k,
            "kpi-theme",
            "✦",
            "液态玻璃外观",
            &format!("{}pt", s.config.glass_blur.round() as i32),
            "认证模式",
            mode_text,
            "当前壁纸",
            wp_text,
            |s| {
                s.page = NavPage::Settings;
                s.settings_cat = SettingsCategory::Wallpaper;
            },
        ));

    // Row 2 Left: SEDELA 风格文件夹标签玻璃面板
    let folder_tabs = row()
        .w_full()
        .center_y()
        .justify_between()
        .child(
            row()
                .gap(8.0)
                .child(tab_pill(g, "最近下载", s.overview_tab == OverviewTab::Recent, |s| {
                    s.overview_tab = OverviewTab::Recent;
                }))
                .child(tab_pill(g, "平台直达", s.overview_tab == OverviewTab::QuickPlatforms, |s| {
                    s.overview_tab = OverviewTab::QuickPlatforms;
                }))
                .child(tab_pill(g, "快捷说明", s.overview_tab == OverviewTab::Tips, |s| {
                    s.overview_tab = OverviewTab::Tips;
                })),
        )
        .child(
            glass_squircle(g, 30.0)
                .key("ov-open-dl")
                .on_press_tx(|s: &mut AppState, tx: &mut Tx| s.open_download_dir("", tx))
                .child(text("↗").font(TextStyle::new(13.0, 600.0)).color(g.text_primary)),
        );

    let tab_body = match s.overview_tab {
        OverviewTab::Recent => {
            let mut list = col().w_full().gap(8.0);
            if s.recent_files.is_empty() {
                list = list.child(
                    glass_row(g, false)
                        .padding(14.0)
                        .child(
                            text("下载目录中暂无音频文件，前往「懒人听书」或「喜马拉雅」搜索下载吧。")
                                .font(TextStyle::new(13.0, 400.0))
                                .color(g.text_secondary)
                                .wrap()
                                .w_full(),
                        ),
                );
            } else {
                for (i, (name, album, bytes)) in s.recent_files.iter().enumerate() {
                    let size_mb = *bytes as f64 / (1024.0 * 1024.0);
                    let album_clone = album.clone();
                    list = list.child(
                        glass_row(g, false)
                            .key(format!("recent-{i}"))
                            .px(12.0)
                            .py(10.0)
                            .center_y()
                            .gap(10.0)
                            .child(
                                glass_squircle(g, 34.0)
                                    .fill(g.accent_soft)
                                    .child(text("♪").font(TextStyle::new(14.0, 600.0)).color(g.accent)),
                            )
                            .child(
                                col()
                                    .grow(1.0)
                                    .gap(2.0)
                                    .child(
                                        text(name)
                                            .font(TextStyle::new(13.0, 500.0))
                                            .color(g.text_primary)
                                            .truncate(),
                                    )
                                    .child(
                                        text(album)
                                            .font(TextStyle::new(11.0, 400.0))
                                            .color(g.text_muted)
                                            .truncate(),
                                    ),
                            )
                            .child(glass_badge(g, &format!("{size_mb:.1} MB"), None))
                            .child(
                                glass_squircle(g, 28.0)
                                    .on_press_tx(move |s: &mut AppState, tx: &mut Tx| {
                                        let target = if album_clone == "默认目录" { "" } else { &album_clone };
                                        s.open_download_dir(target, tx);
                                    })
                                    .child(text("→").font(TextStyle::new(12.0, 600.0)).color(g.text_primary)),
                            ),
                    );
                }
            }
            scrollable_box("ov-recent-scroll", k, list)
        }
        OverviewTab::QuickPlatforms => {
            let icons = s.icons.as_ref();
            let list = col()
                .w_full()
                .gap(10.0)
                .child(platform_row(
                    g,
                    k,
                    icons.map(|i| &i.lrts),
                    "懒人听书",
                    "支持 App / 微信 / Web 三模式 · 批量分区下载与试听",
                    "最常用",
                    |s| s.page = NavPage::Lrts,
                ))
                .child(platform_row(
                    g,
                    k,
                    icons.map(|i| &i.ximalaya),
                    "喜马拉雅",
                    "专辑网址/ID 解析 · 内置音频密链解密与批量下载",
                    "免登录可解析",
                    |s| s.page = NavPage::Ximalaya,
                ))
                .child(platform_row(
                    g,
                    k,
                    icons.map(|i| &i.qidian),
                    "起点听书",
                    "搜索有声小说 · 章节列表加载与独立 Cookie 试听",
                    "独立会话",
                    |s| s.page = NavPage::Qidian,
                ));
            scrollable_box("ov-platforms-scroll", k, list)
        }
        OverviewTab::Tips => {
            let list = col()
                .w_full()
                .gap(8.0)
                .child(tip_row(g, "无边框自由拖拽", "按住顶部液态玻璃导航栏空白处即可拖动窗口，双击可最大化/还原。"))
                .child(tip_row(g, "动态/静态自定义壁纸", "进入「壁纸」页可切换内置流光、任意本地高清图片或循环静音 MP4 视频壁纸。"))
                .child(tip_row(g, "深浅背景独立切换", "切换深色/浅色主题主要改变底层壁纸光影，保持组件通透一致的液态玻璃质感。"))
                .child(tip_row(g, "FFmpeg 批量转 MP3", "在「设置」页可将下载的 M4A/M4B/AAC 音频按指定码率与倍速批量转为 MP3。"));
            scrollable_box("ov-tips-scroll", k, list)
        }
    };

    let left_panel = glass_card(g)
        .key("ov-left-panel")
        .grow(1.45)
        .h_full()
        .child(folder_tabs)
        .child(tab_body);

    // Row 2 Right: 分段状态与快捷控制卡片（RETRADE + SEDELA 风格）
    let total_loaded = (s.lrts_tracks.len() + s.xm_tracks.len() + s.qd_chapters.len()).max(1) as f32;
    let f_lrts = ((s.lrts_tracks.len() as f32 / total_loaded).max(0.28)).min(0.70);
    let f_xm = ((s.xm_tracks.len() as f32 / total_loaded).max(0.18)).min(0.50);
    let f_qd = (1.0 - f_lrts - f_xm).max(0.12);

    let seg_bar = row()
        .w_full()
        .h(12.0)
        .gap(4.0)
        .child(el().grow(f_lrts).h_full().radius(6.0).fill(g.accent))
        .child(
            el().grow(f_xm)
                .h_full()
                .radius(6.0)
                .fill(Color { r: 0.29, g: 0.56, b: 1.0, a: 0.85 }),
        )
        .child(
            el().grow(f_qd)
                .h_full()
                .radius(6.0)
                .fill(Color { r: 0.20, g: 0.82, b: 0.55, a: 0.85 }),
        );

    let breakdown_card = glass_card(g)
        .key("ov-breakdown")
        .w_full()
        .gap(12.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    text("多平台任务分布")
                        .font(TextStyle::new(14.0, 600.0))
                        .color(g.text_primary),
                )
                .child(glass_badge(g, concat!("Rust + Rune v", env!("CARGO_PKG_VERSION")), Some(g.accent))),
        )
        .child(seg_bar)
        .child(
            row()
                .w_full()
                .justify_between()
                .child(legend_dot(g, g.accent, "懒人听书", s.lrts_tracks.len()))
                .child(legend_dot(
                    g,
                    Color { r: 0.29, g: 0.56, b: 1.0, a: 1.0 },
                    "喜马拉雅",
                    s.xm_tracks.len(),
                ))
                .child(legend_dot(
                    g,
                    Color { r: 0.20, g: 0.82, b: 0.55, a: 1.0 },
                    "起点听书",
                    s.qd_chapters.len(),
                )),
        );

    let quick_studio_card = glass_card(g)
        .key("ov-quick-studio")
        .w_full()
        .grow(1.0)
        .gap(10.0)
        .child(
            text("外观与快捷控制台")
                .font(TextStyle::new(14.0, 600.0))
                .color(g.text_primary),
        )
        .child(
            text("随时切换流光壁纸、导入自定义图片/视频背景，或调整玻璃模糊与通透度。")
                .font(TextStyle::new(12.0, 400.0))
                .color(g.text_secondary)
                .wrap()
                .w_full(),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(
                    glass_pill(g, true)
                        .grow(1.0)
                        .on_press(|s: &mut AppState| {
                            s.page = NavPage::Settings;
                            s.settings_cat = SettingsCategory::Wallpaper;
                        })
                        .child(
                            text("壁纸与玻璃工坊")
                                .font(TextStyle::new(12.5, 600.0))
                                .color(g.accent_contrast),
                        ),
                )
                .child(
                    glass_pill(g, false)
                        .on_press(|s: &mut AppState| s.cycle_wallpaper_preset())
                        .child(
                            text("换一张流光")
                                .font(TextStyle::new(12.5, 500.0))
                                .color(g.text_primary),
                        ),
                ),
        )
        .child(el().grow(1.0))
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(
                    glass_pill(g, false)
                        .grow(1.0)
                        .on_press(|s: &mut AppState| s.worker.scan_local_library(s.config.save_dir.clone()))
                        .child(
                            text("刷新本地书库")
                                .font(TextStyle::new(12.0, 500.0))
                                .color(g.text_primary),
                        ),
                )
                .child(
                    glass_pill(g, false)
                        .grow(1.0)
                        .on_press(|s: &mut AppState| s.page = NavPage::Settings)
                        .child(
                            text("FFmpeg 转码")
                                .font(TextStyle::new(12.0, 500.0))
                                .color(g.text_primary),
                        ),
                ),
        );

    let right_col = col()
        .grow(1.0)
        .h_full()
        .min_h(0.0)
        .gap(12.0)
        .child(breakdown_card)
        .child(quick_studio_card);

    col()
        .key("page-overview")
        .w_full()
        .h_full()
        .min_h(0.0)
        .gap(12.0)
        .motion(motion::DEFAULT)
        .child(kpi_row)
        .child(
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(12.0)
                .child(left_panel)
                .child(right_col),
        )
}

fn tab_pill(g: &GlassTheme, label: &str, active: bool, on_press: fn(&mut AppState)) -> El {
    glass_pill(g, active)
        .h(30.0)
        .px(12.0)
        .on_press(on_press)
        .child(
            text(label)
                .font(TextStyle::new(12.5, if active { 600.0 } else { 500.0 }))
                .color(if active { g.accent_contrast } else { g.text_primary }),
        )
}

fn platform_row(
    g: &GlassTheme,
    k: &Kit,
    icon: Option<&rune::Image>,
    title: &str,
    desc: &str,
    badge: &str,
    on_go: fn(&mut AppState),
) -> El {
    glass_row(g, false)
        .px(14.0)
        .py(12.0)
        .center_y()
        .gap(12.0)
        .cursor(Cursor::Pointer)
        .on_press(on_go)
        .child(
            glass_squircle(g, 38.0)
                .child(svg_icon(icon, 22.0, "♪", k)),
        )
        .child(
            col()
                .grow(1.0)
                .gap(3.0)
                .child(text(title).font(TextStyle::new(14.0, 600.0)).color(g.text_primary))
                .child(
                    text(desc)
                        .font(TextStyle::new(11.5, 400.0))
                        .color(g.text_secondary)
                        .truncate(),
                ),
        )
        .child(glass_badge(g, badge, Some(g.accent)))
        .child(
            glass_squircle(g, 30.0)
                .child(text("→").font(TextStyle::new(13.0, 600.0)).color(g.text_primary)),
        )
}

fn tip_row(g: &GlassTheme, title: &str, body: &str) -> El {
    glass_row(g, false)
        .px(14.0)
        .py(10.0)
        .child(
            col()
                .w_full()
                .gap(3.0)
                .child(text(title).font(TextStyle::new(13.0, 600.0)).color(g.text_primary))
                .child(
                    text(body)
                        .font(TextStyle::new(12.0, 400.0))
                        .color(g.text_secondary)
                        .wrap()
                        .w_full(),
                ),
        )
}

fn legend_dot(g: &GlassTheme, color: Color, name: &str, count: usize) -> El {
    row()
        .center_y()
        .gap(6.0)
        .child(el().size(8.0, 8.0).radius(4.0).fill(color))
        .child(
            text(format!("{name} ({count})"))
                .font(TextStyle::new(11.5, 500.0))
                .color(g.text_secondary),
        )
}
