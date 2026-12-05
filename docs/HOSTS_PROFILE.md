# Hosts 域名映射与配置迁移

本文深入说明这两项功能的**行为细节与设计约束**。命令速查见 [用户指南](USER_GUIDE.md#7-域名映射hosts)。

---

## 1. Hosts 域名映射

### 1.1 与环境的关系

早期版本把「环境变量组」与「hosts 组」建模为互斥的两种类型。当前版本已统一：**任一环境都可同时持有环境变量与域名映射**。

```bash
envshelf group create local-services -d "本地微服务域名"
envshelf set local-services API_GATEWAY=http://api.local
envshelf hosts add local-services 127.0.0.1 api.local
envshelf hosts add local-services 127.0.0.1 auth.local
```

> 配置文件中的 `kind` 字段仅用于兼容旧配置，不参与任何判断。

### 1.2 同步语义

`hosts sync` 不是「追加」，而是**按当前启用状态整体重写标记块**：

| 当前启用环境的映射总数 | 行为 |
|---|---|
| > 0 | 用全部映射替换标记块内内容 |
| = 0 | 清空标记块内容（保留标记本身或整块移除） |

因此重复执行 sync 是幂等的。

### 1.3 标记块

```
# 用户原有条目
127.0.0.1 localhost
127.0.1.1 my-machine

# >>> envshelf managed >>>
127.0.0.1 api.local
127.0.0.1 auth.local
10.0.0.5 db.local
# <<< envshelf managed <<<
```

约束：

- **标记块外的内容永不改动**——这是本项目对系统文件的核心安全边界。
- 写入失败（权限不足）返回 `ElevationRequired`，提示用户提权后重试。
- 同一 hostname 在多个启用环境中出现时，合并后按出现顺序写入（高优先级环境先处理）。

### 1.4 提权

| 平台 | 机制 | 用户体验 |
|---|---|---|
| Windows | `Start-Process -Verb RunAs` | UAC 弹窗 |
| Linux | `pkexec <envshelf> ...` | polkit 认证弹窗（需桌面提供 agent） |
| macOS | `osascript ... with administrator privileges` | 系统密码弹窗 |

无图形环境（如 SSH、容器）时 `pkexec` 可能失败，此时请直接用 `sudo` 运行 `hosts sync`。

### 1.5 文件位置

| 平台 | 路径 |
|---|---|
| Windows | `C:\Windows\System32\drivers\etc\hosts` |
| Linux / macOS | `/etc/hosts` |

---

## 2. 配置迁移（导入 / 导出）

配置文件是纯 JSON（`version: 2`），迁移**以环境为单位**，不是整份覆盖：

| 能力 | 说明 |
|---|---|
| 预览 | `import <file> --dry-run` 列出文件中的环境与本地是否已存在，不写盘 |
| 按环境选择 | `--groups a,b` 只迁移指定环境，其余计入 `skipped` |
| 冲突模式 | `skip`（默认）/ `overwrite` / `rename`（`<name>-imported`） |
| 失败可见 | 变量非法时整组 `failed` 并给出原因，不静默丢字段 |
| 版本校验 | `version` 不在 `1..=2` 时拒绝导入 |

完整命令与 GUI 操作见 [用户指南 §8](USER_GUIDE.md#8-导入导出配置迁移)。

---

## 3. 配置文件格式

`~/.envshelf/config.toml` 完整示例见 [用户指南 §10](USER_GUIDE.md#10-配置文件)。

关键的向后兼容点：

| 字段 | 状态 |
|---|---|
| `groups[].kind` | 保留写入，读取后忽略 |
| `groups[].variables[].path_mode` | 生效；缺失时按 `override` 处理 |
| `groups[].hosts_entries` | 生效；与 variables 并存 |
| `version` | 导入文件格式版本，当前为 `2`；`1` 仍可读 |
