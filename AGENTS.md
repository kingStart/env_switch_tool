# AGENTS.md

本文件为 AI 编码助手提供项目上下文。人类贡献者请读 [CONTRIBUTING.md](CONTRIBUTING.md) 与 [开发手册](docs/DEVELOPMENT.md)。

---

## 1. 项目是什么

EnvShelf —— 跨平台开发环境切换工具。一个「环境」同时承载**环境变量**与 **hosts 域名映射**，一键启停，已打开的终端实时生效。

- Rust workspace（4 个 crate）+ Tauri v2 + React 19
- 目标平台：Windows / Linux / macOS，x86_64 与 aarch64
- Shell：bash / zsh / fish / PowerShell
- 架构：DDD 分层 + Port/Adapter；TDD 工作流

---

## 2. 必须遵守的硬约束

改动前先确认不违反以下任何一条。违反会被评审退回。

### 2.1 依赖方向

```
domain ← application ← infrastructure ← (cli | src-tauri)
```

- Domain **零框架依赖**：禁止 serde / clap / tokio / 任何 I/O。
- trait 定义在内层（`GroupRepository` 在 domain，`StateFileWriter` 在 application），实现在 infrastructure。
- 禁止内层反向依赖外层。

### 2.2 Shell 集成不变量（最高风险区）

修改 `crates/cli/src/commands/mod.rs` 的 hook 生成或 `crates/infrastructure/src/shell/state_writer.rs` 时：

1. **原始值必须可还原**。首次托管某键时把原值存入 `__ENVSHELF_ORIG_<KEY>`，每轮应用前先还原。否则禁用环境会把 `PATH` 清空，用户的 shell 直接瘫痪。
2. **值要转义，但占位符要保留**——这两者冲突，最易写错：
   - 普通值中的 `$`、`` ` ``、`"`、`\`（bash）或 `'`（fish/pwsh）不转义，用户值里的 `$(...)` 会在 source 时被执行（已实测验证过此漏洞）。
   - 但 `+PATH=` 产生的 `${PATH}` 是**占位符**，必须保持可展开，hook 在此前刚还原了 `PATH`。转义它会得到字面量 `"${PATH}"`，实测会让 PATH 彻底失效。
   - 正确写法：按 `compositions` 分支——组合键分段拼接（占位符不加引号），普通键整体转义。
3. **fish 禁止字符串插值**。`set -gx PATH "/x:${PATH}"` 在 fish 中既是语法错误又会中断整个状态文件。必须 `set -gx PATH '/x' $PATH`，追加用 `set -ga`。
4. **zsh 需 `setopt localoptions shwordsplit`**，且禁止 `${VAR_$x}` 形式（bad substitution），用 `eval` 间接取值。
5. **状态文件的键清单标记**是 hook 判断托管范围的唯一依据：bash 用 `__ENVSHELF_MANAGED_KEYS="..."`，fish 与 pwsh 用 `# __ENVSHELF_INCOMING_KEYS ...`。
6. 改 hook 或 writer 后，**必须在真实 bash / zsh / fish 中验证**启用 → 修改 → 禁用全流程，确认 `PATH` 完整且特殊字符值不被执行。

### 2.3 hosts 安全边界

- 只替换 `# >>> envshelf managed >>>` 与 `# <<< envshelf managed <<<` 之间的内容。
- 标记块外的用户条目**永不改动**。
- 同步失败返回 `ElevationRequired`，不得静默忽略。

### 2.4 用户可见文案

全部走 `src/i18n/index.ts`（GUI）或 CLI 输出层，**禁止硬编码中文/英文文案到组件**。Domain 层错误是语言无关的语义枚举。

### 2.5 Tailwind 色阶

只用 Tailwind **默认**色阶。`gray-750`、`slate-850` 这类自定义值不会生成 CSS 类，表现为「样式不生效」。排查深色模式问题时优先怀疑这一点。

---

## 3. 代码地图

```
crates/domain/src/
  model/managed_group.rs     聚合根：变量/映射的增删、enable/disable、duplicate
  model/env_variable.rs      值对象：key/value/path_mode + 校验
  model/hosts_entry.rs       值对象：ip/hostname + 校验
  model/priority.rs          值对象：优先级比较
  model/group_kind.rs        兼容枚举（不参与逻辑）
  service/group_policy.rs    核心：跨环境合并 + ValueComposition
  repository.rs              Repository trait
  event.rs                   领域事件

crates/application/src/
  use_case/enable_group.rs   启用 + 触发同步
  use_case/disable_group.rs  禁用 + 触发同步
  use_case/sync_environment.rs  解析并写状态文件
  use_case/manage_group.rs   增删查 + duplicate_group
  use_case/export_import.rs  JSON 导入导出
  port.rs                    StateFileWriter / HostsFileWriter / ElevationService
  dto.rs                     跨层数据传输

crates/infrastructure/src/
  persistence/toml_repository.rs   config.toml 读写
  shell/state_writer.rs            三种 shell 状态文件写出（高风险）
  hosts/writer.rs                  标记块写入
  hosts/elevation.rs               pkexec / osascript / RunAs
  platform/{linux,macos,windows}.rs  系统级环境持久化适配器

crates/cli/src/
  main.rs                    clap 定义
  commands/mod.rs            命令实现 + shell hook 生成（高风险）

src-tauri/src/
  lib.rs                     invoke_handler 注册 + Windows PS hook 注入
  commands.rs                20 个 IPC 命令
  tray.rs                    托盘菜单

src/
  App.tsx                    全局状态、布局、增删改查编排
  components/EnvironmentList.tsx    左侧列表 + 开关/复制/删除
  components/EnvironmentEditor.tsx  右侧双标签页
  components/CreateEnvironmentModal.tsx
  components/DuplicateEnvironmentModal.tsx
  components/MigrationModal.tsx      配置导入/导出（按环境迁移）
  components/SettingsPanel.tsx      主题与语言
  i18n/index.ts              en/zh 全量文案
```

---

## 4. 常见任务的正确路径

### 新增 GUI 功能（四处齐全，缺一不通）

1. `src-tauri/src/commands.rs` 加 `#[tauri::command]`
2. `src-tauri/src/lib.rs` 的 `invoke_handler` 注册
3. 需要业务逻辑则在 `crates/application/src/use_case/` 建用例
4. React 侧组件 + `src/i18n/index.ts` 文案

### 新增 CLI 命令

1. `crates/cli/src/main.rs` 加 clap 变体
2. `crates/cli/src/commands/mod.rs` 实现（保持薄，只做转换 + 调 Use Case）
3. `crates/cli/tests/cli_test.rs` 加 `assert_cmd` 端到端测试
4. 更新 `README.md` 与 `docs/USER_GUIDE.md`

### 修改领域行为

先写失败测试（`crates/domain/tests/`），再改 `managed_group.rs` / `group_policy.rs`。Domain 测试**不允许 mock**。

---

## 5. 测试与验证

```bash
cargo test --workspace                      # 103 个测试，必须全绿
cargo fmt --all -- --check
cargo clippy --workspace -- -D warnings
npx tsc --noEmit                            # 动前端时
```

**`cargo test --workspace` 不编译 `src-tauri`**（它是独立 cargo 项目、workspace 中 exclude）。GUI 改动必须单独 `cd src-tauri && cargo build`。

真机验证要求（单元测试覆盖不到）：

| 改动 | 必须验证 |
|---|---|
| shell hook / state_writer | bash、zsh、fish 三种真实 shell 的启用→修改→禁用全流程，`PATH` 完整 |
| hosts 同步 | 真实 `/etc/hosts` 写入、`getent hosts` 解析、用户条目保留、禁用后清理 |
| GUI 布局 | 浅色 + 深色两种主题，中英文两种语言 |

已知陷阱：状态文件按**秒级 mtime** 判断变更。验证实时更新时两次写入需间隔 ≥1 秒，否则 hook 认为文件未变。

---

## 6. 提交规范（钩子强制）

```
<类型>(<信息位>): <描述>
```

| 类型 | 信息位 | 示例 |
|---|---|---|
| `feat` | **必填** `#<数字>` | `feat(#1234): 新增环境复制` |
| `fix` | **必填** `#<数字>` / `st` / `ac` | `fix(st): 修正深色模式色阶` |
| `perf` `chore` `test` `refactor` `build` `style` `docs` | 可选模块名 | `docs(readme): 重写快速开始` |

`feat` 不接受 `st`/`ac`/模块名。其他类型不接受 `#数字`。`Merge`/`Revert` 开头跳过校验。

---

## 7. 当前状态与已知缺口

| 项 | 状态 |
|---|---|
| Linux（bash/zsh/fish） | 已真机验证：变量生效、实时更新、PATH 合并、禁用还原、hosts 解析、特殊字符不执行 |
| GUI（Linux） | 已真机验证：双标签页、复制、启停、主题、双语 |
| Windows（编译 + 测试） | 交叉编译通过；103 个测试在 **Wine** 下全部通过（`cargo test --target x86_64-pc-windows-gnu`） |
| Windows（运行时） | **部分验证**：`.exe` 可运行、生成 `active.ps1` 内容正确、hook 逻辑以等价模型验证通过 |
| Windows（未覆盖） | **未验证**：PowerShell 解释器对生成脚本的真实求值、注册表写入与广播、UAC 提权、Tauri GUI 渲染 |
| macOS（编译） | `cargo check --tests` 在 `aarch64-apple-darwin` 与 `x86_64-apple-darwin` 下通过 |
| macOS（运行时） | **未验证**：Mach-O 无法在 Linux 执行，Wine 也不支持；`osascript` 提权、`launchctl setenv`、签名公证、GUI 均无证据 |
| macOS（hook 相关） | 唯一可在 Linux 上验证的是 `stat -f %m` 语义，已用探测式写法消除 OS 判断 |
| `hook_generator.rs` | 空占位文件，实际 hook 生成在 `crates/cli/src/commands/mod.rs` |
| `platform/*.rs` | `SystemEnvRepository` 适配器（含 macOS）存在但主流程未使用（依赖状态文件 + hook） |

向用户汇报时，严格区分「编译通过」「测试通过（Wine）」「真机运行验证」。不要把 Wine 下的结果说成 Windows 真机验证，也不要把交叉 `cargo check` 说成 macOS 验证。

---

## 8. 构建流水线（CI/CD）

`.github/workflows/ci.yml` 定义 5 个 job：`test` → `lint` → `build-p0` / `build-p1`（各自矩阵）→ `release`（仅 `v*` 标签）。P0 与 P1 拆成两个 job，`release` 只要求 P0 成功。

### 构建优先级（改动矩阵时必须遵守）

| 优先级 | 目标 | Runner | 主要产物 | 失败影响 |
|---|---|---|---|---|
| **P0** | windows x86_64 | `windows-latest` | NSIS 安装包（MSI 也支持） | **阻塞 release** |
| **P0** | linux x86_64 | `ubuntu-latest` | **deb**（`--bundles deb`） | **阻塞 release** |
| **P0** | linux aarch64 | `ubuntu-24.04-arm` | **deb**（原生 ARM64） | **阻塞 release** |
| P1 | macos aarch64 | `macos-latest` | dmg / app.tar.gz | 不阻塞（`continue-on-error`） |
| P1 | macos x86_64 | `macos-15-intel` | dmg / app.tar.gz | 不阻塞 |
| P1 | windows aarch64 | `windows-latest` | NSIS（`--bundles nsis`，WiX 不支持 ARM64） | 不阻塞 |

> **Runner 标签易错点**（曾导致 P0 整批 cancelled）：
> - Linux ARM64 的正确标签是 **`ubuntu-24.04-arm`**，不是 `ubuntu-24.04-arm64`；写错会永远排队直到被取消。
> - `macos-13` 已于 2025-12-04 退役，Intel 构建改用 **`macos-15-intel`**。
> - 上述 arm 标签仅在**公开仓库**免费可用。

约定：

- P0/P1 拆成两个独立 job（`build-p0`、`build-p1`），各自一个矩阵；P1 job 设 `continue-on-error: true`。
- **新增/调整矩阵时不要删掉 P0 项**；若某目标工具链损坏，将其降到 P1 保留覆盖面，而不是移除。
- **绝不要给矩阵 job 设置 job 级 `concurrency`**：GitHub 同一 concurrency group 只允许 1 个 running + 1 个 pending，6 个矩阵实例共享 group 会让其中 4 个直接 `cancelled`（P0 也跑不完）。取消策略统一由 workflow 级 `concurrency` 控制。
- workflow 级 `concurrency.cancel-in-progress: ${{ !startsWith(github.ref, 'refs/tags/') }}`：PR/分支 push 取消旧 run（快速反馈），**tag 构建永不取消**。
- 需要按平台裁剪产物时用 job 级 `bundle_flags`（`--bundles deb` / `--bundles nsis`），不要在 `tauri.conf.json` 里写死 targets 数组。
- **Tauri npm 包与 Rust crate 的 major.minor 必须一致**：`@tauri-apps/api`、`@tauri-apps/cli` 与 `src-tauri/Cargo.lock` 的 `tauri` 版本要对齐，否则 `tauri build` 直接报 `Found version mismatched Tauri packages` 并退出 1。
- 产物命名：`installer-<platform>-<arch>`、`cli-<platform>-<arch>`；CLI 另打 `tar.gz`（Unix）/ `zip`（Windows）。
- `release` job 依赖 `test`/`lint`/`build-p0`/`build-p1` 全部结束，但 `if` 只校验 P0 成功；P1 失败只标黄，不影响发布。
- CI 支持 `workflow_dispatch` 手动触发：打 tag 前可先手动跑一遍验证矩阵。

### 本地验证 CI 与打包

```bash
cargo test --workspace
cargo fmt --all -- --check
cargo clippy --workspace -- -D warnings
npx tsc --noEmit
# 本地打包（示例，Windows）：
#   cargo build --release -p envshelf-cli --target x86_64-pc-windows-msvc
#   npx tauri build --target x86_64-pc-windows-msvc
```

> `cargo test --workspace` 不编译 `src-tauri`（workspace 中 `exclude`）。GUI 改动必须 `cd src-tauri && cargo build`。

---

## 9. 文档维护

改动代码后同步更新对应文档：

| 触发 | 更新 |
|---|---|
| 新增用户可见能力 | `README.md`、`docs/USER_GUIDE.md` |
| 命令/参数/配置格式变更 | `docs/USER_GUIDE.md` |
| 分层、模型、核心流程变更 | `docs/ARCHITECTURE.md` |
| 构建/测试流程变更 | `docs/DEVELOPMENT.md` |
| workflow 变更 | `docs/githubAction.md` + 本文件 §8（构建优先级） |
| 项目事实或约束变更 | 本文件 |

---

## 10. 环境注意事项（本工作区）

- 这是 git worktree，所有命令在 worktree 根目录执行，**不要 `cd` 到主仓库根**。
- git stash 栈与其他 worktree 共享，禁止裸 `git stash` / `git stash pop`；需要暂存时用 WIP 提交或 `git stash push -u -m "<唯一标签>"`。
- 本地开发务必用 `--config-dir` 指向临时目录，避免污染 `~/.envshelf` 与真实的 `/etc/hosts`。
- 测试 `/etc/hosts` 相关功能后，务必从备份还原。
