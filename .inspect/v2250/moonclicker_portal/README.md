# AutoLua（MoonClicker）自托管分发与脚本平台

基于 Flask + SQLite 的极简自托管门户，遵循 Vercel Web Interface Guidelines 设计规范，支持明暗双主题与全量内联样式（在任意反向代理或子路径下均不丢样式）。

## 核心功能闭环

- **账户闭环**：注册、登录、退出、修改密码、永久注销账号（可选择是否同步清理个人脚本），系统首个注册账号自动成为管理员。
- **APK 发布闭环**：后台上传 `.apk`/`.zip` 自动设为最新版、一键回滚指定历史版本为最新、删除历史版本、校验 ZIP/APK 合法性与 SHA-256。
- **脚本广场闭环**：按关键词与分类 URL 同步检索、登录发布 `.zip` 脚本、作者/管理员在线编辑或替换新版本、二次确认删除。
- **扩展资源直拉**：固定 `slug` 覆盖更新，客户端直接请求 `/api/v1/extensions` 与 `/api/v1/extensions/<slug>/download` 拉取并校验 `X-Checksum-SHA256`。
- **匿名留言板**：支持匿名留言（IP 频率限制）、登录用户自删留言与后台审核删除。
- **API 自动化闭环**：生成令牌时展示一次性高亮复制卡片与预填好的 `curl` 上传命令，支持 `POST /api/v1/admin/upload` 与 `DELETE /api/v1/admin/{apks,extensions,scripts}/<id_or_slug>`。

## 快速部署

```bash
cp .env.example .env
docker compose up -d --build
```

默认监听 `8080` 端口，数据库与上传文件持久化保存在 `./data`。已内置 `ProxyFix`，反向代理透传 `X-Forwarded-Proto: https` 后 API 返回的下载链接将自动使用 `https://`。
