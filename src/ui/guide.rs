//! 「使用说明」中心与交互式「新手引导」浮层：
//! - 使用说明：快速上手、手动用法（含 App 抓包详细步骤）、使用 AI 辅助用法（带一键复制提示词）、常见问题与快捷键；
//! - 新手引导：7 步联动真实页面的沉浸式液态玻璃导览，首次同意免责声明后自动启动，也可随时重播。

use crate::ui::glass::{
    GlassTheme, glass_badge, glass_card, glass_modal_panel, glass_pill, glass_row,
};
use crate::ui::scrollable_box;
use crate::ui::state::{AppState, GuideTab, NavPage};
use rune::{Color, Cursor, El, TextStyle, Tx, col, el, row, text};
use rune_kit::Kit;

pub const ONBOARDING_TOTAL_STEPS: usize = 7;

const AI_PROMPT_SNIFF: &str = "请帮我把下面这份懒人听书 App 抓包记录整理成 `lrts_app_auth.json` 格式：\n\
1. 提取请求头和参数中的 token、uid/userId、deviceId、sign、cookie、userAgent、appVersion 等字段；\n\
2. 保留原始未脱敏值，直接输出可直接粘贴进软件「懒人听书 -> 用户登录 -> App 模式」的标准 JSON；\n\
3. 如果缺少 token 或关键鉴权字段，请明确告诉我应该去哪个接口重新抓包。\n\n\
【在此粘贴 cURL 或原始请求头】";

const AI_PROMPT_MCP: &str = "请通过已连接的抓包工具（如 Reqable MCP），帮我筛选最近 5 分钟内发往懒人听书（lrts / dting）的 HTTPS 请求：\n\
1. 优先查找 batchGetListenPath、专辑详情或播放地址接口；\n\
2. 检查是否存在数据脱敏（如 ****），确认完整提取 token、cookie、deviceId 等鉴权头；\n\
3. 生成可直接导入本软件的认证 JSON，注意不要把任何敏感凭证提交到 Git 仓库。";

const AI_PROMPT_DEBUG: &str = "我在使用「有声书下载器」时遇到报错，请帮我定位原因并给出修复步骤：\n\
- 报错提示：【在此粘贴软件右下角复制的错误文本】\n\
- 当前平台与模式：【懒人听书（微信/App）/ 喜马拉雅 / 起点听书】\n\
- 音质与设置：【标准/高清/极致，加密自动降级是否开启】\n\
- 日志片段（位于 %LOCALAPPDATA%\\AudioBook Downloader\\logs\\）：【在此粘贴最近 20 行日志】";

const AI_PROMPT_COVER: &str = "请为有声小说《【书名】》设计一张竖版精装书封与配套书脊视觉方案：\n\
1. 给出 3:4 封面图与窄条书脊图的 AI 绘图提示词（中英双语），避免画面边缘杂乱以适配 3D 书架曲面折光；\n\
2. 推荐最契合该书题材的「拟真书脊款式」（文库贴签 / 拼色头天 / 极简烫印 / 东方金丝 / 先锋画册 / 封面书脊）。";

/// 「使用说明」主页面（从侧边栏左下角「设置」上方入口进入）。
pub fn view(s: &AppState, k: &Kit, g: &GlassTheme) -> El {
    let tab_bar = row()
        .w_full()
        .center_y()
        .justify_between()
        .gap(8.0)
        .child(
            row()
                .center_y()
                .gap(6.0)
                .child(guide_tab_pill(
                    g,
                    "guide-tab-quick",
                    "快速上手",
                    s.guide_tab == GuideTab::QuickStart,
                    GuideTab::QuickStart,
                ))
                .child(guide_tab_pill(
                    g,
                    "guide-tab-manual",
                    "手动用法（含 App 抓包）",
                    s.guide_tab == GuideTab::Manual,
                    GuideTab::Manual,
                ))
                .child(guide_tab_pill(
                    g,
                    "guide-tab-ai",
                    "使用 AI 的用法",
                    s.guide_tab == GuideTab::AiUsage,
                    GuideTab::AiUsage,
                ))
                .child(guide_tab_pill(
                    g,
                    "guide-tab-faq",
                    "常见问题与快捷键",
                    s.guide_tab == GuideTab::Faq,
                    GuideTab::Faq,
                )),
        )
        .child(
            glass_pill(g, true)
                .key("guide-replay-onboarding")
                .h(30.0)
                .px(12.0)
                .on_press(|s: &mut AppState| s.start_onboarding())
                .child(
                    text("✦ 启动新手引导")
                        .font(TextStyle::new(12.0, 600.0))
                        .color(g.accent_contrast),
                ),
        );

    let body = match s.guide_tab {
        GuideTab::QuickStart => build_quick_start(g),
        GuideTab::Manual => build_manual_and_sniff(g),
        GuideTab::AiUsage => build_ai_usage(g),
        GuideTab::Faq => build_faq_and_shortcuts(g),
    };

    glass_card(g)
        .key("page-guide")
        .w_full()
        .h_full()
        .min_h(0.0)
        .padding(18.0)
        .gap(12.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    row()
                        .center_y()
                        .gap(10.0)
                        .child(
                            text("使用说明与上手指南")
                                .font(TextStyle::new(16.0, 650.0))
                                .color(g.text_primary),
                        )
                        .child(glass_badge(
                            g,
                            "手动抓包 · AI 协作 · 新手引导",
                            Some(g.accent),
                        )),
                ),
        )
        .child(tab_bar)
        .child(scrollable_box("guide-scroll", k, body))
}

fn guide_tab_pill(
    g: &GlassTheme,
    key: &'static str,
    label: &'static str,
    active: bool,
    tab: GuideTab,
) -> El {
    glass_pill(g, active)
        .key(key)
        .h(30.0)
        .px(12.0)
        .on_press(move |s: &mut AppState| s.guide_tab = tab)
        .child(
            text(label)
                .font(TextStyle::new(12.0, if active { 600.0 } else { 500.0 }))
                .color(if active { g.accent_contrast } else { g.text_primary }),
        )
}

fn section_card(g: &GlassTheme, badge: &str, title: &str, children: Vec<El>) -> El {
    let mut card = col()
        .w_full()
        .padding(14.0)
        .gap(10.0)
        .radius(12.0)
        .fill(g.surface_sunken)
        .border(1.0, g.rim_subtle)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(glass_badge(g, badge, Some(g.accent)))
                .child(
                    text(title)
                        .font(TextStyle::new(14.0, 650.0))
                        .color(g.text_primary),
                ),
        );
    for c in children {
        card = card.child(c);
    }
    card
}

fn step_line(g: &GlassTheme, num: &str, heading: &str, detail: &str) -> El {
    row()
        .w_full()
        .gap(10.0)
        .child(
            row()
                .size(22.0, 22.0)
                .center()
                .radius(11.0)
                .fill(g.accent_soft)
                .border(1.0, g.accent_border)
                .child(
                    text(num)
                        .font(TextStyle::new(11.0, 700.0))
                        .color(g.accent),
                ),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(3.0)
                .child(
                    text(heading)
                        .font(TextStyle::new(13.0, 600.0))
                        .color(g.text_primary)
                        .wrap()
                        .w_full(),
                )
                .child(
                    text(detail)
                        .font(TextStyle::new(12.0, 400.0))
                        .color(g.text_secondary)
                        .wrap()
                        .w_full(),
                ),
        )
}

fn tip_banner(g: &GlassTheme, title: &str, body: &str, accent_color: Color) -> El {
    col()
        .w_full()
        .padding(11.0)
        .gap(4.0)
        .radius(9.0)
        .fill(accent_color.alpha(0.11))
        .border(1.0, accent_color.alpha(0.35))
        .child(
            text(title)
                .font(TextStyle::new(12.5, 650.0))
                .color(accent_color),
        )
        .child(
            text(body)
                .font(TextStyle::new(12.0, 400.0))
                .color(g.text_primary)
                .wrap()
                .w_full(),
        )
}

fn copyable_prompt_card(
    g: &GlassTheme,
    key: &'static str,
    badge: &str,
    title: &str,
    desc: &str,
    prompt_text: &'static str,
) -> El {
    col()
        .w_full()
        .padding(14.0)
        .gap(9.0)
        .radius(12.0)
        .fill(g.surface_sunken)
        .border(1.0, g.rim_subtle)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(8.0)
                .child(
                    row()
                        .center_y()
                        .gap(8.0)
                        .child(glass_badge(g, badge, Some(g.accent)))
                        .child(
                            text(title)
                                .font(TextStyle::new(13.5, 650.0))
                                .color(g.text_primary),
                        ),
                )
                .child(
                    glass_pill(g, true)
                        .key(key)
                        .h(28.0)
                        .px(11.0)
                        .on_press_tx(move |s: &mut AppState, tx: &mut Tx| {
                            tx.copy(prompt_text.to_string());
                            s.push_toast_now("已复制 AI 提示词模板，直接粘贴给 AI 即可");
                        })
                        .child(
                            text("一键复制提示词")
                                .font(TextStyle::new(11.5, 600.0))
                                .color(g.accent_contrast),
                        ),
                ),
        )
        .child(
            text(desc)
                .font(TextStyle::new(12.0, 400.0))
                .color(g.text_secondary)
                .wrap()
                .w_full(),
        )
        .child(
            col()
                .w_full()
                .padding(10.0)
                .radius(8.0)
                .fill(Color::BLACK.alpha(if g.dark { 0.28 } else { 0.05 }))
                .border(1.0, g.divider)
                .child(
                    text(prompt_text)
                        .font(TextStyle::new(11.5, 400.0))
                        .color(g.text_primary)
                        .selectable(true)
                        .wrap()
                        .w_full(),
                ),
        )
}

fn build_quick_start(g: &GlassTheme) -> El {
    col()
        .w_full()
        .gap(12.0)
        .pb(12.0)
        .child(section_card(
            g,
            "核心流程",
            "四步完成检索、试听、收藏与下载",
            vec![
                step_line(
                    g,
                    "1",
                    "选择在线平台并搜索专辑",
                    "左侧导航提供「懒人听书」「喜马拉雅」「起点听书」。点击「搜索（缓存）」会秒开本地缓存与封面缩略图；点击「重新搜索」会在线拉取最新结果并同步刷新封面缓存。",
                ),
                step_line(
                    g,
                    "2",
                    "加载剧集：更新集数 vs 重新获取",
                    "选中搜索结果即可加载剧集列表。「更新集数」基于上次缓存增量拉取新集，「重新获取」则会全量重新抓取并覆盖缓存（支持自动温和节流防限流）。",
                ),
                step_line(
                    g,
                    "3",
                    "原生试听、WSOLA 变速不变调与自动连播",
                    "点击任意集数即可通过底部无外壳播放器直接试听：支持 0.5x~3.0x 变速不变调、自动记忆倍速与单集播放断点，播完一集后自动切到下一集。",
                ),
                step_line(
                    g,
                    "4",
                    "批量下载与 3D 书架管理",
                    "支持「下载选中」「分区下载」「全部下载（弹出默认音质选择）」，按专辑名自动建目录；点击「加入书架」即可在「我的书架」中以 3D 实体仿真书架展示并自由拖拽摆放。",
                ),
            ],
        ))
        .child(section_card(
            g,
            "三平台对比",
            "懒人听书 / 喜马拉雅 / 起点听书差异一览",
            vec![
                glass_row(g, false)
                    .padding(10.0)
                    .child(
                        col()
                            .w_full()
                            .gap(4.0)
                            .child(text("懒人听书（支持微信模式 / App 模式）").font(TextStyle::new(13.0, 600.0)).color(g.text_primary))
                            .child(text("适合绝大多数中文有声书。推荐使用微信模式（只需 Cookie）；若需要更高音质或个人已购权限，可切换 App 模式并按「手动用法」中的抓包步骤导入认证 JSON。").font(TextStyle::new(12.0, 400.0)).color(g.text_secondary).wrap().w_full()),
                    ),
                glass_row(g, false)
                    .padding(10.0)
                    .child(
                        col()
                            .w_full()
                            .gap(4.0)
                            .child(text("喜马拉雅（免登录可解析，支持加密音频解密）").font(TextStyle::new(13.0, 600.0)).color(g.text_primary))
                            .child(text("直接粘贴专辑链接或纯数字 ID 即可解析曲目与封面。内置密链解密逻辑，并支持在设置中开启「加密音频自动降级」以获取可播放/可下载的明文音质。").font(TextStyle::new(12.0, 400.0)).color(g.text_secondary).wrap().w_full()),
                    ),
                glass_row(g, false)
                    .padding(10.0)
                    .child(
                        col()
                            .w_full()
                            .gap(4.0)
                            .child(text("起点听书（关键词搜索与独立 Cookie 会话）").font(TextStyle::new(13.0, 600.0)).color(g.text_primary))
                            .child(text("输入书名检索有声书并展示封面缩略图，点击即可展开章节试听；需听 VIP 章节时可在页面右上角「用户登录」填入起点网页 Cookie。").font(TextStyle::new(12.0, 400.0)).color(g.text_secondary).wrap().w_full()),
                    ),
            ],
        ))
        .child(tip_banner(
            g,
            "快捷入口提示",
            "前往「音频库 → 概览」，点击第一张「本地有声书库」卡片右上角的内凹圆形 ↗ 按钮，即可直接打开有声书默认保存目录。",
            g.accent,
        ))
}

fn build_manual_and_sniff(g: &GlassTheme) -> El {
    col()
        .w_full()
        .gap(12.0)
        .pb(12.0)
        .child(section_card(
            g,
            "方式一 · 推荐",
            "手动用法：懒人听书「微信模式」与喜马拉雅 / 起点 Cookie 获取",
            vec![
                step_line(
                    g,
                    "1",
                    "懒人听书（微信模式 · 最省心）",
                    "在电脑浏览器或抓包工具中登录懒人听书微信小程序/网页版，复制完整 Request Header 中的 Cookie 字段；进入软件「懒人听书 → 用户登录 → 微信模式」，粘贴后点击保存即可立即生效。",
                ),
                step_line(
                    g,
                    "2",
                    "喜马拉雅 / 起点听书（网页 F12 获取 Cookie）",
                    "用 Chrome / Edge 打开对应官网并登录账号 → 按 F12 打开开发者工具 → 切到 Network（网络）面板 → 刷新页面 → 任意点一条主站请求 → 在 Request Headers 中复制 Cookie 整行 → 粘贴至本软件对应页面的「用户登录」窗口保存。",
                ),
                step_line(
                    g,
                    "3",
                    "防风控下载与音质自动降级设置",
                    "打开左下角「设置 → 通用设置」：① 批量下载超过 20 集时，建议将「下载间隔」设为「随机 1~3 秒」或「2 秒」；② 保持「加密音频自动降级」开启，避免高清/极致加密流导致下载失败或无法播放。",
                ),
            ],
        ))
        .child(section_card(
            g,
            "方式二 · 进阶",
            "抓包移动端 App 详细步骤（懒人听书 App 模式认证 JSON）",
            vec![
                step_line(
                    g,
                    "1",
                    "准备抓包工具并开启 HTTPS 解密",
                    "在电脑安装抓包工具（推荐 Reqable，也可用 Charles / Fiddler / 手机端小黄鸟 HttpCanary）。启动后开启「HTTPS 代理 / SSL 抓包」，记下本机局域网 IP（如 192.168.1.10）与代理端口（Reqable 默认 9000，Charles 默认 8888）。",
                ),
                step_line(
                    g,
                    "2",
                    "手机与电脑连接同一 Wi-Fi 并配置代理",
                    "在手机 Wi-Fi 详情中将代理改为「手动」，服务器填电脑局域网 IP，端口填抓包工具端口。注意：Windows 防火墙若弹出拦截提示，请务必允许抓包工具通过专用网络。",
                ),
                step_line(
                    g,
                    "3",
                    "手机安装并信任抓包工具的 CA 根证书",
                    "用手机浏览器访问抓包工具的证书下载页（如 Reqable 扫码或访问 reqable.com/ca，Charles 访问 chls.pro/ssl）：\n• iOS：下载描述文件 → 设置 → 通用 → VPN 与设备管理安装 → 再到「设置 → 通用 → 关于本机 → 证书信任设置」开启完全信任。\n• Android：设置 → 安全 → 加密与凭据 → 安装证书 → CA 证书（部分高版本系统需用 Reqable 协同模式或免 Root 虚拟空间抓包）。",
                ),
                step_line(
                    g,
                    "4",
                    "关闭数据脱敏并过滤目标请求（关键步骤！）",
                    "在抓包工具设置中务必关闭「数据脱敏 / 隐藏敏感头」，否则导出的 token、cookie 会变成 **** 导致软件报 status=483 请求验证失败！然后在过滤器中输入 lrts 或 dting。",
                ),
                step_line(
                    g,
                    "5",
                    "在手机 App 内触发请求并提取认证参数",
                    "打开手机「懒人听书」App 并确保已登录，随便点开一部专辑并点击播放 1 集。回到电脑抓包列表，找到播放或章节接口（如 batchGetListenPath 或专辑章节列表请求），查看其 Request Headers 与 Query 参数，提取 token、uid/userId、deviceId、sign、cookie、user-agent 等字段整理为 JSON。",
                ),
                step_line(
                    g,
                    "6",
                    "导入软件并立即生效",
                    "进入软件「懒人听书 → 用户登录 → 切到 App 模式」，将 JSON 粘贴到文本框并点击保存（会自动同步保存到 config/lrts_app_auth.json）。保存后无需重启，直接搜索或点击播放即可验证是否生效。",
                ),
            ],
        ))
        .child(tip_banner(
            g,
            "安全与故障排查提醒",
            "① 抓包得到的 token、cookie、deviceId 属于个人敏感凭证，仅保存在本机，切勿截图外发或提交至 GitHub。\n② 若出现 batchGetListenPath status=483 请求验证失败，90% 是因为抓包时未关闭数据脱敏、缺少 token 字段或登录态已过期，重新抓包补全保存即可。",
            g.warning,
        ))
}

fn build_ai_usage(g: &GlassTheme) -> El {
    col()
        .w_full()
        .gap(12.0)
        .pb(12.0)
        .child(tip_banner(
            g,
            "为什么推荐配合 AI 使用？",
            "手动从几十行抓包头里拼 JSON、看报错日志或调 FFmpeg 参数既枯燥又容易漏字段。下面提供 4 套可直接一键复制的提示词模板，配合任意对话式 AI（或带 Reqable MCP 的 AI 编程助手）可将配置时间缩短到 30 秒以内。",
            g.accent,
        ))
        .child(copyable_prompt_card(
            g,
            "copy-ai-sniff",
            "场景 1 · 抓包转 JSON",
            "把 cURL / 抓包原始请求头直接丢给 AI 生成 App 认证 JSON",
            "在 Reqable / Charles 右键目标请求选择「Copy as cURL」或复制 Request Headers，连同下方提示词发给 AI，即可得到格式零错误的标准 JSON。",
            AI_PROMPT_SNIFF,
        ))
        .child(copyable_prompt_card(
            g,
            "copy-ai-mcp",
            "场景 2 · MCP 自动抓包",
            "搭配 Reqable MCP 等工具，让 AI 直接读取抓包记录并补全凭证",
            "如果你在支持 MCP 的 AI 客户端中开启了 Reqable MCP，只需在手机点一下播放，再发送下方指令，AI 会自动筛选请求、检查是否脱敏并输出完整配置。",
            AI_PROMPT_MCP,
        ))
        .child(copyable_prompt_card(
            g,
            "copy-ai-debug",
            "场景 3 · 智能排错",
            "遇到 483 / 加密音频 / 播放异常时让 AI 秒级定位",
            "本软件右下角弹出的错误提示文字支持鼠标直接划选复制；配合日志目录 %LOCALAPPDATA%\\AudioBook Downloader\\logs\\ 发给 AI 即可快速给出修复方案。",
            AI_PROMPT_DEBUG,
        ))
        .child(copyable_prompt_card(
            g,
            "copy-ai-cover",
            "场景 4 · 3D 书架定制",
            "用 AI 为你的 3D 书架定制专属精装封面与书脊图",
            "将 AI 生成的本地图片通过「我的书架 → 书本姿态栏 → 编辑书籍信息 → 封面/书脊本地相册」导入（软件已内置自动缩放转码，支持 4K/8K/11K 超大图无压力）。",
            AI_PROMPT_COVER,
        ))
}

fn build_faq_and_shortcuts(g: &GlassTheme) -> El {
    col()
        .w_full()
        .gap(12.0)
        .pb(12.0)
        .child(section_card(
            g,
            "常见问题",
            "高频问题快速解答",
            vec![
                step_line(
                    g,
                    "Q1",
                    "为什么一打开窗口是半透明的？想调深或切换亚克力怎么改？",
                    "软件默认启用 Windows 11 原生透明毛玻璃与 20% iOS 液态玻璃通透度。可在左下角「设置 → 壁纸与液态玻璃」中自由拖动「整窗透明度（5%–100%）」、点选快捷档位，或切换「亚克力磨砂」材质。",
                ),
                step_line(
                    g,
                    "Q2",
                    "3D 书架怎么调整书本顺序、姿态或自定义尺寸与封面？",
                    "① 调整顺序：直接按住任意书本左右/跨行拖动，看到发光竖线松手即可；② 调整姿态：点击书脊顶部 ⟲ 按钮或右上角「调整摆放」，支持竖立/平躺/左倾/右倾/展陈；③ 定制封面与尺寸：在姿态栏点击「编辑书籍信息」，弹窗标题栏支持按住自由拖动，边改边看书架实时预览。",
                ),
                step_line(
                    g,
                    "Q3",
                    "为什么选高清/极致音质下载失败，或者自动变成了标准音质？",
                    "部分平台的高清/极致音质为版权加密流。软件默认开启「加密音频自动降级」，检测到加密音频时会自动回退到可正常播放与离线保存的低一档明文音质；可在「设置 → 通用设置」中调整此开关。",
                ),
                step_line(
                    g,
                    "Q4",
                    "下载的文件、配置和日志保存在哪里？",
                    "音频默认保存在系统下载目录或你在「设置 → 通用设置」指定的文件夹（概览页「本地有声书库」右上角 ↗ 可一键直达）；安装版配置与日志持久化在 %LOCALAPPDATA%\\AudioBook Downloader\\。",
                ),
            ],
        ))
        .child(section_card(
            g,
            "快捷键速查",
            "默认快捷键与鼠标侧键（可在「设置 → 快捷键与鼠标侧键」自定义）",
            vec![
                step_line(
                    g,
                    "⌨",
                    "鼠标侧键导航",
                    "鼠标后退侧键（侧键 1）= 关闭弹窗 / 返回上一页；鼠标前进侧键（侧键 2）= 前进到下一页。",
                ),
                step_line(
                    g,
                    "⌨",
                    "播放与界面快捷控制",
                    "Ctrl + 空格 = 播放 / 暂停；Ctrl + ← / → = 上一集 / 下一集；Ctrl + , = 打开/关闭设置；Ctrl + 2 = 跳转我的书架；Ctrl + Shift + T = 切换深浅外观。",
                ),
            ],
        ))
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
            "已为你默认开启 20% 整窗原生透明与 iOS 液态玻璃通透界面，花 1 分钟带你熟悉全部核心功能。",
            &[
                "• 左侧悬浮导航栏：快速切换「概览」「我的书架」与三大在线平台。",
                "• 顶部 4 张内凹缺口 KPI 卡片：实时汇总本地音频数、加载曲目、搜索缓存与外观浓度。",
                "• 点击「本地有声书库」卡片右上角的圆形 ↗ 箭头，即可一键打开有声书默认保存目录。",
            ],
        ),
        1 => (
            "步骤 2 / 7 · 搜索与封面缓存",
            "三平台检索、专辑封面缩略图与智能缓存",
            "当前已为你切至「懒人听书」页面（喜马拉雅、起点听书交互一致）：",
            &[
                "• 搜索结果左侧会自动显示专辑封面缩略图，一眼区分同名不同演播版本，并与书架共享缓存。",
                "• 「搜索（缓存）」秒开历史结果与本地封面；「重新搜索」在线刷新结果并同步更新封面。",
                "• 加载剧集后，「更新集数」基于缓存增量拉取新集，「重新获取」全量重抓不截断。",
            ],
        ),
        2 => (
            "步骤 3 / 7 · 登录认证与抓包",
            "配置登录态（微信模式 / App 抓包 / Cookie）",
            "不同平台的登录门槛各不相同，按需配置即可：",
            &[
                "• 懒人听书：默认「微信模式」最简单，只需填入 Cookie；如需 App 模式，可按抓包教程导入 JSON。",
                "• 喜马拉雅：支持免登录直接粘贴专辑链接/ID 解析，并内置密链解密。",
                "• 抓包时务必在 Reqable / Charles 中关闭「数据脱敏」，避免缺少 token 导致 483 验证失败。",
            ],
        ),
        3 => (
            "步骤 4 / 7 · 试听与防风控下载",
            "WSOLA 变速不变调试听 & 稳妥批量下载",
            "点击任意剧集即可在底部无外壳融合播放器中直接收听：",
            &[
                "• 0.5x ~ 3.0x 变速不变调，自动记忆播放倍速与单集断点，播完自动连播下一集。",
                "• 点击「全部下载」会弹出默认音质选择，搭配「加密音频自动降级」避免下载失败。",
                "• 批量下载大量集数前，建议到「设置 → 通用设置」将下载间隔设为「随机 1~3 秒」降低风控。",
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
            "步骤 7 / 7 · 使用说明与 AI 玩法",
            "随时查阅抓包详图步骤 & 一键复制 AI 提示词",
            "已为你切至侧栏「使用说明」页面（位于左下角「设置」上方）：",
            &[
                "• 「手动用法」标签页包含完整的手机代理配置、CA 证书信任与 App 抓包 6 步详解。",
                "• 「使用 AI 的用法」提供 4 套一键复制提示词，可让 AI 帮你把抓包记录秒转 JSON 或排查日志。",
                "• 后续随时可在「使用说明」右上角点击「启动新手引导」重新浏览本导览。",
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
        .border_sides([1.0, 0.0, 0.0, 0.0], g.divider)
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

    // 底部居中偏右悬浮展示，不压黑整屏，方便用户边看引导边观察背后实时切换的真实界面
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
