# EnvShelf

[![CI](https://github.com/kingStart/envshelf/actions/workflows/ci.yml/badge.svg)](https://github.com/kingStart/envshelf/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

跨平台开发环境切换工具。**一个环境同时承载环境变量与 hosts 域名映射**，一键启用/禁用，已打开的终端实时生效，无需重启。

> 命名：项目现名 **EnvShelf**，配置目录为 `~/.envshelf`。旧版本（`envtools`）的 `~/.envtools` 目录会被自动识别并在新目录不存在时继续使用，可手动重命名为 `~/.envshelf` 完成迁移。

支持 CLI 与 GUI 双形态，覆盖 bash / zsh / fish / PowerShell。

---

## 为什么需要它

日常开发常在多套配置间切换：本地全栈需要 `api.local → 127.0.0.1` 同时把 `API_URL` 指向本地；切到预发又要整套换掉。传统做法是手动改 `/etc/hosts`、手改 `~/.bashrc`、再 `source` 一遍——易错、不可回滚、已开的终端还得重开。

EnvShelf 把这些收进「环境」这一个概念：

- 一个环境 = 环境变量 + 域名映射（**不再二选一**）
- 启用即生效，禁用即还原（保留你原本的值，不是清空）
- 多个环境可叠加，按优先级解决冲突

---

## 特性

| 特性 | 说明 |
|---|---|
| 统一环境模型 | 同一个环境可同时持有变量与域名映射 |
| 实时生效 | 基于状态文件 mtime，已打开的终端在下一次提示符刷新时生效 |
| 安全还原 | 记录首次托管前的原值，禁用后精确还原（`PATH` 不会被打断） |
| 三种合并模式 | `override` 覆盖 / `prepend` 前置 / `append` 追加 |
| 优先级冲突解决 | 多环境定义同一变量时，高优先级胜出 |
| 环境复制 | 一键复制环境（含全部内容），副本默认未启用 |
| 导入模式 | 导入时按环境选择 `skip` / `overwrite` / `rename`，支持 `--dry-run` 预览 |
| Hosts 标记块 | 只替换 `# >>> envshelf managed >>>` 块内内容，不碰手写条目 |
| 跨平台 | Windows / Linux / macOS；bash / zsh / fish / PowerShell |
| 配置迁移 | JSON 格式（`version: 2`），CLI 与 GUI 均可按环境迁移 |
| 双形态 | CLI + Tauri GUI（含系统托盘） |

---

## 安装

### 从 Release 下载

到 [Releases](https://github.com/kingStart/envshelf/releases) 下载对应平台的 CLI 二进制或 GUI 安装包。

### 从源码编译

```bash
git clone https://github.com/kingStart/envshelf.git
cd envshelf

# CLI
cargo install --path crates/cli

# GUI（需要 Node.js 20+，Linux 还需 GTK3/WebKit2GTK 开发包，见 docs/DEVELOPMENT.md）
npm install && npm run build
cd src-tauri && cargo build --release
```

### 初始化（仅一次）

```bash
envshelf init
```

自动识别 shell 并把 hook 注入 `~/.bashrc` / `~/.zshrc` / `~/.config/fish/config.fish` / PowerShell profile。重启终端后生效。

> 已注入过则跳过；Windows GUI 首次启动也会自动注入 PowerShell hook。

---

## 快速开始

```bash
# 创建一个环境
envshelf group create local-fullstack -d "本地全栈开发" -p 10

# 环境变量（PATH 前置用 + 前缀，追加用 +=）
envshelf set local-fullstack API_URL=http://api.local
envshelf set local-fullstack +PATH=/opt/local/bin

# 同一个环境里加域名映射
envshelf hosts add local-fullstack 127.0.0.1 api.local
envshelf hosts add local-fullstack 127.0.0.1 db.local

# 启用：变量立即生效；hosts 需同步到系统文件（要管理员权限）
envshelf enable local-fullstack
sudo envshelf hosts sync

# 验证
echo $API_URL          # → http://api.local
getent hosts api.local # → 127.0.0.1 api.local

# 复制一份做预发
envshelf group duplicate local-fullstack local-fullstack-staging
```

完整命令参考见 [docs/USER_GUIDE.md](docs/USER_GUIDE.md)。

---

## GUI

![界面示意：左侧环境列表，右侧「域名映射 / 环境变量」双标签页](docs/images/gui.png)

- 左侧：环境列表，悬停出现复制 / 删除，开关即时启用/禁用
- 右侧：`域名映射` 与 `环境变量` 两个标签页，分别管理同一环境的两类内容
- 设置：主题（跟随系统 / 浅色 / 深色）与语言（English / 中文）
- 托盘：常驻后台，快速切换环境

---

## 工作原理

```
envshelf enable <env>
   ├─ config.toml 标记 active = true
   ├─ 合并所有已启用环境（按优先级）
   └─ 写出状态文件 ~/.envshelf/active.env / .fish / .ps1
              │
              ▼
已打开的终端（每次提示符）
   ├─ 比较状态文件 mtime
   ├─ 有变化：先还原上一轮托管的键（保留原始值）
   └─ source 状态文件 → 新值生效
```

hook 的常态开销是**一次 `stat` 调用**，文件未变则不做任何事。

---

## 文档

| 文档 | 内容 |
|---|---|
| [用户指南](docs/USER_GUIDE.md) | 完整使用说明与 CLI 参考 |
| [架构设计](docs/ARCHITECTURE.md) | 分层架构、领域模型、数据流 |
| [Hosts 与配置迁移](docs/HOSTS_PROFILE.md) | 两大功能专题 |
| [开发手册](docs/DEVELOPMENT.md) | 构建、测试、二次开发 |
| [贡献指南](CONTRIBUTING.md) | 分支、提交、PR 与评审流程 |
| [CI/CD](docs/githubAction.md) | 流水线说明 |

AI 协作上下文见 [AGENTS.md](AGENTS.md)。

---

## 支持的平台

| 平台 | 架构 |
|---|---|
| Linux | x86_64 / aarch64 |
| macOS | x86_64 / aarch64 |
| Windows | x86_64 / aarch64 |

---

## 已知限制

- **Windows / macOS 验证不完整**：两个目标都已交叉编译通过，Windows 的 103 个测试也在
  Wine 下全部通过。但**都没有在真机上运行过** —— Windows 侧未验证 PowerShell 实际求值、
  注册表写入、UAC 提权与 GUI 渲染；macOS 侧因产物是 Mach-O，仅完成 `cargo check`，
  `osascript` 提权、`launchctl setenv`、签名公证均无证据。请先小范围试用。
- 状态文件按**秒级 mtime** 判断变更，同一秒内连续修改可能不触发即时刷新。
- `hosts sync` 需要管理员权限；Linux 通过 `pkexec` 提权，需要桌面环境提供 polkit agent。

---

## 参与贡献

欢迎 Issue 与 PR。开始前请阅读 [CONTRIBUTING.md](CONTRIBUTING.md)。提交信息受钩子校验，格式为 `<类型>(<信息位>): <描述>`。

---

## License

[MIT](LICENSE)
