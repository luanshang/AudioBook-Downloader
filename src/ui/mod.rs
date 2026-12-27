pub mod guide;
pub mod login_config;
pub mod state;
use crate::core::{converter::*, settings::cover_cache_key};
use cpui::{Appearance, Ui};
use rfd::FileDialog;
use state::{AppState, GuideDoc, NavPage::*, XimalayaLoginTab};
fn heading(ui: &mut Ui, title: &str) {
    ui.text(title).font_bold().text_size(16);
}
fn folder(ui: &mut Ui, label: &str, path: &mut String) {
    ui.row().w_fill().items_center().gap(12).children(|ui| {
        ui.column().w(110).children(|ui| {
            ui.text(label);
        });
        ui.column().fill().children(|ui| {
            ui.text_input(path).w_fill().placeholder("输入或选择目录");
        });
        if ui.button("选择目录").clicked() {
            if let Some(p) = FileDialog::new().pick_folder() {
                *path = p.display().to_string()
            }
        }
    });
}
fn options(ui: &mut Ui, name: &str, items: &[(&str, &str)], idx: &mut usize) {
    let opts = items
        .iter()
        .enumerate()
        .map(|(i, o)| (i, o.0))
        .collect::<Vec<_>>();
    ui.select(idx, &opts).w(165).aria_label(name);
}
pub fn content(ui: &mut Ui, s: &mut AppState) {
    if s.show_onboarding {
        ui.row().gap(8).children(|ui| {
            ui.text(
                [
                    "欢迎使用，先了解主要功能",
                    "输入书名搜索",
                    "选择专辑查看章节",
                    "勾选章节后下载",
                    "导入本地有声书或打开收藏",
                    "在概览查看本地统计",
                    "随时在使用说明查阅帮助",
                ][s.onboarding_step],
            );
            if ui.button("下一步").clicked() {
                s.next_onboarding_step()
            }
            if ui.button("结束引导").clicked() {
                s.finish_onboarding()
            }
        });
    }
    match s.page {
        Overview => overview(ui, s),
        Bookshelf => {
            heading(ui, "我的书架");
            if ui.button("导入本地文件夹").primary().clicked() {
                if let Some(p) = FileDialog::new().pick_folder() {
                    s.import_local_audiobook(p)
                }
            }
            if s.book_edit_index.is_some() {
                ui.text_input(&mut s.book_edit_title).w_fill();
                ui.text_input(&mut s.book_edit_subtitle).w_fill();
                ui.text_input(&mut s.book_edit_cover_url).w_fill();
                if ui.button("保存书籍").clicked() {
                    s.save_book_editor()
                }
                if ui.button("取消").clicked() {
                    s.book_edit_index = None
                }
            }
            for i in 0..s.config.bookshelf.len() {
                let Some(b) = s.config.bookshelf.get(i).cloned() else {
                    break;
                };
                ui.row().w_fill().items_center().gap(8).children(|ui| {
                    if let Some(img) = s
                        .book_covers
                        .get(&cover_cache_key(&b.platform, &b.album_id))
                    {
                        ui.image(img).w(48).h(60);
                    }
                    if ui.button(&b.title).clicked() {
                        s.open_bookshelf_item(i)
                    }
                    ui.text(&b.platform).muted();
                    if ui.button("编辑").ghost().clicked() {
                        s.open_book_editor(i)
                    }
                    if ui.button("上移").ghost().clicked() {
                        s.move_bookshelf_item(i, i.saturating_sub(1))
                    }
                    if ui.button("移出书架").ghost().clicked() {
                        s.remove_from_bookshelf_with_option(&b.platform, &b.album_id, false)
                    }
                });
            }
            if !s.local_tracks.is_empty() {
                heading(ui, &s.local_album_title);
            }
            for i in 0..s.local_tracks.len() {
                if ui.button(&s.local_tracks[i].title).ghost().clicked() {
                    s.local_play_track(i)
                }
            }
        }
        LoginConfig => {
            heading(ui, "登录配置");
            for p in login_config::LoginConfigPlatform::ALL {
                if ui.button(p.label()).clicked() {
                    s.switch_login_config_platform(p)
                }
            }
            ui.text(s.login_cfg_platform.target_file_label()).muted();
            ui.text_input(&mut s.login_cfg_smart_input)
                .multiline(3)
                .w_fill();
            if ui.button("解析输入").clicked() {
                s.run_login_config_smart_parse()
            }
            for (spec, v) in s
                .login_cfg_platform
                .fields()
                .iter()
                .zip(&mut s.login_cfg_fields)
            {
                ui.text(spec.zh);
                ui.text_input(v).w_fill().placeholder(spec.placeholder);
            }
            if ui.button("保存登录配置").primary().clicked() {
                s.save_login_config()
            }
            ui.text(&s.login_cfg_status);
        }
        Downloads => {
            heading(ui, "下载任务");
            if ui.button("重试所有失败任务").clicked() {
                s.retry_all_failed_downloads()
            }
            for i in 0..s.download_tasks.len() {
                let d = s.download_tasks[i].clone();
                ui.row().w_fill().gap(8).children(|ui| {
                    if ui.button(&d.album_title).clicked() {
                        s.open_download_dir(&d.album_title, ui)
                    }
                    ui.text(&d.track_title);
                    ui.text(&d.status);
                    if ui.button("暂停 / 继续专辑").clicked() {
                        s.toggle_album_download_pause(&d.album_key)
                    }
                    if ui.button("停止专辑").clicked() {
                        s.stop_album_download(&d.album_key)
                    }
                    if ui.button("重试").clicked() {
                        s.retry_download_task(&d.key)
                    }
                });
                if !d.error_msg.is_empty() {
                    ui.text(d.error_msg);
                }
            }
        }

        Convert => {
            panel(ui, |ui| {
                ui.row().w_fill().items_center().gap(12).children(|ui| {
                    heading(ui, "音频转码");
                    ui.text(if s.config.ffmpeg_path.is_empty() {
                        "FFmpeg 自动检测"
                    } else {
                        "FFmpeg 已配置"
                    })
                    .muted();
                    ui.column().fill().children(|_| {});
                    if ui.button("打开保存目录").clicked() {
                        s.open_download_dir("", ui)
                    }
                });
            });
            s.handle_convert_drop_files(ui.dropped_files());
            panel(ui, |ui| {
                ui.text("多格式音频批量转换").font_bold().text_size(16);
                ui.text("支持 MP3 / M4A / FLAC / WAV / WMA / AAC / OGG / OPUS 互转，可拖入文件或文件夹。").muted();
                folder(ui, "源音频目录", &mut s.convert_dir_edit);
                folder(ui, "输出目录", &mut s.convert_out_dir_edit);
                ui.row().w_fill().items_center().gap(8).children(|ui| {
                    ui.text("格式 / 码率 / 倍速");
                    options(
                        ui,
                        "格式",
                        CONVERT_FORMAT_OPTIONS,
                        &mut s.convert_format_idx,
                    );
                    options(ui, "码率", QUALITY_OPTIONS, &mut s.convert_quality_idx);
                    options(ui, "倍速", SPEED_OPTIONS, &mut s.convert_speed_idx);
                    if ui
                        .button("开始批量转换")
                        .primary()
                        .disabled(s.convert_running)
                        .clicked()
                    {
                        s.start_convert_folder()
                    }
                });
                if ui
                    .button("拖动文件到这里或点击选择")
                    .icon(I::FileAudio)
                    .w_fill()
                    .clicked()
                {
                    if let Some(p) = FileDialog::new().pick_file() {
                        s.convert_dir_edit = p.display().to_string()
                    }
                }
                ui.text(&s.convert_status);
                for l in s.convert_logs.iter().rev().take(100) {
                    ui.text(l);
                }
            });
        }
        Settings => overview(ui, s),
        Guide => {
            use GuideDoc::*;
            heading(ui, "使用说明");
            for d in [
                QuickStart,
                SoftwareUsage,
                BookshelfAndUi,
                LrtsManualSniff,
                XmManualSniff,
                QdManualSniff,
                LrtsAiSniff,
                XmAiSniff,
                QdAiSniff,
                FaqLrts,
                FaqXimalaya,
                FaqQidian,
                FaqFfmpeg,
                FaqGeneral,
                Shortcuts,
            ] {
                if ui.button(d.title()).ghost().clicked() {
                    s.select_guide_doc(d)
                }
            }
            heading(ui, s.guide_doc.title());
            for line in s.guide_doc.load_markdown().lines() {
                ui.text(line);
            }
            for img in s.guide_images.values() {
                ui.image(img).w(480).h(280);
            }
        }
        _ => catalog(ui, s),
    }
}

fn catalog(ui: &mut Ui, s: &mut AppState) {
    let page = s.page;
    heading(
        ui,
        match page {
            Lrts => "懒人听书",
            Ximalaya => "喜马拉雅",
            _ => "起点听书",
        },
    );
    ui.row().w_fill().gap(8).children(|ui| {
        let input = match page {
            Lrts => &mut s.lrts_search_input,
            Ximalaya => &mut s.xm_url_input,
            _ => &mut s.qd_search_input,
        };
        ui.text_input(input)
            .w(400)
            .placeholder("输入书名或专辑关键词");
        if ui.button("搜索").primary().clicked() {
            match page {
                Lrts => s.lrts_do_search(false),
                Ximalaya => s.xm_do_parse(false),
                _ => s.qd_do_search(false),
            }
        }
        if ui.button("重新获取").clicked() {
            match page {
                Lrts => s.lrts_refetch_all(),
                Ximalaya => s.xm_refetch_album(),
                _ => s.qd_refetch_book(),
            }
        }
        if page == Ximalaya && ui.button("扫码登录").clicked() {
            s.xm_open_login();
            s.xm_switch_login_tab(XimalayaLoginTab::PcQr)
        }
    });
    if page == Ximalaya && s.xm_login_open {
        if let Some(qr) = &s.xm_qr_image {
            ui.image(qr).w(200).h(200);
        }
        ui.text(&s.xm_qr_status);
        if ui.button("刷新二维码").clicked() {
            s.xm_refresh_qr()
        }
        if ui.button("关闭登录").clicked() {
            s.xm_close_login()
        }
    }
    let (status, platform, id, title, cover, n) = match page {
        Lrts => (
            &s.lrts_status,
            "lrts",
            &s.lrts_album_id,
            &s.lrts_album_title,
            &s.lrts_album_cover,
            s.lrts_results.len(),
        ),
        Ximalaya => (
            &s.xm_status,
            "ximalaya",
            &s.xm_album_id,
            &s.xm_album_title,
            &s.xm_album_cover,
            s.xm_results.len(),
        ),
        _ => (
            &s.qd_status,
            "qidian",
            &s.qd_current_adid,
            &s.qd_current_title,
            &s.qd_current_cover,
            s.qd_books.len(),
        ),
    };
    ui.text(status).muted();
    if !id.is_empty() {
        heading(ui, title);
        if ui
            .button(if s.is_in_bookshelf(platform, id) {
                "移出书架"
            } else {
                "加入书架"
            })
            .clicked()
        {
            s.toggle_bookshelf(
                platform,
                id.clone(),
                title.clone(),
                String::new(),
                cover.clone(),
            );
        }
    }
    if n > 0 {
        ui.scroll().w_fill().h(150).gap(4).children(|ui| {
            for i in 0..n {
                let label = match page {
                    Lrts => &s.lrts_results[i].title,
                    Ximalaya => &s.xm_results[i].title,
                    _ => &s.qd_books[i].title,
                };
                if ui.button(label).ghost().clicked() {
                    match page {
                        Lrts => s.lrts_select_book(i),
                        Ximalaya => s.xm_select_album(i),
                        _ => s.qd_select_book(i),
                    };
                    break;
                }
            }
        });
    }
    if page != Qidian {
        let lr = page == Lrts;
        ui.row().gap(8).children(|ui| {
            let q = if lr {
                &mut s.lrts_quality
            } else {
                &mut s.xm_quality
            };
            for (i, label) in ["标准", "高清", "超高", "无损"]
                .iter()
                .take(if lr { 3 } else { 4 })
                .enumerate()
            {
                let b = ui.button(label);
                if (if *q == i as i32 + 1 {
                    b.primary()
                } else {
                    b.ghost()
                })
                .clicked()
                {
                    *q = i as i32 + 1
                }
            }
            if ui.button("更新章节").clicked() {
                if lr {
                    s.lrts_update_episodes()
                } else {
                    s.xm_update_episodes()
                }
            }
            if ui.button("下载选中").clicked() {
                if lr {
                    s.lrts_download_selected()
                } else {
                    s.xm_download_selected()
                }
            }
            if ui.button("下载全集").clicked() {
                if lr {
                    s.lrts_download_all()
                } else {
                    s.xm_download_all()
                }
            }
        });
        ui.row().gap(8).children(|ui| {
            let (a, b) = if lr {
                (&mut s.lrts_range_start, &mut s.lrts_range_end)
            } else {
                (&mut s.xm_range_start, &mut s.xm_range_end)
            };
            ui.text_input(a).w(100).placeholder("起始集");
            ui.text_input(b).w(100).placeholder("结束集");
            if ui.button("下载区间").clicked() {
                if lr {
                    s.lrts_download_range()
                } else {
                    s.xm_download_range()
                }
            }
        });
    }
    ui.row().gap(8).children(|ui| {
        let total = match page {
            Lrts => s.lrts_total_pages(),
            Ximalaya => s.xm_total_pages(),
            _ => s.qd_total_pages(),
        }
        .max(1);
        let current = match page {
            Lrts => &mut s.lrts_page,
            Ximalaya => &mut s.xm_page,
            _ => &mut s.qd_page,
        };
        if ui.button("上一页").disabled(*current <= 1).clicked() {
            *current -= 1
        }
        ui.text(format!("{current} / {total}"));
        if ui.button("下一页").disabled(*current >= total).clicked() {
            *current += 1
        }
        if page != Qidian && ui.button("全选 / 取消本页").clicked() {
            if page == Lrts {
                s.lrts_toggle_page_checked()
            } else {
                s.xm_toggle_page_checked()
            }
        }
    });
    let range = match page {
        Lrts => s.lrts_page_range(),
        Ximalaya => s.xm_page_range(),
        _ => s.qd_page_range(),
    };
    for i in range {
        ui.row().w_fill().items_center().gap(10).children(|ui| {
            if ui.button("试听").clicked() {
                match page {
                    Lrts => s.lrts_play_track(i),
                    Ximalaya => s.xm_play_track(i),
                    _ => s.qd_play_chapter(i),
                }
            }
            match page {
                Lrts => {
                    let t = &mut s.lrts_tracks[i];
                    ui.checkbox(&mut t.checked, &t.title);
                }
                Ximalaya => {
                    let t = &mut s.xm_tracks[i];
                    ui.checkbox(&mut t.checked, &t.title);
                }
                _ => {
                    ui.text(&s.qd_chapters[i].title);
                }
            }
        });
    }
}

use cpui::{Color, Gradient, IconName as I};

fn overview(ui: &mut Ui, s: &mut AppState) {
    use state::OverviewTab::*;
    let t = ui.theme();
    let h = ui.window_size().1;
    let w = ui.window_size().0;
    let mode = if s.config.lrts_mode == "wechat" {
        "微信 H5"
    } else {
        "移动 App"
    };
    let wp = match s.config.wallpaper_mode.as_str() {
        "image" => "静态图片",
        "video" => "动态视频",
        _ => "内置流光",
    };
    let cards = [
        (
            I::Help,
            "使用说明",
            "新手必看".into(),
            "抓包教程",
            "手动 + AI".into(),
            "登录配置",
            "智能解析 JSON",
        ),
        (
            I::Headphones,
            "本地有声书库",
            s.local_audio_count.to_string(),
            "占用空间",
            format!("{:.1} MB", s.local_audio_bytes as f64 / 1048576.),
            "保存目录",
            "点击右上↗打开",
        ),
        (
            I::Zap,
            "本地搜索缓存",
            s.cache_entries.to_string(),
            "秒开命中",
            "支持强制刷新".into(),
            "状态",
            "自动持久化",
        ),
        (
            I::Layers,
            "液态玻璃外观",
            format!("{:.0}%", s.config.window_opacity * 100.),
            "认证模式",
            mode.into(),
            "当前壁纸",
            wp,
        ),
    ];
    ui.row().w_fill().h(154).gap(14).children(|ui| {
        for (i, (icon, name, value, a, b, c, d)) in cards.into_iter().enumerate() {
            let (go, card) = ui
                .column()
                .fill()
                .rounded(16)
                .bg(t.surface)
                .border(1, t.border)
                .p(14)
                .justify_between()
                .hover(|x| x.border(1, t.border_strong))
                .children_with_response(|ui| {
                    let go = ui.row().w_fill().gap(10).items_center().children(|ui| {
                        ui.column().rounded(10).bg(t.muted).p(8).children(|ui| {
                            ui.icon(icon).size(17);
                        });
                        ui.text(name).font_bold();
                        ui.column().fill().children(|_| {});
                        ui.button(name)
                            .icon(I::ArrowUpRight)
                            .icon_only()
                            .tooltip(name)
                            .clicked()
                    });
                    ui.text(value).text_size(28).font_bold();
                    ui.row().w_fill().justify_between().children(|ui| {
                        for (k, v) in [(a, b.as_str()), (c, d)] {
                            ui.column().gap(2).children(|ui| {
                                ui.text(k).text_size(11).muted();
                                ui.text(v).text_size(12).font_bold();
                            });
                        }
                    });
                    go
                });
            if go || card.clicked() {
                match i {
                    0 => s.navigate_to(Guide),
                    1 => s.open_download_dir("", ui),
                    2 => s.navigate_to(Ximalaya),
                    _ => {
                        s.settings_cat = state::SettingsCategory::Wallpaper;
                        s.settings_open = true
                    }
                }
            }
        }
    });
    ui.row().w_fill().h((h-242.).max(350.)).gap(12).children(|ui|{
 ui.column().fill().bg(t.surface).border(1,t.border).rounded(15).gap(14).p(14).children(|ui|{
 ui.row().w_fill().gap(8).children(|ui|{
 for(tab,name) in [(Recent,"最近下载"),(QuickPlatforms,"平台直达"),(Tips,"快捷说明")]{
 let b=ui.button(name);if(if tab==s.overview_tab{b.primary()}else{b}).clicked(){s.overview_tab=tab}
 }
 ui.column().fill().children(|_|{});
 if ui.button("打开保存目录").icon(I::ArrowUpRight).icon_only().tooltip("打开有声书保存目录").clicked(){s.open_download_dir("",ui)}
 });
 ui.scroll().fill().gap(8).children(|ui|match s.overview_tab{
 Recent=>{
 if s.recent_files.is_empty(){ui.text("下载目录中暂无音频文件，前往「懒人听书」或「喜马拉雅」搜索下载吧。");}
 for (a,b,_)in &s.recent_files{ui.row().w_fill().items_center().gap(10).children(|ui|{ui.icon(I::MusicNote);ui.column().fill().children(|ui|{ui.text(a).truncate();ui.text(b).muted().truncate();});if ui.button("打开所在目录").clicked(){s.open_download_dir(b,ui)}});}
 },
 QuickPlatforms=>{for(p,n)in[(Lrts,"懒人听书"),(Ximalaya,"喜马拉雅"),(Qidian,"起点听书")]{if ui.button(n).w_fill().clicked(){s.navigate_to(p)}}},
 Tips=>{ui.text("先选择在线平台，搜索专辑，再选择节目试听或下载。");if ui.button("新手引导").clicked(){s.start_onboarding()}}
 });
 });
 ui.column().w((w-260.)*0.395).h_fill().gap(12).children(|ui|{
 panel(ui,|ui|{
 ui.row().w_fill().justify_between().children(|ui|{heading(ui,"多平台任务分布");ui.text(concat!("Rust + CPUI   v",env!("CARGO_PKG_VERSION"))).text_size(11).text_color(t.ring);});
 use crate::worker::Platform;
 let counts=[Platform::Lrts,Platform::Ximalaya,Platform::Qidian].map(|p|s.download_tasks.iter().filter(|x|x.platform==p).count());
 let total=counts.iter().sum::<usize>();
 let colors=[0xb7ead4,0x86b9ec,0x69d6b7];
 ui.row().w_fill().gap(3).children(|ui|{for(i,c)in colors.iter().enumerate(){let fraction=if total==0{[0.28,0.18,0.54][i]}else{counts[i] as f32/total as f32};ui.column().w(((w-260.)*0.395-40.)*fraction).h(12).rounded(8).bg(Color::hex(*c)).children(|_|{});}});
 ui.row().w_fill().justify_between().children(|ui|{for(i,n) in ["懒人听书","喜马拉雅","起点听书"].iter().enumerate(){ui.text(format!("● {n} ({})",counts[i])).text_size(11);}});
 });
 ui.column().fill().p(14).gap(12).bg(t.surface).rounded(15).border(1,t.border).children(|ui|{
 heading(ui,"外观与快捷控制台");
 ui.text("随时切换浅色或暗色、自定义图片背景，或调整玻璃模糊与透明度。").muted().text_size(12);
 ui.row().w_fill().gap(8).children(|ui|{
 ui.column().fill().children(|ui|{if ui.button("壁纸与玻璃设置").primary().w_fill().clicked(){s.settings_cat=state::SettingsCategory::Wallpaper;s.settings_open=true}});
 if ui.button("换一张流光").clicked(){s.config.wallpaper_preset=(s.config.wallpaper_preset+1)%4;s.config.wallpaper_mode="dynamic".into();s.worker.save_config_async(s.config.clone())}
 });
 ui.column().fill().children(|_|{});
 ui.row().w_fill().gap(8).children(|ui|{
 ui.column().fill().children(|ui|{if ui.button("刷新本地书库").w_fill().clicked(){s.worker.scan_local_library(s.config.save_dir.clone())}});
 ui.column().fill().children(|ui|{if ui.button("FFmpeg 转码").w_fill().clicked(){s.navigate_to(Convert)}});
 });
 });
 });
 });
}
fn panel(ui: &mut Ui, draw: impl FnOnce(&mut Ui)) {
    let t = ui.theme();
    ui.column()
        .w_fill()
        .rounded(10)
        .border(1, t.border)
        .bg(t.surface)
        .p(14)
        .gap(12)
        .shadow_sm()
        .children(draw);
}
pub fn preferences(ui: &mut Ui, s: &mut AppState) {
    use state::SettingsCategory::*;
    ui.column().w(190).gap(8).children(|ui| {
        heading(ui, "系统设置");
        for (cat, label) in [
            (General, "通用设置"),
            (Wallpaper, "壁纸与外观"),
            (Shortcuts, "快捷键与鼠标侧键"),
            (Environment, "环境检测"),
            (Disclaimer, "版权与免责声明"),
            (About, "关于本软件"),
        ] {
            let b = ui.button(label).w_fill();
            if (if cat == s.settings_cat {
                b.primary()
            } else {
                b
            })
            .clicked()
            {
                s.settings_cat = cat
            }
        }
    });
    ui.scroll()
        .fill()
        .gap(12)
        .children(|ui| match s.settings_cat {
            General => {
                heading(ui, "通用设置");
                ui.row().gap(8).children(|ui| {
                    for (label, a) in [
                        ("跟随系统", Appearance::System),
                        ("浅色", Appearance::Light),
                        ("深色", Appearance::Dark),
                    ] {
                        if ui.button(label).clicked() {
                            s.set_appearance(a, ui)
                        }
                    }
                });

                folder(ui, "默认保存目录", &mut s.save_dir_edit);
                folder(ui, "缓存目录", &mut s.cache_dir_edit);
                let before = serde_json::to_string(&s.config).ok();
                let c = &mut s.config;
                for (label, val) in [
                    ("懒人听书间隔", &mut c.lrts_download_delay),
                    ("喜马拉雅间隔", &mut c.ximalaya_download_delay),
                    ("起点听书间隔", &mut c.qidian_download_delay),
                ] {
                    ui.row().items_center().gap(6).children(|ui| {
                        ui.text(label);
                        for (code, name) in [
                            ("0", "无间隔"),
                            ("1", "1 秒"),
                            ("2", "2 秒"),
                            ("3", "3 秒"),
                            ("random", "随机 1~3 秒"),
                        ] {
                            let b = ui.button(name);
                            if (if val == code { b.primary() } else { b }).clicked() {
                                *val = code.into()
                            }
                        }
                    });
                }
                for (label, val) in [
                    ("懒人听书并发", &mut c.lrts_download_concurrency),
                    ("喜马拉雅并发", &mut c.ximalaya_download_concurrency),
                    ("起点听书并发", &mut c.qidian_download_concurrency),
                ] {
                    ui.row().items_center().gap(6).children(|ui| {
                        ui.text(label);
                        for n in [1, 2, 3, 4, 6, 8] {
                            let b = ui.button(format!("{n} 并发"));
                            if (if n == *val { b.primary() } else { b }).clicked() {
                                *val = n
                            }
                        }
                    });
                }
                for (label, v) in [
                    ("懒人听书自动降级", &mut c.lrts_auto_downgrade),
                    ("喜马拉雅自动降级", &mut c.ximalaya_auto_downgrade),
                    ("起点听书自动降级", &mut c.qidian_auto_downgrade),
                ] {
                    ui.checkbox(v, label);
                }
                ui.row().items_center().gap(10).children(|ui| {
                    ui.text("下载格式");
                    let mut idx = DOWNLOAD_FORMAT_OPTIONS
                        .iter()
                        .position(|o| o.1 == c.default_download_format)
                        .unwrap_or(0);
                    options(ui, "下载格式", DOWNLOAD_FORMAT_OPTIONS, &mut idx);
                    c.default_download_format = DOWNLOAD_FORMAT_OPTIONS[idx].1.into();
                    if ui.button("保存目录").clicked() {
                        c.save_dir = s.save_dir_edit.trim().into();
                        c.cache_dir = s.cache_dir_edit.trim().into();
                    }
                });
                if before != serde_json::to_string(c).ok() {
                    s.worker.save_config_async(c.clone());
                }
            }
            Environment => {
                heading(ui, "FFmpeg");
                ui.text_input(&mut s.env_ffmpeg_edit).w_fill();
                ui.row().gap(8).children(|ui| {
                    if ui.button("保存路径").clicked() {
                        s.save_ffmpeg_path()
                    }
                    if ui.button("自动检测").clicked() {
                        s.auto_detect_ffmpeg()
                    }
                    if ui.button("下载 FFmpeg").clicked() {
                        s.start_download_ffmpeg()
                    }
                    if ui.button("检查环境").clicked() {
                        s.run_env_check()
                    }
                    if ui.button("检查更新").clicked() {
                        s.check_for_updates()
                    }
                });
                ui.text(&s.env_status);
                ui.text(&s.update_status);
                if let Some(r) = &s.env_report {
                    ui.text(format!(
                        "FFmpeg {}   配置可写 {}   下载可写 {}",
                        r.ffmpeg_version, r.config_writable, r.download_writable
                    ));
                }
            }
            Wallpaper => {
                heading(ui, "壁纸与外观");
                for preset in crate::core::settings::THEME_PRESETS {
                    if ui.button(preset.name).clicked() {
                        s.config.apply_theme_preset(preset.id);
                        s.appearance = match s.config.dark_mode {
                            1 => Appearance::Light,
                            2 => Appearance::Dark,
                            _ => Appearance::System,
                        };
                        ui.set_appearance(s.appearance);
                        s.worker.save_config_async(s.config.clone())
                    }
                    ui.text(preset.desc).muted();
                }
                let mut changed = false;
                for (label, v) in [
                    ("玻璃", &mut s.config.glass_opacity),
                    ("背景暗度", &mut s.config.wallpaper_dim),
                ] {
                    ui.text(label);
                    if ui.slider(v, 0.0..=1.0).w_fill().changed() {
                        changed = true
                    }
                }
                if changed {
                    s.worker.save_config_async(s.config.clone())
                }
            }
            Shortcuts => {
                heading(ui, "快捷键与鼠标侧键");
                for a in state::ShortcutAction::GLOBAL
                    .into_iter()
                    .chain(state::ShortcutAction::LOCAL)
                {
                    ui.text(format!(
                        "{}    {}",
                        a.label(),
                        state::format_shortcut_label(s.shortcut_code(a))
                    ));
                }
                if ui.button("恢复默认").clicked() {
                    s.reset_shortcuts()
                }
            }
            Disclaimer => {
                heading(ui, "版权与免责声明");
                ui.text(crate::studio::DISCLAIMER_FULL);
            }
            About => {
                heading(ui, "关于本软件");
                ui.text(concat!("有声书下载器   v", env!("CARGO_PKG_VERSION")));
                if ui.button("检查更新").clicked() {
                    s.check_for_updates()
                }
                ui.text(&s.update_status);
            }
        });
}
