# 用户指南

EnvTools 的完整使用说明。安装与初始化见 [README](../README.md#安装)。

---

## 1. 核心概念

| 概念 | 含义 |
|---|---|
| **环境（Environment）** | 一组环境变量 + 域名映射的集合，可独立启用/禁用。**一个环境同时承载两者** |
| **启用（Enable）** | 应用该环境的内容；变量写入状态文件，hosts 待同步 |
| **Profile 场景** | 多个环境的集合，一键整体启停 |
| **优先级** | 数字越大越高。多个启用环境定义同一变量时，高者胜出 |
| **托管键** | 当前由 EnvTools 管理的变量键。禁用时会还原为托管前的值 |

---

## 2. 命令总览

```
envtools [--config-dir <DIR>] <COMMAND>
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
| `profile` | 场景管理（list / create / delete / show / activate / deactivate） |
| `shell init <shell>` | 输出 hook 脚本（手动集成用） |
| `export` / `import` | JSON 导入导出 |

所有命令支持全局 `--config-dir <DIR>`，用于隔离配置（测试或临时环境）。

---

## 3. 初始化

```bash
envtools init
```

- 创建 `~/.envtools/`
- 检测并注入 hook 到 `~/.bashrc`、`~/.zshrc`、`~/.config/fish/config.fish`、PowerShell profile
- 已注入的文件会被跳过（依据标记块判断）

手动集成（`init` 未覆盖到的情况）：

```bash
# bash / zsh
eval "$(envtools shell init bash)"      # zsh 也用 bash 脚本，内部自适应
# fish
envtools shell init fish | source
# PowerShell
envtools shell init pwsh | Invoke-Expression
```

---

## 4. 环境管理

### 4.1 创建

```bash
envtools group create <NAME> [-d "描述"] [-p 优先级]
# 例
envtools group create local-fullstack -d "本地全栈开发" -p 10
```

| 选项 | 说明 |
|---|---|
| `-d, --description` | 描述，默认空 |
| `-p, --priority` | 优先级，默认 0，越大越优先 |
| `-k, --kind` | **兼容字段**，默认 `env`，不再限制内容，可忽略 |

### 4.2 查看

```bash
envtools group list          # 表格：名称 / 是否启用 / 优先级 / 变量数 / 映射数
envtools group show <NAME>   # 详情：全部变量与映射
```

### 4.3 复制

```bash
envtools group duplicate <源> <新名>
```

复制描述、优先级、全部变量与域名映射。**副本默认未启用**，便于基于现有环境派生新环境（如 staging）。

### 4.4 删除

```bash
envtools group delete <NAME>
```

---

## 5. 环境变量

### 5.1 设置

```bash
envtools set <环境> KEY=VALUE [KEY2=VALUE2 ...]
```

三种模式通过前缀区分：

| 语法 | 模式 | 行为 |
|---|---|---|
| `KEY=VALUE` | Override | 直接覆盖 |
| `+KEY=VALUE` | Prepend | 前置到现有值之前（用路径分隔符连接） |
| `KEY+=VALUE` | Append | 追加到现有值之后 |

```bash
envtools set local-fullstack API_URL=http://api.local   # 覆盖
envtools set local-fullstack +PATH=/opt/local/bin       # PATH 前置
envtools set local-fullstack LD_LIBRARY_PATH+=/opt/lib  # 追加
envtools set local-fullstack A=1 B=2                    # 一次多个
```

> **同一个 key 只能有一种模式**：对已存在的 key 再次 `set` 会整体替换该变量的模式与值，
> 不是追加。例如先 `+PATH=/a` 再 `PATH+=/b`，最终只有 `/b`（append 模式）。
> 若需前后都加，请分别使用不同的 key，或用一次 `+KEY=` 表达完整的前置段。

### 5.2 删除

```bash
envtools unset <环境> KEY [KEY2 ...]
```

### 5.3 生效时机

`set` / `unset` 在环境**已启用**时会立即重写状态文件，已打开的终端在下一次提示符刷新时获得新值。

---

## 6. 启用与禁用

```bash
envtools enable <NAME> [NAME2 ...]
envtools disable <NAME> [NAME2 ...]
envtools status
```

- 启用多个环境时按优先级合并。
- 禁用后变量**还原为托管前的值**，不会留空。
- `status` 显示当前生效的合并结果。

### 优先级冲突示例

```bash
envtools group create prod-db -p 20
envtools group create dev-db  -p 5
envtools set prod-db DATABASE_URL=postgres://prod-host/db
envtools set dev-db  DATABASE_URL=postgres://localhost/db

envtools enable prod-db dev-db
envtools status
# → DATABASE_URL = postgres://prod-host/db   （priority 20 > 5）
```

---

## 7. 域名映射（Hosts）

### 7.1 增删

```bash
envtools hosts add <环境> <IP> <域名>
envtools hosts remove <环境> <域名>
```

```bash
envtools hosts add local-fullstack 127.0.0.1 api.local
envtools hosts add local-fullstack 127.0.0.1 db.local
```

同一 hostname 再次添加会替换其 IP。

### 7.2 同步到系统

```bash
envtools enable local-fullstack
sudo envtools hosts sync     # Linux / macOS
# Windows：以管理员身份运行
```

同步行为：

- 收集所有**已启用**环境的映射
- 只替换 hosts 文件中 `# >>> envtools managed >>>` 与 `# <<< envtools managed <<<` 之间的内容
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

## 8. Profile 场景

### 8.1 创建与查看

```bash
envtools profile create <NAME> [-d "描述"] [-g 环境1,环境2]
envtools profile list
envtools profile show <NAME>
```

### 8.2 启停

```bash
envtools profile activate <NAME>     # 启用全部成员环境
envtools profile deactivate <NAME>   # 停用全部成员环境
envtools profile delete <NAME>
```

**叠加语义**：激活 Profile 只启用其成员，不影响其他已启用环境。

---

## 9. 导入导出

```bash
envtools export                      # 输出到 stdout
envtools export -o config.json       # 输出到文件
envtools export -g a -g b -o part.json   # 只导出指定环境

envtools import config.json              # 跳过已存在的环境
envtools import config.json --overwrite  # 覆盖已存在的环境
```

适用：团队共享配置、新机器恢复、环境备份。

---

## 10. 配置文件

位置：`~/.envtools/config.toml`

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

[[profiles]]
name = "fullstack"
description = "全栈开发"
groups = ["local-fullstack"]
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
| 启用后变量不生效 | 终端是否为 init 之后新开的？`echo $PROMPT_COMMAND` 是否含 `__envtools_hook` |
| 修改后终端未刷新 | 状态文件按秒级 mtime 判断，等待 1 秒后再触发一次提示符 |
| `PATH` 变短或命令找不到 | 检查 hook 是否为最新版本（旧版本禁用时会摧毁 PATH）；重新 `envtools init` |
| fish 报语法错误 | 状态文件由旧版本写出，重新 `envtools enable` 一次即可重写 |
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
