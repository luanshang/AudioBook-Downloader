//! 「使用说明」中心（左右结构 + 左侧可折叠树形子菜单 + Markdown 教程动态渲染）与交互式「新手引导」浮层。
//!
//! 教程文档骨架位于 `docs/guide/*.md`：开发/源码目录下优先实时读取磁盘 `.md` 文件，
//! 安装版自动回退至编译期内嵌副本，方便用户直接填充细节并即时预览。

use crate::core::settings::app_root_dir;
use crate::ui::state::{GuideDoc, NavPage};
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

pub(super) fn strip_inline_md(line: &str) -> String {
    line.replace("****", "\u{E000}")
        .replace("**", "")
        .replace('`', "")
        .replace('\u{E000}', "****")
}

/// 解析一行中的单个 Markdown 图片语法 `![alt](path)` 或 `![alt](<path>)`。
pub(super) fn parse_md_image(trimmed: &str) -> Option<(String, String)> {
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
