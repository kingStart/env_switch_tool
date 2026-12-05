# 用户指南

EnvShelf 的完整使用说明。安装与初始化见 [README](../README.md#安装)。

---

## 1. 核心概念

| 概念 | 含义 |
|---|---|
| **环境（Environment）** | 一组环境变量 + 域名映射的集合，可独立启用/禁用。**一个环境同时承载两者** |
| **启用（Enable）** | 应用该环境的内容；变量写入状态文件，hosts 待同步 |
| **配置迁移** | 按环境选择导入：跳过 / 覆盖 / 重命名，可先预览再写入 |
| **优先级** | 数字越大越高。多个启用环境定义同一变量时，高者胜出 |
| **托管键** | 当前由 EnvShelf 管理的变量键。禁用时会还原为托管前的值 |

---

## 2. 命令总览

```
envshelf [--config-dir <DIR>] <COMMAND>
```

| 命令 | 用途 |
|---|---|
| `init` | 初始化配置目录并注入 shell hook |
| `group` | 环境管理（list / create / delete / duplicate / show） |
| `set` | 设置环境变量 |
| `unset` | 删除环境变量 |
| `enable` / `disable` | 启用 / 停用一个或多个环境 |
| `status` | 查看当前生效状态 |
| `hosts` | 域名映射管理（add / remove / sync） |
| `shell init <shell>` | 输出 hook 脚本（手动集成用） |
| `export` / `import` | 配置迁移（按环境选择、三种冲突模式、`--dry-run` 预览） |

所有命令支持全局 `--config-dir <DIR>`，用于隔离配置（测试或临时环境）。

---

## 3. 初始化

```bash
envshelf init
```

- 创建 `~/.envshelf/`
- 检测并注入 hook 到 `~/.bashrc`、`~/.zshrc`、`~/.config/fish/config.fish`、PowerShell profile
- 已注入的文件会被跳过（依据标记块判断）

手动集成（`init` 未覆盖到的情况）：

```bash
# bash / zsh
eval "$(envshelf shell init bash)"      # zsh 也用 bash 脚本，内部自适应
# fish
envshelf shell init fish | source
# PowerShell
envshelf shell init pwsh | Invoke-Expression
```

---

## 4. 环境管理

### 4.1 创建

```bash
envshelf group create <NAME> [-d "描述"] [-p 优先级]
# 例
envshelf group create local-fullstack -d "本地全栈开发" -p 10
```

| 选项 | 说明 |
|---|---|
| `-d, --description` | 描述，默认空 |
| `-p, --priority` | 优先级，默认 0，越大越优先 |
| `-k, --kind` | **兼容字段**，默认 `env`，不再限制内容，可忽略 |

### 4.2 查看

```bash
envshelf group list          # 表格：名称 / 是否启用 / 优先级 / 变量数 / 映射数
envshelf group show <NAME>   # 详情：全部变量与映射
```

### 4.3 复制

```bash
envshelf group duplicate <源> <新名>
```

复制描述、优先级、全部变量与域名映射。**副本默认未启用**，便于基于现有环境派生新环境（如 staging）。

### 4.4 删除

```bash
envshelf group delete <NAME>
```

---

## 5. 环境变量

### 5.1 设置

```bash
envshelf set <环境> KEY=VALUE [KEY2=VALUE2 ...]
```

三种模式通过前缀区分：

| 语法 | 模式 | 行为 |
|---|---|---|
| `KEY=VALUE` | Override | 直接覆盖 |
| `+KEY=VALUE` | Prepend | 前置到现有值之前（用路径分隔符连接） |
| `KEY+=VALUE` | Append | 追加到现有值之后 |

```bash
envshelf set local-fullstack API_URL=http://api.local   # 覆盖
envshelf set local-fullstack +PATH=/opt/local/bin       # PATH 前置
envshelf set local-fullstack LD_LIBRARY_PATH+=/opt/lib  # 追加
envshelf set local-fullstack A=1 B=2                    # 一次多个
```

> **同一个 key 只能有一种模式**：对已存在的 key 再次 `set` 会整体替换该变量的模式与值，
> 不是追加。例如先 `+PATH=/a` 再 `PATH+=/b`，最终只有 `/b`（append 模式）。
> 若需前后都加，请分别使用不同的 key，或用一次 `+KEY=` 表达完整的前置段。

### 5.2 删除

```bash
envshelf unset <环境> KEY [KEY2 ...]
```

### 5.3 生效时机

`set` / `unset` 在环境**已启用**时会立即重写状态文件，已打开的终端在下一次提示符刷新时获得新值。

---

## 6. 启用与禁用

```bash
envshelf enable <NAME> [NAME2 ...]
envshelf disable <NAME> [NAME2 ...]
envshelf status
```

- 启用多个环境时按优先级合并。
- 禁用后变量**还原为托管前的值**，不会留空。
- `status` 显示当前生效的合并结果。

### 优先级冲突示例

```bash
envshelf group create prod-db -p 20
envshelf group create dev-db  -p 5
envshelf set prod-db DATABASE_URL=postgres://prod-host/db
envshelf set dev-db  DATABASE_URL=postgres://localhost/db

envshelf enable prod-db dev-db
envshelf status
# → DATABASE_URL = postgres://prod-host/db   （priority 20 > 5）
```

---

## 7. 域名映射（Hosts）

### 7.1 增删

```bash
envshelf hosts add <环境> <IP> <域名>
envshelf hosts remove <环境> <域名>
```

```bash
envshelf hosts add local-fullstack 127.0.0.1 api.local
envshelf hosts add local-fullstack 127.0.0.1 db.local
```

同一 hostname 再次添加会替换其 IP。

### 7.2 同步到系统

```bash
envshelf enable local-fullstack
sudo envshelf hosts sync     # Linux / macOS
# Windows：以管理员身份运行
```

同步行为：

- 收集所有**已启用**环境的映射
- 只替换 hosts 文件中 `# >>> envshelf managed >>>` 与 `# <<< envshelf managed <<<` 之间的内容
- 标记块之外的用户条目原样保留
- 无任何映射时清空标记块内容

### 7.3 验证

```bash
getent hosts api.local        # Linux
ping -c1 api.local            # 通用
curl http://api.local:<port>/ # 真实连通性
```

### 7.4 hosts 文件位置

| 平台 | 路径 |
|---|---|
| Windows | `C:\Windows\System32\drivers\etc\hosts` |
| Linux / macOS | `/etc/hosts` |

---

## 8. 导入导出（配置迁移）

配置文件是纯 JSON（`version: 2`）。迁移以**环境**为单位：可以从文件里只挑几个环境导入，其余不动。

### 8.1 导出

```bash
envshelf export                          # 输出到 stdout
envshelf export -o config.json           # 输出到文件
envshelf export -g a -g b -o part.json   # 只导出指定环境
```

### 8.2 预览（不写入）

```bash
envshelf import config.json --dry-run
```

打印文件中的环境清单（名称、变量数、映射数、本地是否已存在），**不写任何东西**。

### 8.3 冲突模式

| 模式 | 行为 |
|---|---|
| `skip`（默认，别名 `merge`） | 保留本地环境，忽略同名项 |
| `overwrite`（别名 `replace`） | 用文件内容替换本地环境 |
| `rename`（别名 `copy`） | 以 `<名称>-imported`、`-imported-2` 导入，两者都保留 |

```bash
envshelf import config.json --mode skip
envshelf import config.json --mode overwrite
envshelf import config.json --mode rename
```

### 8.4 按环境选择

```bash
envshelf import config.json --groups api,web   # 只迁移这两个环境
```

未选中的环境计入 `skipped`，本地同名配置完全不受影响。

### 8.5 结果

```
Import complete (mode 'overwrite'): 2 imported, 1 overwritten, 1 skipped, 0 renamed, 0 failed
  renamed: api -> api-imported
  failed: broken (variable 'BAD KEY': ...)
```

- 变量非法时**整组失败并给出原因**，不会静默丢字段；
- `version` 不在 `1..=2` 范围内时直接拒绝，避免半途写入；
- 导入前请先 `export` 备份。

### 8.6 GUI

左上角「导入 / 导出」按钮：

- **导出配置**：生成 JSON，一键复制到剪贴板；
- **导入配置**：选择 `.json` 文件或粘贴 JSON →「预览」→ 勾选环境 → 选择冲突模式 →「迁移选中项」。

浏览器/webview 内读取文件，不做平台分支，Windows / Linux / macOS 行为一致。

---

## 9. 配置文件

位置：`~/.envshelf/config.toml`

> 从旧版本升级：旧的 `~/.envtools` 目录会被自动识别（新目录不存在时回落使用）；想正式迁移可将其重命名为 `~/.envshelf`。hosts 与 shell hook 的旧 `envtools` 标记块会被自动清除并替换为 `envshelf` 标记。

```toml
[[groups]]
name = "local-fullstack"
description = "本地全栈开发"
kind = "env"          # 兼容字段，读取时忽略
active = true
priority = 10

[[groups.variables]]
key = "API_URL"
value = "http://api.local"
path_mode = "override"

[[groups.variables]]
key = "PATH"
value = "/opt/local/bin"
path_mode = "prepend"

[[groups.hosts_entries]]
ip = "127.0.0.1"
hostname = "api.local"

```

`path_mode` 可选值：`override` / `prepend` / `append`。

### 状态文件

| 文件 | 用途 |
|---|---|
| `active.env` | bash / zsh 加载 |
| `active.fish` | fish 加载 |
| `active.ps1` | PowerShell 加载 |

**不要手动编辑状态文件**，它会在每次启用/禁用/修改时被整体重写。

---

## 11. GUI

安装 Tauri 版本后：

- **左侧**：环境列表。开关即时启停；悬停显示复制、删除图标
- **右侧**：两个标签页
  - `域名映射`：添加 IP + 域名，表格展示
  - `环境变量`：添加 键 / 值 / 模式
- **顶部右侧**：`同步 Hosts`（写入系统 hosts）、`复制`（当前环境）
- **左上齿轮**：主题（跟随系统 / 浅色 / 深色）、语言（English / 中文）
- **托盘**：常驻，快速切换环境

---

## 12. 故障排查

| 现象 | 排查 |
|---|---|
| 启用后变量不生效 | 终端是否为 init 之后新开的？`echo $PROMPT_COMMAND` 是否含 `__envshelf_hook` |
| 修改后终端未刷新 | 状态文件按秒级 mtime 判断，等待 1 秒后再触发一次提示符 |
| `PATH` 变短或命令找不到 | 检查 hook 是否为最新版本（旧版本禁用时会摧毁 PATH）；重新 `envshelf init` |
| fish 报语法错误 | 状态文件由旧版本写出，重新 `envshelf enable` 一次即可重写 |
| `hosts sync` 提示权限不足 | 使用 `sudo`（Linux/macOS）或以管理员运行（Windows） |
| 域名不解析 | 确认环境已启用并已 `hosts sync`；`getent hosts <域名>` 验证 |
| GUI 打不开 / 白屏 | 开发构建需要 Vite 服务在 5173 端口；正式包不会。见[开发手册](DEVELOPMENT.md#62-gui) |

---

## 13. 支持的 Shell

| Shell | 触发点 | 注入文件 |
|---|---|---|
| bash | `PROMPT_COMMAND` | `~/.bashrc` |
| zsh | `precmd` hook | `~/.zshrc` |
| fish | `fish_prompt` event | `~/.config/fish/config.fish` |
| PowerShell | 包装 `prompt` 函数 | `$PROFILE` |

> PowerShell 支持尚未在 Windows 真机验证，详见 README 的「已知限制」。
