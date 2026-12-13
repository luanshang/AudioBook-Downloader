# 喜马拉雅 · AI 辅助抓包教程

> 结合 **Reqable + AI（或 Reqable MCP）** 自动从「喜马拉雅 Windows PC 客户端」的下载请求中提取、清洗 `Cookie` 与 `xm-sign`，10 秒生成标准 `config/ximalaya_client_auth.json`。

## 一、准备工作

- **电脑端抓包工具**：推荐 [Reqable](https://reqable.com/zh-CN/)（支持桌面一键抓包与官方 MCP Server），也可用 ProxyPin / Charles / Fiddler。
- **运行环境**：已安装并登录目标账号的 **喜马拉雅 Windows PC 客户端**（下载 VIP 音频需具备对应会员权限）。

## 二、开启 Reqable 抓包与关闭数据脱敏

1. **确认 PC 端工作台就绪**：打开 Windows 端 Reqable，点击「工作台（F1）」，确保「系统代理」与「SSL 解密」均为绿色且调试已开始：

![PixPin_2026-12-13_15-13-38](PixPin_2026-12-13_15-13-38.png)

2. **务必关闭数据脱敏**：在 Reqable 设置中关闭「数据脱敏 / 隐藏敏感头」，否则导出的 `Cookie`（`1&_token`）与 `xm-sign` 会变成 `****`，导致鉴权失败：

![PixPin_2026-12-13_15-17-17](PixPin_2026-12-13_15-17-17.png)

## 三、抓取喜马拉雅 PC 下载请求

1. 保持 Reqable 调试开启，在喜马拉雅 PC 客户端任意专辑内点击下载 1 集，在抓包列表中找到含 `download` 关键词的请求（`mobile.ximalaya.com/mobile/download/v2/track/...`）：

![PixPin_2026-12-14_02-11-22.png](<./assets/nomo-img-2bf83611cd4e17018292e0e9.png>)

2. 右键该请求选择 **「复制 → 复制 cURL」**：

![PixPin_2026-12-14_02-16-36.png](<./assets/nomo-img-e4a4ad8504bd49947a3ef476.png>)

> 提示：如果不借助外部 AI，也可以直接将复制的 cURL 粘贴到软件 **「喜马拉雅 → 用户登录 → PC 客户端抓包 / JSON」** 或侧边栏 **「登录配置 → 喜马拉雅 (PC 客户端)」**，点击「智能解析并保存」即可：
>
> ![PixPin_2026-12-14_02-18-43.png](<./assets/nomo-img-562383fe52860b6fa3da187c.png>)

## 四、方式 A：复制 cURL 交给任意 AI 提取整理

将上一步复制的 cURL 连同下方提示词发给任意 AI：

```text
请帮我从下面这条喜马拉雅 PC 客户端抓包请求中整理出 `config/ximalaya_client_auth.json` 标准 JSON：
1. 提取 Request Headers 中的 `xm-sign`、`User-Agent` 和完整 `Cookie`（去除 "Cookie:" 前缀、换行与重复键，整理为单行 `k1=v1; k2=v2`）；
2. 从 Cookie 中拆分提取 `1&_token`、`1&_device`、`1_l_flag`、`1&remember_me`；
3. 检查是否包含被脱敏的 `****`，以及是否缺少 `1&_token` 或 `xm-sign`；若缺少，请提醒我重新在喜马拉雅 PC 客户端点击下载 1 集抓取 `/mobile/download/v2/track/` 请求；
4. 直接输出完整可粘贴的 JSON，切勿泄露或提交到 Git 仓库。

【在此粘贴 cURL 或原始 HTTP 请求】
```

## 五、方式 B：搭配 Reqable MCP 让 AI 自动读取抓包

1. **安装并启用 Reqable MCP**：在支持 MCP 的 AI 客户端中一键安装 Reqable MCP 服务，并确认已开启实时抓包且关闭数据脱敏：

![PixPin_2026-12-13_15-38-22](PixPin_2026-12-13_15-38-22.png)
![PixPin_2026-12-13_15-38-42](PixPin_2026-12-13_15-38-42.png)

   若你的 AI 平台未内置一键安装入口，可选择手动安装：将下方配置代码复制给目标 AI Agent，遣其代为安装配置即可：

![PixPin_2026-12-13_15-39-00](PixPin_2026-12-13_15-39-00.png)

2. **让 AI 自动筛选并提取**：在喜马拉雅 PC 客户端点击下载 1 集后，直接向 AI 发送下方指令：

```text
请通过 Reqable MCP 筛选最近 3 分钟内发往 mobile.ximalaya.com 且路径包含 /mobile/download/v2/track/ 的 GET 请求（状态码 200）：
1. 读取最新一条完整请求记录；
2. 提取 Headers 中的 `xm-sign`、`User-Agent`、完整 `Cookie`，以及 Cookie 中的 `1&_token`、`1&_device`、`1_l_flag`、`1&remember_me`；
3. 确认未因数据脱敏导致字段变为 `****`；
4. 输出标准 `ximalaya_client_auth.json` 供我直接粘贴到软件「登录配置 → 喜马拉雅 (PC 客户端)」，切勿将真实凭据写入源码或提交到 Git 仓库。
```

## 六、导入与高效下载建议

1. 打开本软件 **「登录配置 → 喜马拉雅 (PC 客户端)」**（或「喜马拉雅 → 用户登录 → PC 客户端抓包 / JSON」），粘贴 AI 输出的 JSON 或原始 cURL，点击 **「智能解析」** 并 **「保存并替换 JSON」**。
2. **保存后请尽快开始下载**：喜马拉雅的 `xm-sign` 凭据过期极快；建议保持喜马拉雅「下载间隔」为 **无间隔**、「并发数」为 **4 并发**。若中途连续失败 3 集触发自动暂停，重新抓取一条新的 `download` 请求保存后，在「下载进度」点击 **「继续」** 即可自动使用新凭据续传。
