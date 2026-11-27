# cchive BACKLOG

状态机：`idea → roadmap → spec'd → shipped(R#)`。

## 待办

| id | 方向 | 优先级 | 状态 | 关联 |
|----|------|--------|------|------|
| switch-clears-gateway | 点账号时自动关闭网关；Claude clear 只删网关键；Codex clear 保留 provider 表 | P1 | spec'd | .spec-workflow/specs/switch-clears-gateway |
| codex-daemon-restart-prompt | apply 改动 Codex 网关表后，守护进程启动得更早时显示横幅 + 「Restart Codex daemon」按钮 | P1 | spec'd | .spec-workflow/specs/codex-daemon-restart-prompt |

## 人工决策项（goal 内只备料不执行）

| id | 方向 | 状态 | 说明 |
|----|------|------|------|
| codex-daemon-restart-after-provider-change | cchive 改了 Codex 的网关配置（新增/apply/clear）之后，要不要由 cchive 自动重启或提示重启 Codex 的 app-server 守护进程 | decided(2026-11-27 用户定:加提示和按钮，不自动重启) | 实测 2026-11-27（Codex 0.172）：守护进程（codex app-server --listen unix://）对「非默认 provider」只认它启动时加载的 provider 定义（app-server README：An explicit selector uses the provider definitions loaded at startup）。守护进程 11-24 启动，pixie 表 11-27 才写入；pixie 是默认时正常，clear 之后在 TUI 续接 pixie 会话报 account/gatewayOAuth/read … modelProviderNotConfigured，而 config.toml 里表是在的。`codex app-server daemon restart` 后同一会话复测通过（走到 thread/resume）。为什么是用户的决定：重启守护进程可能打断正在跑的 Codex 会话。可选：a) 保存或 apply 新网关后提示「重启 Codex 守护进程后，这个网关下的会话才能在切走后续接」并给按钮；b) 没有活动会话时自动重启；c) 不做，只写文档。倾向 a。 |
