# 懒人听书 · AI 辅助抓包教程

> 结合 **Reqable + AI（或 Reqable MCP）** 自动提取「懒人听书 App」鉴权字段，告别手动逐项抄写，10 秒生成标准 `lrts_app_auth.json`。

## 一、准备工作

- **电脑端抓包工具**：推荐 [Reqable](https://reqable.com/zh-CN/)（支持桌面协同抓包与官方 MCP Server），也可用 ProxyPin / Charles / Fiddler。
- **运行环境**：已安装「懒人听书」App 与移动端 Reqable 的 **MuMu 模拟器**。
- **账号状态**：移动端「懒人听书」App 提前登录好目标账号（下载会员音频需具备对应会员权限）。

## 二、配置协同代理与安装系统 CA 证书

1. **开启 PC 端 HTTPS 解密**：在电脑打开 Reqable，开启「HTTPS 代理 / SSL 解密」，记下本机局域网 IP（如 `192.168.1.10`）与代理端口（默认 `9000`）。
2. **打开 PC 端设备配对二维码**：点击 PC 端 Reqable 侧边栏「设备（F5）」→ 点击「设备二维码」（若移动端提示设备已离线，点一下界面即可重连）：

![PixPin_2026-12-13_14-52-48.png](<./assets/nomo-img-515bdc94036aae09717b9496.png>)

3. **移动端扫码连接电脑**：在模拟器 Reqable 中点击左上角菜单（“亖”）图标 → 点击扫描图标 → 在「扫一扫」窗口点击「实时截屏」，拖动扫码框扫描电脑端二维码（若提示离线，点一下界面重连）：

![PixPin_2026-12-13_14-58-11](PixPin_2026-12-13_14-58-11.png)

4. **安装并信任系统 CA 根证书**：
   在 PC 端 Reqable 点击「证书 → 安装 CA 证书到 Android 设备」，在弹窗左侧「系统证书」处点击「安装」即可：

![PixPin_2026-12-13_15-02-21](PixPin_2026-12-13_15-02-21.png)
![PixPin_2026-12-13_15-05-11](PixPin_2026-12-13_15-05-11.png)

5. **仅转发「懒人听书」流量至电脑**：
   - 切回移动端 Reqable，在展开的标签页中点击已连接的 Windows 设备，再点击右侧「三点」图标：

![PixPin_2026-12-13_15-07-39-1](PixPin_2026-12-13_15-07-39-1.png)

   - 打开模拟器中的「懒人听书」App，再回到移动端 Reqable → 目标设备 → 三点 →「应用程序」→ 选择「懒人听书」，即可只抓懒人听书的包：

![PixPin_2026-12-13_15-11-10](PixPin_2026-12-13_15-11-10.png)
![PixPin_2026-12-13_15-11-34](PixPin_2026-12-13_15-11-34.png)

   - 点击右下角「纸飞机」图标，开始将数据包转发到 Windows 端：

![PixPin_2026-12-13_15-11-56](PixPin_2026-12-13_15-11-56.png)

6. **确认 PC 端工作台就绪**：回到 Windows 端点击「工作台（F1）」，选择目标远程设备，确保「系统代理」与「SSL 解密」均为绿色且调试已开始：

![PixPin_2026-12-13_15-13-38](PixPin_2026-12-13_15-13-38.png)

## 三、抓取目标接口（关键：关闭数据脱敏！）

1. 在 Reqable 设置中**务必关闭「数据脱敏 / 隐藏敏感头」**，否则导出的 `token`、`shield_token` 会变成 `****` 导致 `status=483 请求验证失败`：

![PixPin_2026-12-13_15-17-17](PixPin_2026-12-13_15-17-17.png)

2. 在模拟器「懒人听书」App 中点开任意专辑进入播放，多点几次「上一集 / 下一集」。电脑端会捕获到多条发往 `shapi.mting.info` 或 `gzapi.mting.info` 的 `GET /yyting/...` 请求（如 `/yyting/globalfree/heartbeat` 等），这些包体均包含完整的认证键值对：

![PixPin_2026-12-13_15-23-48](PixPin_2026-12-13_15-23-48.png)

> 提示：如果不借助外部 AI，也可以直接把 Reqable 中复制的原始请求 / cURL 粘贴到本软件右上角 **「登录配置 → 智能解析」** 中，一键自动解析并替换 JSON。

## 四、方式 A：复制原始请求 / cURL 交给任意 AI

1. 在 PC 端 Reqable 中任选一条状态码 `200` 的 `GET /yyting/...` 请求 → 右键「Copy as cURL」或复制完整原始请求（Request）。
2. 复制下方提示词并粘贴你的抓包内容发给任意 AI：

```text
请帮我把下面这份懒人听书 App 抓包记录整理成 `config/lrts_app_auth.json` 标准 JSON：
1. 从 URL Query 中提取：token、imei、nwt、q、mode、lrid、ostar36、ts、userMode、duId、sc（注意将 imei、lrid、duId 末尾的 %3D 做 URL 解码还原为 =）；
2. 从 Request Headers 中提取：User-Agent、ClientVersion、qimei36、nonce、model、shield_token、shield_version、Host（若 Query 无 ts 则取 Header 的 timestamp）；
3. 保留原始未脱敏值（真实 token 内部可能自带 **__，属正常字符；只有整段为纯 **** 才说明未关闭脱敏），直接输出完整可粘贴的 JSON；
4. 若缺少 token 或 shield_token，请明确提醒我重新抓取一条 shapi.mting.info/yyting/ 的 GET 请求。

【在此粘贴原始 HTTP 请求或 cURL】
```

## 五、方式 B：搭配 Reqable MCP 让 AI 自动读取抓包

1. **安装并启用 Reqable MCP**：在支持 MCP 的 AI 客户端中一键安装 Reqable MCP 服务，并确认已开启实时抓包且关闭数据脱敏：

![PixPin_2026-12-13_15-38-22](PixPin_2026-12-13_15-38-22.png)
![PixPin_2026-12-13_15-38-42](PixPin_2026-12-13_15-38-42.png)

   若你的 AI 平台未内置一键安装入口，可选择手动安装：将下方配置代码复制给目标 AI Agent，遣其代为安装配置即可：

![PixPin_2026-12-13_15-39-00](PixPin_2026-12-13_15-39-00.png)

2. **让 AI 自动抓取并提取**：在模拟器「懒人听书」App 点击播放 1 集后，直接向 AI 发送下方指令：

```text
请通过 Reqable MCP 筛选最近 5 分钟内发往 shapi.mting.info 或 gzapi.mting.info 的 GET 请求（路径含 /yyting/，状态码 200）：
1. 读取最新一条完整请求记录（如 /yyting/globalfree/heartbeat、目录或 batchGetListenPath 接口）；
2. 提取 Query 中的 token、imei、nwt、q、mode、lrid、ostar36、ts、userMode、duId、sc（将 %3D 解码为 =），以及 Headers 中的 User-Agent、ClientVersion、qimei36、nonce、model、shield_token、shield_version、Host；
3. 检查是否因未关闭数据脱敏导致字段变为纯 ****（注意真实 token 自带 **__ 属正常）；
4. 输出标准 lrts_app_auth.json，切勿将真实凭证写入源码或提交到 Git 仓库。
```

## 六、导入与验证

1. 点击本页面右上角 **「登录配置」** → 将 AI 输出的 JSON 粘贴到「智能解析」文本框 → 点击 **「智能解析」** → 点击 **「保存并替换 JSON」**（或前往「懒人听书 → 用户登录 → App 模式」粘贴保存）。
2. 回到「懒人听书」页搜索专辑并点击播放，能正常播放即表示配置生效。
