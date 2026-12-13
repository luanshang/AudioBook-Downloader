# 懒人听书 · AI 辅助抓包教程

> 适用场景：不想手动从几十行请求头里逐项挑字段，直接把抓包数据（或 MCP 抓包会话）交给 AI 自动整理为可直接粘贴的标准 JSON。

## 方式 A：复制 cURL / 请求头交给任意 AI

1. 按「手动抓包」完成代理配置，在手机「懒人听书」App 内点击播放 1 集（记得关闭抓包工具的数据脱敏）。
2. 在 Reqable / Charles 中右键目标请求（如 `batchGetListenPath`）→ 选择「Copy as cURL」或复制 Request Headers。
3. 复制下方提示词并粘贴你的抓包内容发给 AI：

```text
请帮我把下面这份懒人听书 App 抓包记录整理成 `lrts_app_auth.json` 标准 JSON：
1. 完整提取 token、uid/userId、deviceId、sign、cookie、userAgent、appVersion 等鉴权字段；
2. 保留原始未脱敏值，直接输出可直接粘贴进「懒人听书 -> 用户登录 -> App 模式」的 JSON；
3. 如果缺少 token 或发现字段被 **** 脱敏，请明确提醒我需要去哪个接口重新抓包。

【在此粘贴 cURL 或原始请求头】
```

## 方式 B：搭配 Reqable MCP 让 AI 自动读取抓包

1. 在支持 MCP 的 AI 客户端中启用 Reqable MCP 服务，开启实时抓包并关闭数据脱敏。
2. 手机端在懒人听书 App 点击播放 1 集后，直接向 AI 发送下方指令：

```text
请通过 Reqable MCP 筛选最近 5 分钟内发往懒人听书（lrts / dting）的 HTTPS 请求：
1. 优先定位 batchGetListenPath 或专辑目录接口；
2. 检查是否存在数据脱敏，完整提取 token、uid、deviceId、cookie 等鉴权字段；
3. 生成标准 lrts_app_auth.json，并注意不要将敏感凭证写入公开代码仓库。
```

## 导入验证

将 AI 输出的 JSON 粘贴至「懒人听书 → 用户登录 → App 模式」保存，回到搜索页点击播放或加载目录即可验证。

<!-- TODO: 在此补充你常用的 AI 工具配置、专属提示词或排错经验 -->
