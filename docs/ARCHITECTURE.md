# 架构设计

## 1. 概述

EnvShelf 采用 DDD 分层 + TDD 驱动。核心目标：把「一套开发环境」建模为可启停、可叠加、可还原的状态，并让已打开的终端无需重启即可感知变化。

| 项 | 值 |
|---|---|
| 语言 | Rust 2021 |
| 前端 | React 19 + TypeScript + Tailwind + Vite |
| GUI 框架 | Tauri v2 |
| 架构模式 | DDD 分层 + Port/Adapter |
| 版本 | 0.1.0（workspace 统一管理） |

---

## 2. 分层

```
                 ┌──────────────┐
                 │  Interface   │  crates/cli · src-tauri + src
                 └──────┬───────┘
                        │ 调用
                 ┌──────▼───────┐
                 │ Application  │  Use Case · DTO · Port
                 └──────┬───────┘
                        │ 依赖
     ┌──────────────────▼──────────────────┐
     │              Domain                  │  聚合根 · 值对象 · 领域服务 · Repository trait
     └──────────────────▲──────────────────┘
                        │ 实现 trait
                 ┌──────┴───────┐
                 │Infrastructure│  TOML · StateWriter · Hosts · Elevation
                 └──────────────┘
```

依赖方向严格单向：`domain ← application ← infrastructure ← interface`。反向依赖视为架构违规。

| 层 | crate | 职责 | 外部依赖 |
|---|---|---|---|
| Domain | `envshelf-domain` | 聚合根、值对象、领域服务、`GroupRepository` / `SystemEnvRepository` trait、领域事件 | 仅 `thiserror`、`chrono` |
| Application | `envshelf-application` | 6 个 Use Case、DTO、`StateFileWriter` / `HostsFileWriter` / `ElevationService` Port | domain |
| Infrastructure | `envshelf-infrastructure` | `TomlGroupRepository`、`FileStateWriter`、`SystemHostsFileWriter`、`PlatformElevationService`、平台 env adapter | domain、application |
| Interface | `envshelf-cli`、`src-tauri` | clap 命令路由、Tauri IPC、React UI | 全部 |

---

## 3. 领域模型

### 3.1 聚合根 `ManagedGroup`

一个具名的「环境」。**同时**持有环境变量与 hosts 映射——两者互不排斥。

```rust
pub struct ManagedGroup {
    name: String,
    description: String,
    kind: GroupKind,              // 兼容字段，不参与任何业务判断
    variables: Vec<EnvVariable>,
    hosts_entries: Vec<HostsEntry>,
    active: bool,
    priority: Priority,
    events: Vec<DomainEvent>,
}
```

关键行为：

| 方法 | 语义 |
|---|---|
| `add_variable(v)` | 同 key 存在则替换（发出 `VariableUpdated`），否则追加（`VariableAdded`） |
| `add_hosts_entry(e)` | 同 hostname 存在则替换，否则追加 |
| `enable()` / `disable()` | 幂等；状态未变则不产生事件 |
| `duplicate(name)` | 复制描述、kind、优先级、全部变量与映射；**副本恒为 inactive** |

### 3.2 值对象

| 类型 | 说明 |
|---|---|
| `EnvVariable` | `key` + `value` + `path_mode`；校验 key 非空、格式合法 |
| `PathMode` | `Override` / `Prepend` / `Append` |
| `HostsEntry` | `ip` + `hostname`；校验 IP 格式与 hostname 合法性 |
| `Priority` | `u32`；冲突解决时数值大者胜出 |
| `GroupKind` | `Env` / `Hosts`——**仅用于向后兼容读写，不再限制内容** |

> 历史说明：早期版本用 `kind` 区分「变量组」与「hosts 组」，二者互斥。现已统一为单一环境模型，`kind` 保留在配置文件中以免破坏旧配置，读取后不参与任何逻辑分支。

### 3.3 配置迁移（导入 / 导出）

配置文件是纯 JSON（`version: 2`），迁移以**环境**为单位：

```rust
pub enum ImportMode { Skip, Overwrite, Rename }

pub struct ImportOptions {
    pub mode: ImportMode,
    pub groups: Option<Vec<String>>, // None = 文件内全部环境
}
```

- `preview()` 只读：列出文件中的环境与本地是否已存在，供 `--dry-run` 与 GUI 勾选使用。
- `import()` 先按 `groups` 过滤（未选中的计入 `skipped`），再按 `mode` 处理同名冲突；`rename` 生成 `<name>-imported[-N]`。
- `version` 必须落在 `1..=2`，否则整次导入失败；变量非法时整组计入 `failed` 并给出原因，**不静默丢字段**。

### 3.4 领域服务 `GroupPolicy`

`GroupPolicy::resolve(groups, sep) -> ResolvedEnvironment`

按 `priority` 升序处理（高优先级后写入，覆盖先前的值）：

1. `Override` → 直接写入 `variables`，并记入 `overridden`
2. `Prepend` / `Append` → 累积到独立的段列表
3. 段列表合并回 `variables`；无显式 Override 时以 `${KEY}` 占位（运行时展开）

输出的 `ResolvedEnvironment`：

```rust
pub struct ResolvedEnvironment {
    pub variables: HashMap<String, String>,          // 最终值
    pub managed_keys: Vec<String>,                   // 本轮托管的键
    pub compositions: HashMap<String, ValueComposition>, // 每个键由哪些段拼成
}

pub struct ValueComposition {
    pub prepends: Vec<String>,
    pub appends: Vec<String>,
    pub uses_existing: bool,   // 是否基于变量的当前值构建
}
```

`compositions` 的存在是为了让 **shell 写出器生成原生列表操作**，而不是依赖字符串插值——后者在 fish 中会直接语法错误，在 zsh 中分词行为不一致。

---

## 4. 数据流

### 4.1 启用环境

```
envshelf enable <name>
  → EnableGroupUseCase::execute
      ├─ repo.find_by_name → group.enable() → repo.save
      └─ SyncEnvironmentUseCase::execute
            ├─ repo.find_active
            ├─ GroupPolicy::resolve(active, ":")
            └─ FileStateWriter
                  ├─ write_bash   → ~/.envshelf/active.env
                  ├─ write_powershell → active.ps1
                  ├─ write_fish   → active.fish
                  └─ write_system_env（仅 Windows：写注册表 + 广播）
```

### 4.2 已打开的终端如何感知

```
用户按回车 → 提示符触发 hook
  ├─ stat 状态文件 mtime
  ├─ 未变 → 直接返回（常态路径，一次系统调用）
  └─ 已变 →
       ├─ 还原上一轮托管的键（有原值则还原，无原值则 unset）
       ├─ 首次托管某键时记录其原始值
       └─ source 状态文件
```

### 4.3 禁用与还原

禁用后重新解析，托管键集合可能为空。hook 依据上一轮记录的 `__ENVSHELF_ORIG_<KEY>` 把变量还原到**被接管前的值**。

这是本项目最关键的语义：**禁用不等于清空**。若简单 `unset PATH`，用户的 shell 会立刻失去 `PATH`，连 `bash` 都找不到。

---

## 5. Shell 集成

### 5.1 状态文件格式

**bash / zsh**（`active.env`）：

```bash
__ENVSHELF_MANAGED_KEYS="PATH API_URL"
export API_URL="http://api.local"
export PATH="/opt/bin:${PATH}"
```

**fish**（`active.fish`）——注意无字符串插值：

```fish
# __ENVSHELF_INCOMING_KEYS API_URL PATH
set -gx __ENVSHELF_MANAGED_KEYS API_URL PATH
set -gx API_URL "http://api.local"
set -gx PATH /opt/bin $PATH
```

**PowerShell**（`active.ps1`）：

```powershell
# __ENVSHELF_INCOMING_KEYS API_URL,PATH
$env:__ENVSHELF_MANAGED_KEYS = "API_URL,PATH"
$env:API_URL = "http://api.local"
$env:PATH = "/opt/bin;$env:PATH"
```

### 5.2 hook 触发器

| Shell | 注入位置 | 触发机制 |
|---|---|---|
| bash | `~/.bashrc` | `PROMPT_COMMAND` |
| zsh | `~/.zshrc` | `add-zsh-hook precmd` |
| fish | `~/.config/fish/config.fish` | `--on-event fish_prompt` |
| PowerShell | `$PROFILE` | 包装 `prompt` 函数 |

标记：`# >>> envshelf hook >>>` … `# <<< envshelf hook <<<`，重复注入时跳过。

### 5.3 跨 shell 不变量

| 不变量 | 原因 |
|---|---|
| 原始值必须可还原 | 否则禁用会摧毁 `PATH` |
| fish 用 `set -gx K v $K` / `set -ga K v` | `"${PATH}"` 在 fish 中是语法错误，且会中断整个文件的执行 |
| zsh 需 `setopt localoptions shwordsplit` | zsh 默认不对未加引号的展开分词 |
| zsh 用 `eval` 间接取值 | `${VAR_$x}` 触发 bad substitution |
| 状态文件带键清单标记 | hook 据此判断本轮要托管哪些键，才能正确还原 |

---

## 6. 跨平台

| 平台 | 持久化 | 提权 |
|---|---|---|
| Windows | 注册表 `HKCU\Environment` + `WM_SETTINGCHANGE` 广播 | `Start-Process -Verb RunAs`（UAC） |
| Linux | 状态文件 + shell hook | `pkexec`（polkit） |
| macOS | 状态文件 + shell hook | `osascript` with administrator privileges |

hosts 文件路径：Windows `C:\Windows\System32\drivers\etc\hosts`，其余 `/etc/hosts`。

> `crates/infrastructure/src/platform/{windows,linux,macos}.rs` 提供系统级环境持久化适配器（`SystemEnvRepository`）；当前主流程依赖状态文件 + hook，该适配器作为可选的持久化后端保留。

---

## 7. 测试策略

| 层 | 位置 | 方式 | 数量 |
|---|---|---|---|
| Domain | `crates/domain/tests/*.rs` | 纯领域逻辑，无 mock | 50 |
| Application | `crates/application/src/tests.rs` | 内存 mock Repository / Writer | 14 |
| Infrastructure | `crates/infrastructure/tests/*.rs` | `tempfile` 真实文件读写 | 19 |
| CLI | `crates/cli/tests/cli_test.rs` | `assert_cmd` 真实进程 | 14 |
| **合计** | | | **103** |

单元测试无法覆盖的部分（见 [开发手册 §5.3](DEVELOPMENT.md#53-真机验证不能只靠单元测试的部分)）需真机验证：shell hook 的实际生效与还原、`PATH` 完整性、真实 `/etc/hosts` 解析。

---

## 8. 关键依赖

| Crate | 用途 |
|---|---|
| `clap` | CLI 参数解析 |
| `serde` / `toml` | 配置序列化 |
| `serde_json` | 导入导出 |
| `thiserror` | 错误类型 |
| `dirs` | 跨平台路径 |
| `tauri` v2 | GUI 框架 |
| `winreg` / `windows` | Windows 注册表与广播（仅 Windows） |
| `tempfile` | 测试隔离 |
| `assert_cmd` | CLI E2E |
| `proptest` | Domain 值对象属性测试 |

---

## 9. 已知设计取舍

| 取舍 | 理由 | 代价 |
|---|---|---|
| 用状态文件 mtime 而非进程间通信 | 零依赖、跨 shell 通用 | 秒级精度，同一秒内连续改动可能漏检 |
| `kind` 保留但不使用 | 不破坏旧配置 | 配置中出现冗余字段 |
| GUI 侧边直接操作开关 | 交互直观 | 需额外的详情刷新机制避免徽章与实际状态不一致 |
| Domain 不引入 serde | 保持纯逻辑 | Infrastructure 需维护独立的持久化结构 |
