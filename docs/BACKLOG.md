# cchive BACKLOG

状态机：`idea → roadmap → spec'd → shipped(R#)`。

## 待办

| id | 方向 | 优先级 | 状态 | 关联 |
|----|------|--------|------|------|
| switch-clears-gateway | 点账号时自动关闭网关；Claude clear 只删网关键；Codex clear 保留 provider 表 | P1 | spec'd | .spec-workflow/specs/switch-clears-gateway |
| codex-daemon-restart-prompt | apply 改动 Codex 网关表后，守护进程启动得更早时显示横幅 + 「Restart Codex daemon」按钮 | P1 | spec'd | .spec-workflow/specs/codex-daemon-restart-prompt |
| grok-stale-saved-copy | Grok 已保存副本随 auth.json 同步（切号前回存 + 后台每 5 分钟同步）；显示副本新旧；登出状态显示说明 | P1 | spec'd | .spec-workflow/specs/grok-stale-saved-copy |
| tray-switch-activity | 托盘切号不写活动记录（`append_activity` 只由窗口前端调用，`tray::perform_switch` 不调）；托盘切号关掉网关时通知只有「Now: …」，不说明网关已关。2026-11-28 实测：`activity.json` 最后一条 Claude 切号是 11-15，而 11-28 08:32Z 的切号没有记录 | P3 | idea | — |

## 人工决策项（goal 内只备料不执行）

| id | 方向 | 状态 | 说明 |
|----|------|------|------|
| codex-daemon-restart-after-provider-change | cchive 改了 Codex 的网关配置（新增/apply/clear）之后，要不要由 cchive 自动重启或提示重启 Codex 的 app-server 守护进程 | decided(2026-11-27 用户定:加提示和按钮，不自动重启) | 实测 2026-11-27（Codex 0.172）：守护进程（codex app-server --listen unix://）对「非默认 provider」只认它启动时加载的 provider 定义（app-server README：An explicit selector uses the provider definitions loaded at startup）。守护进程 11-24 启动，pixie 表 11-27 才写入；pixie 是默认时正常，clear 之后在 TUI 续接 pixie 会话报 account/gatewayOAuth/read … modelProviderNotConfigured，而 config.toml 里表是在的。`codex app-server daemon restart` 后同一会话复测通过（走到 thread/resume）。为什么是用户的决定：重启守护进程可能打断正在跑的 Codex 会话。可选：a) 保存或 apply 新网关后提示「重启 Codex 守护进程后，这个网关下的会话才能在切走后续接」并给按钮；b) 没有活动会话时自动重启；c) 不做，只写文档。倾向 a。 |
| grok-stale-saved-copy | cchive 保存的 Grok 账号副本会过期失效，切过去几小时后 grok 把 auth.json 清空。要不要改，改哪几项 | decided(2026-11-27 用户定:按建议改，回存 + 界面提示) | 实测 2026-11-27（grok 1.0.92，时间为本机 UTC+7）：16:26:02 activity 记 Switched Grok to eason，cchive 把 keyring 里 eason 的副本（access token 铸于 11-20，cred_age_secs 625527）写进 ~/.grok/auth.json。在跑的 grok 进程继续用内存里 jimmy 的凭据。22:12:53 它做 proactive refresh 时用了盘上 eason 副本的 refresh_token，auth.x.ai 返回 invalid_grant（Invalid or unknown refresh token），grok 自己把 auth.json 清成 {}（日志：store emptied (no scopes left)），随后丢掉内存凭据 → 提示 grok login；cchive 读到 {}，三行都不勾选。22:36:08 Switched Grok to jimmy 后恢复。没量到的：eason 那份 refresh_token 是被后续刷新换掉的，还是到期或被吊销（unified.jsonl 只回溯到 11-27 05:48Z）。同一把 refresh_token（oz24…）在 23 分钟内被成功兑换两次，说明至少短时间内可重复使用。cchive 现状：switch_grok_inner 不验证副本、不回存切走的账号；Claude 侧切号有 freshen，Grok 侧没有。keyring 里三份副本的修改时间：xiao 10-09、eason 11-21、jimmy 11-27。可选：a) 切号前把当前 auth.json 回存到它对应的已保存账号（只在原因是 refresh_token 被换掉时有效）；b) 读到当前账号是已保存账号且内容不同时同步回 keyring（覆盖 grok login 直接顶掉的情况，同样的前提）；c) 每行显示副本保存了多久，auth.json 为空时显示「Grok signed out」而不是三行都不勾；d) 不做。倾向 a + c。为什么是用户的决定：a/b 的效果依赖没量到的那个原因，c 是界面改动。 |
