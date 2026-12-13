//! 平台登录配置界面（JSON 键值对可视化编辑 + 智能解析自动填充）。
//!
//! 入口位于「使用说明」页面，支持：
//! - 懒人听书 (App 签名 JSON -> `config/lrts_app_auth.json`)
//! - 懒人听书 (微信 Cookie -> `config/settings.json`)
//! - 喜马拉雅 (Cookie -> `config/settings.json`)
//! - 起点听书 (Cookie -> `config/settings.json`)

use crate::core::settings::{
    config_dir, lrts_auth_file, normalize_cookie, qidian_auth_file, ximalaya_auth_file,
};
use crate::core::ximalaya_api::parse_ximalaya_capture;
use crate::ui::glass::{
    GlassTheme, glass_badge, glass_card, glass_modal_panel, glass_pill, icon_sparkle,
};
use crate::ui::scrollable_box;
use crate::ui::state::{AppState, GuideDoc};
use rune::tok::motion;
use rune::{Color, Cursor, El, TextStyle, Tx, col, el, row, text};
use rune_kit::{Kit, TextArea, TextInput};
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoginConfigPlatform {
    LrtsApp,
    LrtsWechat,
    Ximalaya,
    XimalayaClient,
    Qidian,
    QidianApp,
}

impl LoginConfigPlatform {
    pub const ALL: [LoginConfigPlatform; 6] = [
        Self::LrtsApp,
        Self::LrtsWechat,
        Self::Ximalaya,
        Self::XimalayaClient,
        Self::Qidian,
        Self::QidianApp,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::LrtsApp => "懒人听书 (App)",
            Self::LrtsWechat => "懒人听书 (微信)",
            Self::Ximalaya => "喜马拉雅 (网页)",
            Self::XimalayaClient => "喜马拉雅 (PC 客户端)",
            Self::Qidian => "起点听书 (网页)",
            Self::QidianApp => "起点听书 (App)",
        }
    }

    pub fn target_file_label(self) -> &'static str {
        match self {
            Self::LrtsApp => "config/lrts_app_auth.json",
            Self::XimalayaClient => "config/ximalaya_client_auth.json",
            Self::QidianApp => "config/qidian_app_auth.json",
            Self::LrtsWechat | Self::Ximalaya | Self::Qidian => "config/settings.json",
        }
    }

    pub fn target_file_path(self) -> PathBuf {
        match self {
            Self::LrtsApp => lrts_auth_file(),
            Self::XimalayaClient => ximalaya_auth_file(),
            Self::QidianApp => qidian_auth_file(),
            Self::LrtsWechat | Self::Ximalaya | Self::Qidian => {
                config_dir().join("settings.json")
            }
        }
    }

    pub fn from_guide_doc(doc: GuideDoc) -> Self {
        match doc {
            GuideDoc::XmManualSniff | GuideDoc::XmAiSniff => Self::XimalayaClient,
            GuideDoc::QdManualSniff | GuideDoc::QdAiSniff => Self::QidianApp,
            _ => Self::LrtsApp,
        }
    }

    pub fn fields(self) -> &'static [LoginFieldSpec] {
        match self {
            Self::LrtsApp => LRTS_APP_FIELDS,
            Self::LrtsWechat => LRTS_WECHAT_FIELDS,
            Self::Ximalaya => XIMALAYA_FIELDS,
            Self::XimalayaClient => XIMALAYA_CLIENT_FIELDS,
            Self::Qidian => QIDIAN_FIELDS,
            Self::QidianApp => QIDIAN_APP_FIELDS,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct LoginFieldSpec {
    pub key: &'static str,
    pub zh: &'static str,
    pub placeholder: &'static str,
}

impl LoginFieldSpec {
    pub fn display_label(&self) -> String {
        format!("{}（{}）", self.key, self.zh)
    }
}

pub const LRTS_APP_FIELDS: &[LoginFieldSpec] = &[
    LoginFieldSpec { key: "token", zh: "登录令牌", placeholder: "抓包 Query 中的 token" },
    LoginFieldSpec { key: "imei", zh: "设备标识 IMEI", placeholder: "抓包 Query 中的 imei" },
    LoginFieldSpec { key: "lrid", zh: "懒人用户 ID", placeholder: "抓包 Query 中的 lrid" },
    LoginFieldSpec { key: "duId", zh: "设备唯一 ID", placeholder: "抓包 Query 中的 duId" },
    LoginFieldSpec { key: "sc", zh: "请求签名", placeholder: "抓包 Query 中的 sc" },
    LoginFieldSpec { key: "ts", zh: "毫秒时间戳", placeholder: "13 位时间戳（ts / timestamp）" },
    LoginFieldSpec { key: "ostar36", zh: "设备指纹 Ostar36", placeholder: "抓包 Query 中的 ostar36" },
    LoginFieldSpec { key: "qimei36", zh: "腾讯设备指纹 QIMEI36", placeholder: "请求头中的 qimei36" },
    LoginFieldSpec { key: "ClientVersion", zh: "客户端版本", placeholder: "如 8.8.29" },
    LoginFieldSpec { key: "User-Agent", zh: "客户端标识 UA", placeholder: "如 Android15/yyting/..." },
    LoginFieldSpec { key: "model", zh: "设备型号", placeholder: "如 V2284A" },
    LoginFieldSpec { key: "nonce", zh: "随机防重放串", placeholder: "请求头中的 nonce" },
    LoginFieldSpec { key: "shield_token", zh: "风控盾令牌", placeholder: "请求头中的 shield_token" },
    LoginFieldSpec { key: "shield_version", zh: "风控盾版本", placeholder: "如 1_20250708" },
    LoginFieldSpec { key: "Host", zh: "接口主机域名", placeholder: "如 gzapi.mting.info 或 shapi.mting.info" },
    LoginFieldSpec { key: "nwt", zh: "网络类型", placeholder: "通常为 1 或 0" },
    LoginFieldSpec { key: "q", zh: "渠道版本标识", placeholder: "如 2218" },
    LoginFieldSpec { key: "mode", zh: "请求模式", placeholder: "通常为 0" },
    LoginFieldSpec { key: "userMode", zh: "用户模式", placeholder: "如 1097865" },
    LoginFieldSpec { key: "app_base", zh: "自定义接口根地址", placeholder: "可选，如 https://gzapi.mting.info/yyting" },
];

pub const LRTS_WECHAT_FIELDS: &[LoginFieldSpec] = &[
    LoginFieldSpec {
        key: "lrts_cookie",
        zh: "微信小程序 Cookie",
        placeholder: "粘贴从微信懒人听书小程序请求中获取的 Cookie",
    },
    LoginFieldSpec {
        key: "lrts_mode",
        zh: "当前运行模式",
        placeholder: "wechat 或 app",
    },
];

pub const XIMALAYA_FIELDS: &[LoginFieldSpec] = &[
    LoginFieldSpec {
        key: "ximalaya_cookie",
        zh: "喜马拉雅网页 Cookie",
        placeholder: "包含 1&_token=... 等字段的完整 Cookie",
    },
];

pub const XIMALAYA_CLIENT_FIELDS: &[LoginFieldSpec] = &[
    LoginFieldSpec {
        key: "1&_token",
        zh: "PC 客户端登录令牌",
        placeholder: "如 <uid>&<token>（抓包 Cookie 中的 1&_token）",
    },
    LoginFieldSpec {
        key: "1&_device",
        zh: "PC 客户端设备标识",
        placeholder: "如 win32&<uuid>&4.0.15",
    },
    LoginFieldSpec {
        key: "1_l_flag",
        zh: "登录状态标记",
        placeholder: "抓包 Cookie 中的 1_l_flag（可选）",
    },
    LoginFieldSpec {
        key: "1&remember_me",
        zh: "记住登录状态",
        placeholder: "通常为 y",
    },
    LoginFieldSpec {
        key: "xm-sign",
        zh: "客户端签名 xm-sign",
        placeholder: "抓包请求头中的 xm-sign（下载 VIP 音频必需，格式 <browserId>&&<sessionId>）",
    },
    LoginFieldSpec {
        key: "User-Agent",
        zh: "PC 客户端标识 UA",
        placeholder: "Electron/19.1.1 4.0.15（留空自动使用内置 PC UA）",
    },
    LoginFieldSpec {
        key: "Cookie",
        zh: "完整喜马拉雅 Cookie",
        placeholder: "智能解析后自动提取并规范化",
    },
];

pub const QIDIAN_FIELDS: &[LoginFieldSpec] = &[
    LoginFieldSpec {
        key: "qidian_cookie",
        zh: "起点网页登录 Cookie",
        placeholder: "包含 _csrfToken / ywguid 等字段的完整 Cookie",
    },
];

pub const QIDIAN_APP_FIELDS: &[LoginFieldSpec] = &[
    LoginFieldSpec { key: "Cookie", zh: "起点 App 登录 Cookie", placeholder: "抓包请求头中的完整 Cookie" },
    LoginFieldSpec { key: "YWGuid", zh: "阅文用户 ID", placeholder: "抓包请求中的 ywguid / YWGuid" },
    LoginFieldSpec { key: "_csrfToken", zh: "CSRF 校验令牌", placeholder: "抓包中的 _csrfToken" },
    LoginFieldSpec { key: "token", zh: "登录令牌", placeholder: "抓包请求中的 token（如有）" },
    LoginFieldSpec { key: "Authorization", zh: "身份认证头", placeholder: "请求头中的 Authorization（如有）" },
    LoginFieldSpec { key: "QIMEI36", zh: "腾讯设备指纹 QIMEI36", placeholder: "请求头中的 QIMEI36 / qimei36" },
    LoginFieldSpec { key: "User-Agent", zh: "客户端标识 UA", placeholder: "起点读书 App 的 User-Agent" },
    LoginFieldSpec { key: "Referer", zh: "来源页面", placeholder: "如 https://my.qidian.com/" },
    LoginFieldSpec { key: "Host", zh: "接口主机域名", placeholder: "如 qdcg.qidian.com" },
    LoginFieldSpec { key: "appId", zh: "应用 ID", placeholder: "如 10" },
];

/// 将任意大小写/别名键归一化为当前平台的目标 JSON 键名。
fn canonical_key(platform: LoginConfigPlatform, raw_key: &str) -> Option<&'static str> {
    let k = raw_key.trim();
    if k.is_empty() {
        return None;
    }
    // 精确匹配优先
    for spec in platform.fields() {
        if spec.key.eq_ignore_ascii_case(k) {
            return Some(spec.key);
        }
    }
    let lower = k.to_ascii_lowercase();
    match platform {
        LoginConfigPlatform::LrtsApp => match lower.as_str() {
            "timestamp" | "time" => Some("ts"),
            "client_version" | "clientver" => Some("ClientVersion"),
            "user_agent" | "ua" => Some("User-Agent"),
            "shieldtoken" => Some("shield_token"),
            "shieldversion" => Some("shield_version"),
            "base_url" | "appbase" => Some("app_base"),
            "usermode" => Some("userMode"),
            "duid" => Some("duId"),
            _ => None,
        },
        LoginConfigPlatform::LrtsWechat => match lower.as_str() {
            "cookie" | "lrts_cookie" | "wechat_cookie" => Some("lrts_cookie"),
            "mode" | "lrts_mode" => Some("lrts_mode"),
            _ => None,
        },
        LoginConfigPlatform::Ximalaya => match lower.as_str() {
            "cookie" | "xm_cookie" | "ximalaya_cookie" => Some("ximalaya_cookie"),
            _ => None,
        },
        LoginConfigPlatform::XimalayaClient => match lower.as_str() {
            "cookie" | "xm_cookie" | "ximalaya_cookie" => Some("Cookie"),
            "1&_token" | "token" => Some("1&_token"),
            "1&_device" | "device" => Some("1&_device"),
            "1_l_flag" => Some("1_l_flag"),
            "1&remember_me" | "remember_me" => Some("1&remember_me"),
            "xm-sign" | "xm_sign" | "xmsign" => Some("xm-sign"),
            "user_agent" | "user-agent" | "ua" => Some("User-Agent"),
            _ => None,
        },
        LoginConfigPlatform::Qidian => match lower.as_str() {
            "cookie" | "qd_cookie" | "qidian_cookie" => Some("qidian_cookie"),
            _ => None,
        },
        LoginConfigPlatform::QidianApp => match lower.as_str() {
            "cookie" | "qd_cookie" | "qidian_cookie" => Some("Cookie"),
            "ywguid" | "uid" | "userid" => Some("YWGuid"),
            "_csrftoken" | "csrftoken" => Some("_csrfToken"),
            "user_agent" | "ua" => Some("User-Agent"),
            "qimei" | "qimei36" => Some("QIMEI36"),
            "appid" => Some("appId"),
            _ => None,
        },
    }
}

/// 简单百分比解码（处理 URL Query 中的 `%XX`）。
fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex_str) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex_str, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_string())
}

fn put_if_matched(
    platform: LoginConfigPlatform,
    out: &mut HashMap<&'static str, String>,
    raw_k: &str,
    raw_v: &str,
) {
    let val = raw_v.trim();
    if val.is_empty() {
        return;
    }
    if let Some(canon) = canonical_key(platform, raw_k) {
        let final_val = if matches!(canon, "lrts_cookie" | "ximalaya_cookie" | "qidian_cookie") {
            normalize_cookie(val)
        } else {
            val.to_string()
        };
        if !final_val.is_empty() {
            out.insert(canon, final_val);
        }
    }
}

fn extract_from_json_value(
    platform: LoginConfigPlatform,
    val: &Value,
    out: &mut HashMap<&'static str, String>,
) {
    let Value::Object(map) = val else {
        return;
    };
    for (k, v) in map {
        match v {
            Value::String(s) => put_if_matched(platform, out, k, s),
            Value::Number(n) => put_if_matched(platform, out, k, &n.to_string()),
            Value::Bool(b) => put_if_matched(platform, out, k, &b.to_string()),
            Value::Object(_) => {
                // 兼容 Reqable / HAR / AI 导出的嵌套 headers / query / params / data 结构
                if matches!(
                    k.to_ascii_lowercase().as_str(),
                    "headers" | "header" | "query" | "params" | "data" | "auth" | "lrts_auth"
                ) {
                    extract_from_json_value(platform, v, out);
                }
            }
            _ => {}
        }
    }
}

fn parse_url_host_and_query(
    platform: LoginConfigPlatform,
    url_str: &str,
    out: &mut HashMap<&'static str, String>,
) {
    let cleaned = url_str
        .trim()
        .trim_matches(|c| matches!(c, '\'' | '"' | '`' | ',' | ';'));
    if let Some(rest) = cleaned
        .strip_prefix("https://")
        .or_else(|| cleaned.strip_prefix("http://"))
    {
        let host_part = rest.split('/').next().unwrap_or("");
        let host = host_part.split('?').next().unwrap_or("").trim();
        if !host.is_empty() {
            put_if_matched(platform, out, "Host", host);
        }
    }
    if let Some((_, query)) = cleaned.split_once('?') {
        let query = query.split('#').next().unwrap_or(query);
        for pair in query.split('&') {
            if let Some((k, v)) = pair.split_once('=') {
                let decoded = percent_decode(v);
                put_if_matched(platform, out, k, &decoded);
            }
        }
    }
}

/// 剥离首尾引号（支持单/双引号与 bash/cmd 常见转义）。
fn strip_quotes(s: &str) -> String {
    let t = s.trim().trim_end_matches('\\').trim();
    if t.len() >= 2
        && ((t.starts_with('\'') && t.ends_with('\''))
            || (t.starts_with('"') && t.ends_with('"')))
    {
        t[1..t.len() - 1].to_string()
    } else {
        t.to_string()
    }
}

/// 简易 shell token 分词器，用于解析 `curl '...' -H 'Key: Val' -b '...'`。
fn split_shell_tokens(input: &str) -> Vec<String> {
    let normalized = input.replace("\\\r\n", " ").replace("\\\n", " ").replace("^\r\n", " ").replace("^\n", " ");
    let mut tokens = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut chars = normalized.chars().peekable();
    while let Some(c) = chars.next() {
        match quote {
            Some(q) => {
                if c == q {
                    quote = None;
                } else if c == '\\' && q == '"' {
                    if let Some(next) = chars.next() {
                        cur.push(next);
                    }
                } else {
                    cur.push(c);
                }
            }
            None => {
                if c == '\'' || c == '"' {
                    quote = Some(c);
                } else if c.is_whitespace() {
                    if !cur.is_empty() {
                        tokens.push(std::mem::take(&mut cur));
                    }
                } else {
                    cur.push(c);
                }
            }
        }
    }
    if !cur.is_empty() {
        tokens.push(cur);
    }
    tokens
}

/// 智能解析任意粘贴内容（JSON / Markdown 代码块 / cURL / HTTP 原始请求 / URL / 键值行 / Cookie）。
pub fn smart_parse_login_input(
    platform: LoginConfigPlatform,
    raw: &str,
) -> HashMap<&'static str, String> {
    let mut out: HashMap<&'static str, String> = HashMap::new();
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return out;
    }

    // 喜马拉雅 PC 客户端：专用解析器自动拆分 1&_token / 1&_device / 1_l_flag / User-Agent 并过滤第三方噪声
    if platform == LoginConfigPlatform::XimalayaClient {
        let (clean_cookie, auth) = parse_ximalaya_capture(trimmed);
        for (k, v) in auth {
            if let Some(s) = v.as_str() {
                put_if_matched(platform, &mut out, &k, s);
            }
        }
        if !clean_cookie.is_empty() && !out.contains_key("Cookie") {
            out.insert("Cookie", clean_cookie);
        }
        if !out.is_empty() {
            return out;
        }
    }

    // 1. 尝试直接解析 JSON 或提取文本中的首个 JSON 对象（含 ```json ... ```）
    if let Ok(val) = serde_json::from_str::<Value>(trimmed) {
        extract_from_json_value(platform, &val, &mut out);
        if !out.is_empty() {
            return out;
        }
    }
    if let (Some(start), Some(end)) = (trimmed.find('{'), trimmed.rfind('}')) {
        if end > start {
            if let Ok(val) = serde_json::from_str::<Value>(&trimmed[start..=end]) {
                extract_from_json_value(platform, &val, &mut out);
                if !out.is_empty() {
                    return out;
                }
            }
        }
    }

    // 2. 检测 cURL 命令
    let lower_head = trimmed.to_ascii_lowercase();
    if lower_head.starts_with("curl ") || lower_head.contains("\ncurl ") || lower_head.contains(" -h ") || lower_head.contains(" --header ") {
        let tokens = split_shell_tokens(trimmed);
        let mut i = 0;
        while i < tokens.len() {
            let tok = &tokens[i];
            if tok == "-H" || tok == "--header" {
                if let Some(hval) = tokens.get(i + 1) {
                    if let Some((hk, hv)) = hval.split_once(':') {
                        put_if_matched(platform, &mut out, hk, hv);
                    }
                    i += 2;
                    continue;
                }
            } else if tok == "-b" || tok == "--cookie" {
                if let Some(cval) = tokens.get(i + 1) {
                    put_if_matched(platform, &mut out, "Cookie", cval);
                    i += 2;
                    continue;
                }
            } else if tok.starts_with("http://") || tok.starts_with("https://") {
                parse_url_host_and_query(platform, tok, &mut out);
            }
            i += 1;
        }
        if !out.is_empty() {
            return out;
        }
    }

    // 3. 检测 HTTP 原始请求 / URL / 逐行 Key: Value 或 Key=Value
    for line in trimmed.lines() {
        let l = line.trim();
        if l.is_empty() {
            continue;
        }
        // HTTP 请求首行：GET /yyting/...?token=... HTTP/1.1
        if l.starts_with("GET ") || l.starts_with("POST ") || l.starts_with("PUT ") {
            let parts: Vec<&str> = l.split_whitespace().collect();
            if parts.len() >= 2 {
                parse_url_host_and_query(platform, parts[1], &mut out);
            }
            continue;
        }
        if l.starts_with("http://") || l.starts_with("https://") {
            parse_url_host_and_query(platform, l, &mut out);
            continue;
        }
        // 含完整 URL 的任意行
        if let Some(idx) = l.find("https://").or_else(|| l.find("http://")) {
            let url_slice = l[idx..].split_whitespace().next().unwrap_or("");
            parse_url_host_and_query(platform, url_slice, &mut out);
        }
        if let Some((k, v)) = l.split_once(':') {
            let k_clean = strip_quotes(k);
            let v_clean = strip_quotes(v.trim_end_matches(','));
            if !k_clean.contains(' ') {
                put_if_matched(platform, &mut out, &k_clean, &v_clean);
                continue;
            }
        }
        // 对于 Cookie 平台，整行可能是 `a=1; b=2; c=3`
        if matches!(
            platform,
            LoginConfigPlatform::LrtsWechat | LoginConfigPlatform::Ximalaya | LoginConfigPlatform::Qidian
        ) && l.contains('=')
            && l.contains(';')
        {
            put_if_matched(platform, &mut out, "Cookie", l);
            continue;
        }
        if let Some((k, v)) = l.split_once('=') {
            let k_clean = strip_quotes(k);
            let v_clean = strip_quotes(v.trim_end_matches(';'));
            put_if_matched(platform, &mut out, &k_clean, &v_clean);
        }
    }

    // 4. 兜底：Cookie 平台若整段文本包含 `=` 且尚未命中，则直接作为原始 Cookie 规范化填入
    if out.is_empty()
        && matches!(
            platform,
            LoginConfigPlatform::LrtsWechat | LoginConfigPlatform::Ximalaya | LoginConfigPlatform::Qidian
        )
        && trimmed.contains('=')
    {
        put_if_matched(platform, &mut out, "Cookie", trimmed);
    }

    out
}

/// 渲染「平台登录配置」悬浮液态玻璃模态弹窗（在 `shell.rs` 顶层浮层挂载）。
pub fn modal_overlay(s: &AppState, k: &Kit, g: &GlassTheme) -> El {
    let platform = s.login_cfg_platform;
    let specs = platform.fields();

    // 顶部标题栏
    let header = row()
        .w_full()
        .h(50.0)
        .px(18.0)
        .center_y()
        .justify_between()
        .gap(12.0)
        .child(
            row()
                .center_y()
                .gap(10.0)
                .child(
                    text("平台登录配置")
                        .font(TextStyle::new(15.5, 650.0))
                        .color(g.text_primary),
                )
                .child(glass_badge(g, platform.target_file_label(), Some(g.accent))),
        )
        .child(
            row()
                .key("login-cfg-close")
                .role("button")
                .label("关闭登录配置")
                .size(28.0, 28.0)
                .center()
                .radius(8.0)
                .fill(g.surface_pill)
                .hover(g.surface_row_hover)
                .cursor(Cursor::Pointer)
                .on_press(|s: &mut AppState| s.login_cfg_open = false)
                .child(text("✕").font(TextStyle::new(12.0, 600.0)).color(g.text_secondary)),
        );

    // 平台切换标签栏
    let mut tabs_row = row().w_full().gap(8.0).center_y();
    for p in LoginConfigPlatform::ALL {
        let active = p == platform;
        tabs_row = tabs_row.child(
            glass_pill(g, active)
                .key(format!("login-cfg-tab-{p:?}"))
                .h(30.0)
                .px(13.0)
                .on_press(move |s: &mut AppState| s.switch_login_config_platform(p))
                .child(
                    text(p.label())
                        .font(TextStyle::new(12.0, if active { 650.0 } else { 500.0 }))
                        .color(if active { g.accent_contrast } else { g.text_primary }),
                ),
        );
    }

    // 上方：智能解析区
    let smart_card = glass_card(g)
        .key("login-cfg-smart-card")
        .w_full()
        .padding(14.0)
        .gap(8.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(8.0)
                .child(
                    col()
                        .gap(2.0)
                        .child(
                            text("智能解析（粘贴后点击解析，自动填充下方键值对）")
                                .font(TextStyle::new(13.0, 650.0))
                                .color(g.text_primary),
                        )
                        .child(
                            text("支持粘贴 JSON、cURL 命令、Reqable/Fiddler 原始 HTTP 请求、完整 URL 或 Cookie 文本")
                                .font(TextStyle::new(11.0, 400.0))
                                .color(g.text_muted),
                        ),
                )
                .child(
                    row()
                        .gap(8.0)
                        .center_y()
                        .child(
                            glass_pill(g, false)
                                .key("login-cfg-clear-smart")
                                .h(28.0)
                                .px(10.0)
                                .on_press(|s: &mut AppState| {
                                    s.login_cfg_smart_input = rune::TextEdit::new("");
                                    s.login_cfg_status = "已清空智能解析输入框".into();
                                })
                                .child(
                                    text("清空")
                                        .font(TextStyle::new(11.5, 500.0))
                                        .color(g.text_secondary),
                                ),
                        )
                        .child(
                            glass_pill(g, true)
                                .key("login-cfg-smart-parse-btn")
                                .h(28.0)
                                .px(14.0)
                                .gap(6.0)
                                .on_press(|s: &mut AppState| s.run_login_config_smart_parse())
                                .child(icon_sparkle(13.0, g.accent_contrast))
                                .child(
                                    text("智能解析")
                                        .font(TextStyle::new(12.0, 600.0))
                                        .color(g.accent_contrast),
                                ),
                        ),
                ),
        )
        .child(
            TextArea::new(&s.login_cfg_smart_input)
                .label("智能解析输入")
                .placeholder("在此粘贴抓包得到的 JSON / cURL / HTTP 请求头 / URL / Cookie，然后点击右上角「✦ 智能解析」...")
                .width(None)
                .rows(4)
                .max_height(104.0)
                .wrap_anywhere()
                .scroll_bar(true)
                .on_edit(|s: &mut AppState| &mut s.login_cfg_smart_input)
                .build(k)
                .w_full()
                .key("login-cfg-smart-input"),
        );

    // 下方：手动键值对输入列表
    let mut kv_list = col().w_full().gap(8.0).pb(8.0);
    for (idx, spec) in specs.iter().enumerate() {
        let Some(edit_ref) = s.login_cfg_fields.get(idx) else {
            continue;
        };
        let key_display = spec.display_label();
        kv_list = kv_list.child(
            row()
                .key(format!("login-cfg-row-{idx}"))
                .w_full()
                .center_y()
                .gap(12.0)
                .px(10.0)
                .py(6.0)
                .radius(8.0)
                .fill(g.surface_sunken)
                .border(1.0, g.rim_subtle)
                .child(
                    text(key_display)
                        .font(TextStyle::new(12.0, 600.0))
                        .color(g.text_primary)
                        .w(268.0)
                        .wrap(),
                )
                .child(
                    TextInput::new(edit_ref)
                        .label(spec.key)
                        .placeholder(spec.placeholder)
                        .width(None)
                        .on_edit(move |s: &mut AppState| &mut s.login_cfg_fields[idx])
                        .build(k)
                        .grow(1.0)
                        .min_w(0.0)
                        .key(format!("login-cfg-val-{idx}")),
                ),
        );
    }

    let kv_card = glass_card(g)
        .key("login-cfg-kv-card")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(14.0)
        .gap(8.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    text(format!("JSON 键值对手动配置（共 {} 项）", specs.len()))
                        .font(TextStyle::new(13.0, 650.0))
                        .color(g.text_primary),
                )
                .child(
                    glass_pill(g, false)
                        .key("login-cfg-reload-btn")
                        .h(26.0)
                        .px(10.0)
                        .on_press(|s: &mut AppState| {
                            s.reload_login_config_fields();
                            s.login_cfg_status = "已重新加载当前磁盘配置".into();
                        })
                        .child(
                            text("重新加载当前值")
                                .font(TextStyle::new(11.0, 500.0))
                                .color(g.text_secondary),
                        ),
                ),
        )
        .child(scrollable_box("login-cfg-kv-scroll", k, kv_list));

    // 底部操作栏
    let target_path = platform.target_file_path();
    let footer = row()
        .w_full()
        .center_y()
        .justify_between()
        .gap(12.0)
        .child(
            text(if s.login_cfg_status.is_empty() {
                format!("保存后将直接替换 {} 中的对应 JSON 字段值", platform.target_file_label())
            } else {
                s.login_cfg_status.clone()
            })
            .font(TextStyle::new(11.5, 500.0))
            .color(g.text_muted)
            .grow(1.0)
            .min_w(0.0)
            .truncate(),
        )
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(
                    glass_pill(g, false)
                        .key("login-cfg-open-json")
                        .h(32.0)
                        .px(12.0)
                        .on_press_tx(move |s: &mut AppState, tx: &mut Tx| {
                            let _ = tx.open_path(target_path.clone());
                            s.push_toast_now(format!("已打开 {}", platform.target_file_label()));
                        })
                        .child(
                            text("打开目标 JSON")
                                .font(TextStyle::new(12.0, 500.0))
                                .color(g.text_primary),
                        ),
                )
                .child(
                    glass_pill(g, false)
                        .key("login-cfg-cancel")
                        .h(32.0)
                        .px(14.0)
                        .on_press(|s: &mut AppState| s.login_cfg_open = false)
                        .child(
                            text("取消")
                                .font(TextStyle::new(12.0, 500.0))
                                .color(g.text_secondary),
                        ),
                )
                .child(
                    glass_pill(g, true)
                        .key("login-cfg-save-btn")
                        .h(32.0)
                        .px(18.0)
                        .on_press(|s: &mut AppState| s.save_login_config())
                        .child(
                            text("保存并替换 JSON")
                                .font(TextStyle::new(12.5, 650.0))
                                .color(g.accent_contrast),
                        ),
                ),
        );

    let panel = glass_modal_panel(g)
        .key("login-cfg-modal")
        .w(980.0)
        .h(660.0)
        .child(header)
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .px(18.0)
                .pb(16.0)
                .gap(12.0)
                .child(tabs_row)
                .child(smart_card)
                .child(kv_card)
                .child(footer),
        );

    row()
        .key("login-cfg-backdrop")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .center()
        .fill(Color::BLACK.alpha(if g.dark { 0.36 } else { 0.18 }))
        .motion(motion::SNAPPY)
        .on_press(|s: &mut AppState| s.login_cfg_open = false)
        .child(el().on_press(|_: &mut AppState| {}).child(panel))
}
