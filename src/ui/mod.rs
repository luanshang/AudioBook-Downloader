pub mod guide;
pub mod login_config;
pub mod state;
use crate::core::{converter::*, settings::cover_cache_key};
use cpui::{Appearance, Ui};
use rfd::FileDialog;
use state::{AppState, GuideDoc, NavPage::*, XimalayaLoginTab};
fn heading(ui: &mut Ui, title: &str) {
    ui.text(title).font_bold().text_size(22);
}
fn folder(ui: &mut Ui, label: &str, path: &mut String) {
    ui.row().w_fill().gap(8).children(|ui| {
        ui.text_input(path).w_fill();
        if ui.button(label).clicked() {
            if let Some(p) = FileDialog::new().pick_folder() {
                *path = p.display().to_string()
            }
        }
    });
}
fn options(ui: &mut Ui, name: &str, items: &[(&str, &str)], idx: &mut usize) {
    ui.row().w_fill().gap(5).children(|ui| {
        ui.text(name);
        for (i, (label, _)) in items.iter().enumerate() {
            let b = ui.button(label);
            if (if *idx == i { b.primary() } else { b.ghost() }).clicked() {
                *idx = i
            }
        }
    });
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
            heading(ui, "音频转码");
            s.handle_convert_drop_files(ui.dropped_files());
            folder(ui, "输入目录", &mut s.convert_dir_edit);
            if ui.button("选择单个文件").clicked() {
                if let Some(p) = FileDialog::new().pick_file() {
                    s.convert_dir_edit = p.display().to_string()
                }
            }
            folder(ui, "输出目录", &mut s.convert_out_dir_edit);
            options(
                ui,
                "格式",
                CONVERT_FORMAT_OPTIONS,
                &mut s.convert_format_idx,
            );
            options(ui, "码率", QUALITY_OPTIONS, &mut s.convert_quality_idx);
            options(ui, "速度", SPEED_OPTIONS, &mut s.convert_speed_idx);
            if ui
                .button("开始转码")
                .primary()
                .disabled(s.convert_running)
                .clicked()
            {
                s.start_convert_folder()
            }
            ui.text(&s.convert_status);
            for l in s.convert_logs.iter().rev().take(100) {
                ui.text(l);
            }
        }
        Settings => {
            heading(ui, "设置");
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
            folder(ui, "下载目录", &mut s.save_dir_edit);
            folder(ui, "缓存目录", &mut s.cache_dir_edit);
            let mut i = DOWNLOAD_FORMAT_OPTIONS
                .iter()
                .position(|x| x.1 == s.config.default_download_format)
                .unwrap_or(0);
            let old = i;
            options(ui, "下载格式", DOWNLOAD_FORMAT_OPTIONS, &mut i);
            if old != i {
                s.config.default_download_format = DOWNLOAD_FORMAT_OPTIONS[i].1.into();
            }
            if ui.button("保存设置").primary().clicked() {
                s.config.save_dir = s.save_dir_edit.trim().into();
                s.config.cache_dir = s.cache_dir_edit.trim().into();
                s.config.default_download_format = DOWNLOAD_FORMAT_OPTIONS[i].1.into();
                s.worker.save_config_async(s.config.clone());
                s.push_toast_now("设置已保存");
            }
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
    let t = ui.theme();
    let white = Color::hex(0xffffff);
    ui.row()
        .w_fill()
        .h(156)
        .items_center()
        .px(26)
        .rounded(18)
        .bg_gradient(
            Gradient::linear(110., Color::hex(0x10535c), Color::hex(0x373974))
                .via(Color::hex(0x195366)),
        )
        .children(|ui| {
            ui.column().fill().justify_center().gap(10).children(|ui| {
                ui.text("听书概览")
                    .text_size(26)
                    .font_bold()
                    .text_color(white);
                ui.text(format!(
                    "本地共 {} 个音频文件，占用 {:.1} MB",
                    s.local_audio_count,
                    s.local_audio_bytes as f64 / 1048576.
                ))
                .text_color(white.alpha(0.83));
                ui.row().gap(8).children(|ui| {
                    if ui.button("打开书架").icon(I::Layers).primary().clicked() {
                        s.navigate_to(Bookshelf)
                    }
                    if ui.button("导入本地音频").icon(I::FolderPlus).clicked() {
                        if let Some(p) = FileDialog::new().pick_folder() {
                            s.import_local_audiobook(p);
                            s.navigate_to(Bookshelf)
                        }
                    }
                });
            });
            ui.row().gap(3).items_center().children(|ui| {
                for i in 0..55 {
                    let x = i as f32;
                    let a = (x * 0.29).sin().abs() * 0.54 + 0.46;
                    let b = (x * 1.37).cos().abs() * 0.65 + 0.35;
                    let height = 5. + 113. * a * b * (x / 54. * std::f32::consts::PI).sin();
                    ui.column()
                        .w(3)
                        .h(height)
                        .rounded(2)
                        .bg_gradient(Gradient::linear(
                            180.,
                            Color::hex(0x82f8de),
                            Color::hex(0xb3abff),
                        ))
                        .children(|_| {});
                }
            });
        });
    ui.row().w_fill().h(94).gap(12).children(|ui| {
        for (label, n, icon) in [
            ("书架收藏", s.config.bookshelf.len(), I::Bookmark),
            ("本地音频", s.local_audio_count, I::FileAudio),
            ("下载记录", s.download_tasks.len(), I::Download),
            ("缓存条目", s.cache_entries, I::Database),
        ] {
            ui.column()
                .fill()
                .bg(t.muted)
                .border(1, t.border)
                .rounded(14)
                .p(14)
                .gap(6)
                .children(|ui| {
                    ui.row().gap(8).items_center().children(|ui| {
                        ui.icon(icon).size(17).text_color(t.accent);
                        ui.text(label).muted();
                    });
                    ui.text(n).text_size(24).font_bold();
                });
        }
    });
    ui.row()
        .w_fill()
        .justify_between()
        .items_center()
        .children(|ui| {
            ui.text("最近文件").font_bold().text_size(18);
            if ui
                .button("打开下载目录")
                .icon(I::FolderOpen)
                .ghost()
                .clicked()
            {
                s.open_download_dir("", ui)
            }
        });
    if s.recent_files.is_empty() {
        empty(
            ui,
            I::Music,
            "还没有本地音频",
            "从书架导入文件夹，或在左侧选择平台搜索有声书。",
        );
    }
    for (a, b, _) in &s.recent_files {
        ui.row().w_fill().gap(10).items_center().children(|ui| {
            ui.icon(I::FileAudio).text_color(t.accent);
            ui.text(a).truncate();
            ui.text(b).muted().truncate();
        });
    }
}
fn empty(ui: &mut Ui, icon: I, title: &str, hint: &str) {
    let t = ui.theme();
    ui.column()
        .w_fill()
        .rounded(16)
        .bg(t.muted)
        .p(24)
        .items_center()
        .gap(8)
        .children(|ui| {
            ui.icon(icon).size(30).text_color(t.accent);
            ui.text(title).font_bold().text_size(16);
            ui.text(hint).muted();
        });
}
