# MailX 定制说明

本文件记录本分支与上游的差异。通用部署步骤见[上游自托管指南](docs/guides/zh-CN/self-hosting.md)。升级时保留上游原文，定制说明只在这里维护。

## 服务端镜像

推送到 `build/standalone-server` 会触发[独立构建工作流](.github/workflows/standalone-server.yml)，运行设备授权和统一登录专项测试，生成 Linux amd64 镜像。下载 `mailx-server-linux-amd64` 产物并解压，运行 `sha256sum -c SHA256SUMS` 和 `docker load -i mailx-server.tar.gz`。部署时使用 `mailx-server:<完整提交 SHA>`，保留现有数据卷和环境变量。上游 Compose 默认镜像不包含本分支的定制功能。

## 仅允许统一登录

1. 在 HTTPS 主站用本地密码登录，绑定身份提供商（例如 Pocket ID），在另一个浏览器中验证登录。
2. 为服务设置 `MAILX_OIDC_ONLY=true`，运行 `docker compose up -d`。启动要求已有主人和已验证的绑定，会注销本地登录会话并保留统一登录会话。登录页放大图标和按钮，只显示「登录」作为登录操作。
3. 保管好本地密码，部分安全操作仍需复验。若提供商不可用，或需要换绑身份、修改主站地址，请通过 SSH 限制站点访问，移除开关并重建容器。用本地密码完成维护并验证统一登录后，恢复开关、重建容器，再恢复站点访问。

开关默认关闭。会话响应的 `oidcOnly` 表示实例策略，`oidcEnabled` 表示当前地址是否支持统一登录。启用后 `POST /api/v1/auth/local/login` 返回 403（`local_login_disabled`）。远程 MCP 授权方式不变。

## 浏览器信任

HTTPS 纯统一登录下，首次登录有效 12 小时，同一浏览器在上次成功登录后 90 天内再次登录有效 30 天。会话不会因使用或重启服务而续期。清除 Cookie、换浏览器或连续 90 天未登录后，下次登录按首次处理。

在公用设备上勾选「不信任此设备」。登录成功后会清除已有信任，本次会话限 12 小时。普通退出仍保留信任。在「设置 → 账户与安全 → 受信任的浏览器」可撤销信任。要立即结束访问，还需退出对应会话。退出其他会话时会清除相应信任，更换身份绑定、重置账号或更改密码及两步验证也会清除信任。

- 每次成功登录后轮换独立的 `__Host-mailx_browser` Cookie（Secure、HttpOnly、SameSite=Lax）。它不能单独用于登录。`private=true` 仅对当次授权流程生效。
- 认证库的 `web_browser_trust` 保存令牌摘要、公开 ID、会话摘要、浏览器与系统类别及上次登录时间。
- `GET /api/v1/auth/sessions` 返回 `trustedBrowsers`。通过会话和 CSRF 校验后，`POST /api/v1/auth/trusted-browsers/{id}/forget` 按公开 ID 删除信任，已有会话的到期时间保持不变。

## Outlook 个人邮箱授权

Microsoft Graph 个人邮箱申请设备码和轮询授权结果均使用 `/consumers`。工作账号、浏览器授权及已保存的刷新策略继续使用 `/common`。设备授权诊断日志使用脱敏错误类别，不记录服务商返回的原始错误文本。

# MailX customizations

Keep fork-specific instructions here and leave the [upstream self-hosting guide](docs/guides/en/self-hosting.md) unchanged.

## Server image

Pushing to `build/standalone-server` triggers the [standalone workflow](.github/workflows/standalone-server.yml), which tests device authorization and SSO and builds a Linux amd64 image. Extract the `mailx-server-linux-amd64` artifact, run `sha256sum -c SHA256SUMS`, then run `docker load -i mailx-server.tar.gz`. Use `mailx-server:<full commit SHA>` with the existing volume and environment. The upstream Compose image lacks these customizations.

## Require SSO

1. Sign in locally on the HTTPS primary site, link an identity provider such as Pocket ID and test sign-in in another browser.
2. Set `MAILX_OIDC_ONLY=true` and run `docker compose up -d`. Startup requires an owner and a verified binding. It ends local sessions and preserves SSO sessions. The larger sign-in panel has a single “Sign in” action.
3. Keep the local password for sensitive actions. If the provider is unavailable or you need to change the binding or primary site, restrict access over SSH, remove the setting and recreate the container. Sign in locally, complete maintenance and verify SSO. Restore the setting and recreate the container before reopening access.

The setting defaults to false. Session responses expose the policy as `oidcOnly` and availability at the current address as `oidcEnabled`. When SSO is required, `POST /api/v1/auth/local/login` returns 403 (`local_login_disabled`). Remote MCP authorization is unchanged.

## Browser trust

With SSO required over HTTPS, the first session lasts 12 hours. Subsequent sign-ins in the same browser within 90 days of the previous sign-in last 30 days. Activity and restarts do not extend sessions. Clearing cookies, switching browsers or going 90 days without signing in resets the next session to 12 hours.

Select “Don’t trust this device” on shared computers. Successful sign-in clears trust and limits the session to 12 hours. Normal sign-out preserves trust. Forget browsers under Settings → Account and security → Trusted browsers. End the corresponding session separately for immediate sign-out. Revoking other sessions removes their trust. Identity changes, owner resets and changes to passwords or two-factor authentication also clear trust.

- The independent `__Host-mailx_browser` cookie (Secure, HttpOnly, SameSite=Lax) rotates after successful sign-in and cannot authenticate on its own. The `private=true` choice applies to one authorization flow.
- The `web_browser_trust` table stores token and session hashes, a public ID, browser and OS categories and the last sign-in time.
- `GET /api/v1/auth/sessions` includes `trustedBrowsers`. With a valid session and CSRF token, `POST /api/v1/auth/trusted-browsers/{id}/forget` removes trust by public ID without changing current session deadlines.

## Personal Outlook accounts

Personal Microsoft Graph accounts use `/consumers` for device code issuance and polling. Work accounts, browser authorization and saved refresh policies retain `/common`. Device authorization logs use sanitized error categories and omit raw provider error text.
