//! 「使用说明」中心（左右结构 + 左侧可折叠树形子菜单 + Markdown 教程动态渲染）与交互式「新手引导」浮层。
//!
//! 教程文档骨架位于 `docs/guide/*.md`：开发/源码目录下优先实时读取磁盘 `.md` 文件，
//! 安装版自动回退至编译期内嵌副本，方便用户直接填充细节并即时预览。

use crate::core::settings::app_root_dir;
use crate::ui::glass::{
    GlassTheme, glass_badge, glass_card, glass_modal_panel, glass_pill, icon_edit, icon_key,
    icon_sparkle,
};
use crate::ui::scrollable_box;
use crate::ui::state::{AppState, GuideDoc, NavPage};
use rune::tok::motion;
use rune::{Color, Cursor, El, SurfaceFit, TextStyle, Tx, col, el, row, text};
use rune_kit::Kit;
use std::path::PathBuf;

pub const ONBOARDING_TOTAL_STEPS: usize = 7;

impl GuideDoc {
    pub fn title(self) -> &'static str {
        match self {
            Self::QuickStart => "概览与核心流程",
            Self::SoftwareUsage => "软件使用说明（按钮详解）",
            Self::BookshelfAndUi => "界面与 3D 书架玩法",
            Self::LrtsManualSniff => "懒人听书 · 手动抓包",
            Self::XmManualSniff => "喜马拉雅 · 手动抓包",
            Self::QdManualSniff => "起点听书 · 手动抓包",
            Self::LrtsAiSniff => "懒人听书 · AI 辅助抓包",
            Self::XmAiSniff => "喜马拉雅 · AI 辅助抓包",
            Self::QdAiSniff => "起点听书 · AI 辅助抓包",
            Self::FaqLrts => "懒人听书 · 常见报错",
            Self::FaqXimalaya => "喜马拉雅 · 常见报错",
            Self::FaqQidian => "起点听书 · 常见报错",
            Self::FaqFfmpeg => "音频转码与 FFmpeg",
            Self::FaqGeneral => "界面、操作与通用问题",
            Self::Shortcuts => "快捷键与鼠标侧键",
        }
    }

    pub fn rel_path(self) -> &'static str {
        match self {
            Self::QuickStart => "docs/guide/quick_start.md",
            Self::SoftwareUsage => "docs/guide/软件使用说明.md",
            Self::BookshelfAndUi => "docs/guide/bookshelf_and_ui.md",
            Self::LrtsManualSniff => "docs/guide/sniff_lrts_manual.md",
            Self::XmManualSniff => "docs/guide/sniff_ximalaya_manual.md",
            Self::QdManualSniff => "docs/guide/sniff_qidian_manual.md",
            Self::LrtsAiSniff => "docs/guide/sniff_lrts_ai.md",
            Self::XmAiSniff => "docs/guide/sniff_ximalaya_ai.md",
            Self::QdAiSniff => "docs/guide/sniff_qidian_ai.md",
            Self::FaqLrts => "docs/guide/faq_lrts.md",
            Self::FaqXimalaya => "docs/guide/faq_ximalaya.md",
            Self::FaqQidian => "docs/guide/faq_qidian.md",
            Self::FaqFfmpeg => "docs/guide/faq_ffmpeg.md",
            Self::FaqGeneral => "docs/guide/faq_general.md",
            Self::Shortcuts => "docs/guide/shortcuts.md",
        }
    }

    pub fn embedded_markdown(self) -> &'static str {
        match self {
            Self::QuickStart => include_str!("../../docs/guide/quick_start.md"),
            Self::SoftwareUsage => include_str!("../../docs/guide/软件使用说明.md"),
            Self::BookshelfAndUi => include_str!("../../docs/guide/bookshelf_and_ui.md"),
            Self::LrtsManualSniff => include_str!("../../docs/guide/sniff_lrts_manual.md"),
            Self::XmManualSniff => include_str!("../../docs/guide/sniff_ximalaya_manual.md"),
            Self::QdManualSniff => include_str!("../../docs/guide/sniff_qidian_manual.md"),
            Self::LrtsAiSniff => include_str!("../../docs/guide/sniff_lrts_ai.md"),
            Self::XmAiSniff => include_str!("../../docs/guide/sniff_ximalaya_ai.md"),
            Self::QdAiSniff => include_str!("../../docs/guide/sniff_qidian_ai.md"),
            Self::FaqLrts => include_str!("../../docs/guide/faq_lrts.md"),
            Self::FaqXimalaya => include_str!("../../docs/guide/faq_ximalaya.md"),
            Self::FaqQidian => include_str!("../../docs/guide/faq_qidian.md"),
            Self::FaqFfmpeg => include_str!("../../docs/guide/faq_ffmpeg.md"),
            Self::FaqGeneral => include_str!("../../docs/guide/faq_general.md"),
            Self::Shortcuts => include_str!("../../docs/guide/shortcuts.md"),
        }
    }

    pub fn disk_path(self) -> PathBuf {
        app_root_dir().join(self.rel_path())
    }

    pub fn load_markdown(self) -> String {
        let p = self.disk_path();
        if let Ok(content) = std::fs::read_to_string(&p) {
            if !content.trim().is_empty() {
                return content;
            }
        }
        self.embedded_markdown().to_string()
    }
}

/// 「使用说明」主页面：左右双栏结构（左侧可折叠树形目录，默认全部展开；右侧 Markdown 教程阅读区）。
pub fn view(s: &AppState, k: &Kit, g: &GlassTheme) -> El {
    let quick_open = !s.guide_collapsed.contains("quick");
    let sniff_open = !s.guide_collapsed.contains("sniff");
    let sniff_manual_open = !s.guide_collapsed.contains("sniff_manual");
    let sniff_ai_open = !s.guide_collapsed.contains("sniff_ai");
    let faq_open = !s.guide_collapsed.contains("faq");
    let more_open = !s.guide_collapsed.contains("more");

    let mut tree = col().w_full().gap(4.0).pb(8.0);

    // 主菜单 1：快速入门
    tree = tree.child(group_toggle(g, "guide-group-quick", "quick", "快速入门", quick_open, 0.0));
    if quick_open {
        tree = tree
            .child(doc_nav_item(s, g, "guide-doc-quick", GuideDoc::QuickStart, 14.0))
            .child(doc_nav_item(s, g, "guide-doc-usage", GuideDoc::SoftwareUsage, 14.0))
            .child(doc_nav_item(s, g, "guide-doc-ui", GuideDoc::BookshelfAndUi, 14.0));
    }

    // 主菜单 2：APP 抓包（下含「手动抓包」与「AI 辅助抓包」两大子菜单，各自包含三平台独立教程）
    tree = tree.child(group_toggle(g, "guide-group-sniff", "sniff", "APP 抓包", sniff_open, 0.0));
    if sniff_open {
        tree = tree.child(group_toggle(
            g,
            "guide-group-sniff-manual",
            "sniff_manual",
            "手动抓包",
            sniff_manual_open,
            12.0,
        ));
        if sniff_manual_open {
            tree = tree
                .child(doc_nav_item(s, g, "guide-doc-lrts-manual", GuideDoc::LrtsManualSniff, 26.0))
                .child(doc_nav_item(s, g, "guide-doc-xm-manual", GuideDoc::XmManualSniff, 26.0))
                .child(doc_nav_item(s, g, "guide-doc-qd-manual", GuideDoc::QdManualSniff, 26.0));
        }

        tree = tree.child(group_toggle(
            g,
            "guide-group-sniff-ai",
            "sniff_ai",
            "AI 辅助抓包",
            sniff_ai_open,
            12.0,
        ));
        if sniff_ai_open {
            tree = tree
                .child(doc_nav_item(s, g, "guide-doc-lrts-ai", GuideDoc::LrtsAiSniff, 26.0))
                .child(doc_nav_item(s, g, "guide-doc-xm-ai", GuideDoc::XmAiSniff, 26.0))
                .child(doc_nav_item(s, g, "guide-doc-qd-ai", GuideDoc::QdAiSniff, 26.0));
        }
    }

    // 主菜单 3：常见问题 FAQ（按平台与主题拆分独立页面）
    tree = tree.child(group_toggle(g, "guide-group-faq", "faq", "常见问题 FAQ", faq_open, 0.0));
    if faq_open {
        tree = tree
            .child(doc_nav_item(s, g, "guide-doc-faq-lrts", GuideDoc::FaqLrts, 14.0))
            .child(doc_nav_item(s, g, "guide-doc-faq-xm", GuideDoc::FaqXimalaya, 14.0))
            .child(doc_nav_item(s, g, "guide-doc-faq-qd", GuideDoc::FaqQidian, 14.0))
            .child(doc_nav_item(s, g, "guide-doc-faq-ffmpeg", GuideDoc::FaqFfmpeg, 14.0))
            .child(doc_nav_item(s, g, "guide-doc-faq-general", GuideDoc::FaqGeneral, 14.0));
    }

    // 主菜单 4：进阶与快捷键
    tree = tree.child(group_toggle(g, "guide-group-more", "more", "进阶与快捷键", more_open, 0.0));
    if more_open {
        tree = tree.child(doc_nav_item(s, g, "guide-doc-shortcuts", GuideDoc::Shortcuts, 14.0));
    }

    let left_nav = glass_card(g)
        .key("guide-left-nav")
        .w(248.0)
        .h_full()
        .min_h(0.0)
        .padding(12.0)
        .gap(8.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .px(4.0)
                .child(
                    text("使用说明目录")
                        .font(TextStyle::new(13.5, 650.0))
                        .color(g.text_primary),
                )
                .child(glass_badge(g, "Markdown", Some(g.accent))),
        )
        .child(scrollable_box("guide-nav-scroll", k, tree))
        .child(
            glass_pill(g, true)
                .key("guide-replay-onboarding")
                .w_full()
                .h(32.0)
                .on_press(|s: &mut AppState| s.start_onboarding())
                .gap(6.0)
                .child(icon_sparkle(13.5, g.accent_contrast))
                .child(
                    text("启动新手引导")
                        .font(TextStyle::new(12.0, 600.0))
                        .color(g.accent_contrast),
                ),
        );

    let doc = s.guide_doc;
    let md_text = doc.load_markdown();
    let disk_path = doc.disk_path();
    let has_disk_file = disk_path.is_file();

    let right_header = row()
        .w_full()
        .center_y()
        .justify_between()
        .gap(10.0)
        .child(
            row()
                .grow(1.0)
                .min_w(0.0)
                .center_y()
                .gap(8.0)
                .child(
                    text(doc.title())
                        .font(TextStyle::new(16.0, 650.0))
                        .color(g.text_primary)
                        .truncate(),
                )
                .child(glass_badge(g, doc.rel_path(), None)),
        )
        .child(
            row()
                .center_y()
                .gap(8.0)
                .child(
                    glass_pill(g, true)
                        .key("guide-open-login-config")
                        .h(28.0)
                        .px(12.0)
                        .gap(6.0)
                        .on_press(|s: &mut AppState| s.open_login_config(None))
                        .child(icon_key(13.5, g.accent_contrast))
                        .child(
                            text("登录配置")
                                .font(TextStyle::new(11.5, 600.0))
                                .color(g.accent_contrast),
                        ),
                )
                .child(if has_disk_file {
                    let open_p = disk_path.clone();
                    glass_pill(g, false)
                        .key("guide-open-md")
                        .h(28.0)
                        .px(10.0)
                        .gap(5.0)
                        .on_press_tx(move |s: &mut AppState, tx: &mut Tx| {
                            let _ = tx.open_path(open_p.clone());
                            s.push_toast_now(format!("已打开文档：{}", doc.rel_path()));
                        })
                        .child(icon_edit(13.0, g.text_primary))
                        .child(
                            text("编辑 Markdown 文档")
                                .font(TextStyle::new(11.5, 500.0))
                                .color(g.text_primary),
                        )
                } else {
                    el()
                }),
        );

    let md_body = render_markdown(s, g, &md_text);

    let right_reader = glass_card(g)
        .key("guide-reader")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .padding(18.0)
        .gap(12.0)
        .child(right_header)
        .child(scrollable_box("guide-scroll", k, md_body));

    row()
        .key("page-guide")
        .w_full()
        .h_full()
        .min_w(0.0)
        .min_h(0.0)
        .gap(12.0)
        .child(left_nav)
        .child(right_reader)
}

fn group_toggle(
    g: &GlassTheme,
    key: &'static str,
    group_id: &'static str,
    label: &'static str,
    expanded: bool,
    indent: f32,
) -> El {
    row()
        .key(key)
        .role("button")
        .label(label)
        .w_full()
        .h(30.0)
        .pl(8.0 + indent)
        .pr(8.0)
        .gap(6.0)
        .center_y()
        .radius(7.0)
        .fill(Color::TRANSPARENT)
        .hover(g.surface_row_hover)
        .cursor(Cursor::Pointer)
        .motion(motion::SNAPPY)
        .on_press(move |s: &mut AppState| s.toggle_guide_group(group_id))
        .child(
            text(if expanded { "▾" } else { "▸" })
                .font(TextStyle::new(11.0, 600.0))
                .color(g.text_muted)
                .w(12.0),
        )
        .child(
            text(label)
                .font(TextStyle::new(12.5, if indent == 0.0 { 650.0 } else { 600.0 }))
                .color(if indent == 0.0 { g.text_primary } else { g.text_secondary })
                .grow(1.0)
                .truncate(),
        )
}

fn doc_nav_item(
    s: &AppState,
    g: &GlassTheme,
    key: &'static str,
    doc: GuideDoc,
    indent: f32,
) -> El {
    let active = s.guide_doc == doc;
    row()
        .key(key)
        .role("tab")
        .label(doc.title())
        .w_full()
        .h(30.0)
        .pl(10.0 + indent)
        .pr(8.0)
        .center_y()
        .radius(7.0)
        .fill(if active { g.accent_soft } else { Color::TRANSPARENT })
        .hover(if active { g.accent_solid.alpha(0.24) } else { g.surface_row_hover })
        .border(1.0, if active { g.accent_border } else { Color::TRANSPARENT })
        .cursor(Cursor::Pointer)
        .motion(motion::SNAPPY)
        .on_press(move |s: &mut AppState| s.select_guide_doc(doc))
        .child(
            text(doc.title())
                .font(TextStyle::new(12.0, if active { 600.0 } else { 400.0 }))
                .color(if active { g.text_primary } else { g.text_secondary })
                .grow(1.0)
                .truncate(),
        )
}

/// 清理行内 Markdown 粗体/行内代码符号，避免在纯文本渲染中露出原始 `**` 或反引号（保留脱敏占位符 `****`）。
fn strip_inline_md(line: &str) -> String {
    line.replace("****", "\u{E000}")
        .replace("**", "")
        .replace('`', "")
        .replace('\u{E000}', "****")
}

/// 解析一行中的单个 Markdown 图片语法 `![alt](path)` 或 `![alt](<path>)`。
fn parse_md_image(trimmed: &str) -> Option<(String, String)> {
    let start = trimmed.find("![")?;
    let rest = &trimmed[start + 2..];
    let alt_end = rest.find("](")?;
    let alt = rest[..alt_end].trim().to_string();
    let after = &rest[alt_end + 2..];
    let path_end = after.find(')')?;
    let raw_path = after[..path_end].trim();
    let path = raw_path
        .strip_prefix('<')
        .and_then(|s| s.strip_suffix('>'))
        .unwrap_or(raw_path)
        .trim()
        .to_string();
    if path.is_empty() {
        None
    } else {
        Some((alt, path))
    }
}

/// 提取 Markdown 文本中所有图片相对路径（供 `AppState::ensure_guide_images` 预加载）。
pub fn extract_markdown_image_paths(md: &str) -> Vec<String> {
    let mut paths = Vec::new();
    let mut in_code = false;
    for line in md.lines() {
        let t = line.trim();
        if t.starts_with("```") {
            in_code = !in_code;
            continue;
        }
        if in_code {
            continue;
        }
        if let Some((_, path)) = parse_md_image(t) {
            if !paths.contains(&path) {
                paths.push(path);
            }
        }
    }
    paths
}

/// 轻量级 Markdown 渲染器：支持 H1/H2/H3、引用提示块、有序/无序列表、图文截图内联展示与带「一键复制」按钮的代码/提示词块。
fn render_markdown(s: &AppState, g: &GlassTheme, md: &str) -> El {
    let mut root = col().w_full().gap(10.0).pb(16.0);
    let mut in_code = false;
    let mut code_lang = String::new();
    let mut code_buf: Vec<String> = Vec::new();
    let mut code_idx = 0usize;
    let mut img_idx = 0usize;

    for raw_line in md.lines() {
        let trimmed = raw_line.trim();
        if trimmed.starts_with("```") {
            if in_code {
                let code_text = code_buf.join("\n");
                let copy_payload = code_text.clone();
                let lang_label = if code_lang.is_empty() {
                    "模板 / 代码".to_string()
                } else {
                    code_lang.clone()
                };
                code_idx += 1;
                root = root.child(
                    col()
                        .key(format!("md-code-{code_idx}"))
                        .w_full()
                        .padding(12.0)
                        .gap(8.0)
                        .radius(10.0)
                        .fill(Color::BLACK.alpha(if g.dark { 0.30 } else { 0.05 }))
                        .border(1.0, g.rim_subtle)
                        .child(
                            row()
                                .w_full()
                                .center_y()
                                .justify_between()
                                .child(glass_badge(g, &lang_label, Some(g.accent)))
                                .child(
                                    glass_pill(g, true)
                                        .key(format!("md-copy-{code_idx}"))
                                        .h(26.0)
                                        .px(10.0)
                                        .on_press_tx(move |s: &mut AppState, tx: &mut Tx| {
                                            tx.copy(copy_payload.clone());
                                            s.push_toast_now("已复制到剪贴板");
                                        })
                                        .child(
                                            text("一键复制")
                                                .font(TextStyle::new(11.0, 600.0))
                                                .color(g.accent_contrast),
                                        ),
                                ),
                        )
                        .child(
                            text(code_text)
                                .font(TextStyle::new(11.8, 400.0))
                                .color(g.text_primary)
                                .selectable(true)
                                .wrap()
                                .w_full(),
                        ),
                );
                code_buf.clear();
                code_lang.clear();
                in_code = false;
            } else {
                code_lang = trimmed.trim_start_matches("```").trim().to_string();
                in_code = true;
            }
            continue;
        }
        if in_code {
            code_buf.push(raw_line.to_string());
            continue;
        }
        if trimmed.is_empty() || trimmed.starts_with("<!--") {
            continue;
        }
        if let Some((alt, path)) = parse_md_image(trimmed) {
            // 若该行图片前还有文字，先渲染文字部分
            if let Some(img_pos) = trimmed.find("![") {
                let prefix = trimmed[..img_pos].trim();
                if !prefix.is_empty() {
                    root = root.child(
                        text(strip_inline_md(prefix))
                            .font(TextStyle::new(12.5, 400.0))
                            .color(g.text_secondary)
                            .wrap()
                            .w_full(),
                    );
                }
            }
            img_idx += 1;
            let full_path = app_root_dir()
                .join("docs")
                .join("guide")
                .join(path.trim_start_matches("./").replace('/', std::path::MAIN_SEPARATOR_STR));
            if let Some(img) = s.guide_images.get(&path) {
                let open_path = full_path.clone();
                root = root.child(
                    col()
                        .key(format!("md-img-{img_idx}"))
                        .w_full()
                        .max_w(720.0)
                        .padding(6.0)
                        .gap(4.0)
                        .radius(10.0)
                        .fill(Color::BLACK.alpha(if g.dark { 0.24 } else { 0.04 }))
                        .border(1.0, g.rim_subtle)
                        .cursor(Cursor::Pointer)
                        .on_press_tx(move |_: &mut AppState, tx: &mut Tx| {
                            if open_path.is_file() {
                                let _ = tx.open_path(open_path.clone());
                            }
                        })
                        .child(
                            el().w_full()
                                .h(260.0)
                                .radius(7.0)
                                .pixels_fit(img.pixels(), SurfaceFit::Fit),
                        ),
                );
            } else {
                let open_path = full_path.clone();
                root = root.child(
                    row()
                        .key(format!("md-img-fallback-{img_idx}"))
                        .w_full()
                        .px(10.0)
                        .py(6.0)
                        .radius(8.0)
                        .fill(g.surface_sunken)
                        .border(1.0, g.rim_subtle)
                        .cursor(Cursor::Pointer)
                        .on_press_tx(move |_: &mut AppState, tx: &mut Tx| {
                            if open_path.is_file() {
                                let _ = tx.open_path(open_path.clone());
                            }
                        })
                        .child(
                            text(format!("参考截图：{}（点击查看大图）", if alt.is_empty() { &path } else { &alt }))
                                .font(TextStyle::new(11.5, 500.0))
                                .color(g.text_muted),
                        ),
                );
            }
            continue;
        }
        if let Some(h1) = trimmed.strip_prefix("# ") {
            root = root.child(
                text(strip_inline_md(h1))
                    .font(TextStyle::new(17.5, 650.0))
                    .color(g.text_primary)
                    .wrap()
                    .w_full(),
            );
        } else if let Some(h2) = trimmed.strip_prefix("## ") {
            root = root.child(
                row()
                    .w_full()
                    .pt(6.0)
                    .center_y()
                    .gap(8.0)
                    .child(el().w(3.0).h(14.0).radius(1.5).fill(g.accent))
                    .child(
                        text(strip_inline_md(h2))
                            .font(TextStyle::new(14.5, 650.0))
                            .color(g.text_primary)
                            .wrap()
                            .grow(1.0)
                            .min_w(0.0),
                    ),
            );
        } else if let Some(h3) = trimmed.strip_prefix("### ") {
            root = root.child(
                text(strip_inline_md(h3))
                    .font(TextStyle::new(13.0, 600.0))
                    .color(g.accent)
                    .wrap()
                    .w_full(),
            );
        } else if let Some(quote) = trimmed.strip_prefix("> ") {
            root = root.child(
                col()
                    .w_full()
                    .padding(11.0)
                    .radius(9.0)
                    .fill(g.accent.alpha(0.10))
                    .border(1.0, g.accent.alpha(0.32))
                    .child(
                        text(strip_inline_md(quote))
                            .font(TextStyle::new(12.2, 500.0))
                            .color(g.text_primary)
                            .wrap()
                            .w_full(),
                    ),
            );
        } else if let Some(bullet) = trimmed.strip_prefix("- ") {
            let indent = if raw_line.starts_with("  ") { 16.0 } else { 4.0 };
            root = root.child(
                row()
                    .w_full()
                    .pl(indent)
                    .gap(8.0)
                    .child(
                        text("•")
                            .font(TextStyle::new(12.5, 700.0))
                            .color(g.accent),
                    )
                    .child(
                        text(strip_inline_md(bullet))
                            .font(TextStyle::new(12.5, 400.0))
                            .color(g.text_secondary)
                            .selectable(true)
                            .wrap()
                            .grow(1.0)
                            .min_w(0.0),
                    ),
            );
        } else if trimmed
            .split_once(". ")
            .is_some_and(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
        {
            let (num, body) = trimmed.split_once(". ").unwrap();
            root = root.child(
                row()
                    .w_full()
                    .gap(9.0)
                    .child(
                        row()
                            .size(20.0, 20.0)
                            .center()
                            .radius(10.0)
                            .fill(g.accent_soft)
                            .border(1.0, g.accent_border)
                            .child(
                                text(num)
                                    .font(TextStyle::new(10.5, 700.0))
                                    .color(g.accent),
                            ),
                    )
                    .child(
                        text(strip_inline_md(body))
                            .font(TextStyle::new(12.5, 400.0))
                            .color(g.text_primary)
                            .selectable(true)
                            .wrap()
                            .grow(1.0)
                            .min_w(0.0),
                    ),
            );
        } else {
            root = root.child(
                text(strip_inline_md(trimmed))
                    .font(TextStyle::new(12.5, 400.0))
                    .color(g.text_secondary)
                    .selectable(true)
                    .wrap()
                    .w_full(),
            );
        }
    }

    root
}

/// 7 步交互式新手引导浮层（自动联动底层真实页面，半透明液态玻璃不遮挡主界面）。
pub fn onboarding_overlay(s: &AppState, g: &GlassTheme) -> Option<El> {
    if !s.show_onboarding {
        return None;
    }

    let step = s.onboarding_step.min(ONBOARDING_TOTAL_STEPS - 1);
    let (tag, title, summary, bullets): (&str, &str, &str, &[&str]) = match step {
        0 => (
            "步骤 1 / 7 · 欢迎使用",
            "欢迎来到有声书下载器（液态玻璃版）",
            "已为你默认开启 20% 整窗原生透明、iOS 液态玻璃与浅色/深色跟随系统，花 1 分钟带你熟悉核心功能。",
            &[
                "• 左侧悬浮导航栏：快速切换「首页」「我的书架」、三大在线平台与「使用说明」。",
                "• 首页顶部 4 张内凹缺口 KPI 卡片：首位「使用说明」点击直达教程与登录配置，其次为本地书库、缓存与外观。",
                "• 点击「本地有声书库」卡片右上角的圆形 ↗ 箭头，即可一键打开有声书默认保存目录。",
            ],
        ),
        1 => (
            "步骤 2 / 7 · 搜索与封面缓存",
            "三平台检索、专辑封面缩略图与表头排序",
            "当前已为你切至「懒人听书」页面（喜马拉雅、起点听书交互一致）：",
            &[
                "• 搜索结果左侧自动显示专辑封面缩略图，长标题自动换行不截断，并与书架共享缓存。",
                "• 点击曲目表头「序号」「时长」可顺序/逆序切换排序；拖动表头竖线可拉宽列宽，Shift+滚轮横移。",
                "• 「更新集数」基于缓存增量拉取新集，「重新获取」全量重抓不截断。",
            ],
        ),
        2 => (
            "步骤 3 / 7 · 登录认证与智能解析",
            "可视化「登录配置」：一键智能解析并替换 JSON",
            "在「使用说明」右上角点击「登录配置」，即可统一配置三大平台认证参数：",
            &[
                "• 智能解析：粘贴 Reqable 原始 HTTP 请求、cURL、JSON 或 Cookie，一键自动解码并填充带中文翻译的键值对。",
                "• 手动微调与直写：核对如 ClientVersion（客户端版本）等字段后点击保存，直接替换目标 JSON 文件并生效。",
                "• 抓包时务必在 Reqable 中关闭「数据脱敏」，避免字段变成纯 **** 导致 483 验证失败。",
            ],
        ),
        3 => (
            "步骤 4 / 7 · 试听与防风控下载",
            "WSOLA 变速不变调试听 & 稳妥批量下载",
            "点击任意剧集即可在底部无外壳融合播放器中直接收听：",
            &[
                "• 0.5x ~ 3.0x 变速不变调，自动记忆播放倍速与单集断点，播完自动连播下一集。",
                "• 点击「全部下载」会弹出默认音质选择，搭配「加密音频自动降级」避免下载失败。",
                "• 各平台下载间隔可在「设置 → 通用设置」独立调整：喜马拉雅默认「无间隔」以减少短期凭据过期影响，懒人听书与起点听书默认「随机 1~3 秒」降低风控。",
            ],
        ),
        4 => (
            "步骤 5 / 7 · 3D 实体仿真书架",
            "像整理真实书架一样收藏与摆放有声书",
            "已为你切至「我的书架」，支持实体仿真、网格封面与行卡列表三种视图：",
            &[
                "• 悬停抽书：书脊宽度固定不变、60fps 平滑抽出，绝不挤压或遮挡邻书。",
                "• 拖拽排序：直接按住任意书本左右/跨行拖动，松手即完成自定义摆放并持久化。",
                "• 姿态与定制：点书脊顶部 ⟲ 可切换竖立/平躺/左倾/右倾/展陈；「编辑书籍信息」窗支持自由拖动。",
            ],
        ),
        5 => (
            "步骤 6 / 7 · 外观与快捷键",
            "整窗液态玻璃透明度、自定义壁纸与鼠标侧键",
            "点击左侧栏左下角「设置」即可定制专属观感与操作习惯：",
            &[
                "• 外观材质：自由切换「iOS 液态玻璃」与「亚克力磨砂」，调节 5%–100% 整窗透明度。",
                "• 动态/静态壁纸：内置 4 套流光画布，也支持导入本地高清图片或循环静音视频背景。",
                "• 快捷键与侧键：默认支持鼠标后退/前进侧键翻页与关弹窗，全部快捷键均支持录制自定义。",
            ],
        ),
        _ => (
            "步骤 7 / 7 · 使用说明与抓包文档",
            "可折叠目录 + 图文 Markdown 教程（手动抓包 & AI 辅助抓包）",
            "已为你切至「使用说明」页面（侧栏「本地有声库」上方，首页首位卡片亦可直达）：",
            &[
                "• 左侧提供可折叠树形目录，内置三大平台各自的「手动抓包」与「AI 辅助抓包」图文教程（支持截图预览）。",
                "• 提示词/代码块自带「一键复制」，右上角可打开「登录配置」智能解析 JSON 或直接编辑 Markdown 文档。",
                "• 后续随时可在「使用说明」左下角点击「启动新手引导」重新浏览本导览。",
            ],
        ),
    };

    let mut dots = row().center_y().gap(6.0);
    for i in 0..ONBOARDING_TOTAL_STEPS {
        let active = i == step;
        let passed = i < step;
        dots = dots.child(
            el().size(if active { 22.0 } else { 7.0 }, 7.0)
                .radius(3.5)
                .fill(if active {
                    g.accent
                } else if passed {
                    g.accent.alpha(0.45)
                } else {
                    g.rim_subtle
                })
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| s.set_onboarding_step(i)),
        );
    }

    let mut bullet_col = col().w_full().gap(7.0);
    for line in bullets {
        bullet_col = bullet_col.child(
            text(*line)
                .font(TextStyle::new(12.5, 400.0))
                .color(g.text_primary)
                .wrap()
                .w_full(),
        );
    }

    let is_last = step + 1 >= ONBOARDING_TOTAL_STEPS;
    let footer = row()
        .w_full()
        .center_y()
        .justify_between()
        .pt(6.0)
        .child(
            glass_pill(g, false)
                .key("onboarding-skip")
                .h(30.0)
                .px(12.0)
                .on_press(|s: &mut AppState| s.finish_onboarding())
                .child(
                    text("跳过引导")
                        .font(TextStyle::new(12.0, 500.0))
                        .color(g.text_muted),
                ),
        )
        .child(dots)
        .child(
            row()
                .center_y()
                .gap(8.0)
                .child(if step > 0 {
                    glass_pill(g, false)
                        .key("onboarding-prev")
                        .h(30.0)
                        .px(12.0)
                        .on_press(|s: &mut AppState| s.prev_onboarding_step())
                        .child(
                            text("上一步")
                                .font(TextStyle::new(12.0, 500.0))
                                .color(g.text_primary),
                        )
                } else {
                    el()
                })
                .child(
                    glass_pill(g, true)
                        .key("onboarding-next")
                        .h(30.0)
                        .px(16.0)
                        .on_press(move |s: &mut AppState| {
                            if is_last {
                                s.finish_onboarding();
                            } else {
                                s.next_onboarding_step();
                            }
                        })
                        .child(
                            text(if is_last { "完成引导，开始使用" } else { "下一步 →" })
                                .font(TextStyle::new(12.0, 600.0))
                                .color(g.accent_contrast),
                        ),
                ),
        );

    let card = glass_modal_panel(g)
        .key("onboarding-dialog")
        .w(580.0)
        .padding(20.0)
        .gap(13.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(glass_badge(g, tag, Some(g.accent)))
                .child(
                    row()
                        .key("onboarding-close")
                        .role("button")
                        .label("关闭新手引导")
                        .size(26.0, 26.0)
                        .center()
                        .radius(7.0)
                        .fill(g.surface_pill)
                        .hover(g.surface_row_hover)
                        .cursor(Cursor::Pointer)
                        .on_press(|s: &mut AppState| s.finish_onboarding())
                        .child(text("✕").font(TextStyle::new(11.5, 600.0)).color(g.text_secondary)),
                ),
        )
        .child(
            text(title)
                .font(TextStyle::new(17.5, 650.0))
                .color(g.text_primary)
                .wrap()
                .w_full(),
        )
        .child(
            text(summary)
                .font(TextStyle::new(13.0, 400.0))
                .color(g.text_secondary)
                .wrap()
                .w_full(),
        )
        .child(
            col()
                .w_full()
                .padding(12.0)
                .gap(8.0)
                .radius(10.0)
                .fill(g.surface_sunken)
                .border(1.0, g.rim_subtle)
                .child(bullet_col),
        )
        .child(footer);

    Some(
        el().key("onboarding-backdrop")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .fill(Color::BLACK.alpha(if g.dark { 0.20 } else { 0.10 }))
            .child(
                row()
                    .pin(Some(240.0), None, Some(24.0), Some(34.0))
                    .center()
                    .child(card),
            ),
    )
}

/// 根据新手引导步数自动切换到对应的真实界面，实现所见即所得的联动导览。
pub fn page_for_onboarding_step(step: usize) -> NavPage {
    match step {
        0 => NavPage::Overview,
        1..=3 => NavPage::Lrts,
        4 => NavPage::Bookshelf,
        5 => NavPage::Overview,
        _ => NavPage::Guide,
    }
}
