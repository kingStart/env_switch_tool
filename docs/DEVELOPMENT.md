# 开发与二次开发手册

面向需要修改 EnvTools 源码的开发者。阅读顺序建议：本文 → [架构设计](ARCHITECTURE.md) → 目标层的源码。

---

## 1. 环境准备

### 1.1 必需工具链

| 工具 | 最低版本 | 说明 |
|---|---|---|
| Rust | 1.75（stable） | 通过 `rustup` 安装；`cargo fmt` / `cargo clippy` 由 CI 强制 |
| Node.js | 20 LTS | 仅 GUI 需要；CLI 开发可跳过 |
| Git | 任意 | 提交信息受 commit-msg 钩子校验，见 [§7](#7-提交规范) |

### 1.2 Linux 构建 GUI 的系统依赖

Tauri v2 在 Linux 上需要 GTK3 / WebKit2GTK 4.1 的开发包：

```bash
sudo apt install -y \
  libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev \
  libayatana-appindicator3-dev librsvg2-dev \
  build-essential pkg-config
```

macOS 需要 Xcode Command Line Tools；Windows 需要 Visual Studio Build Tools（MSVC）与 WebView2 Runtime。

### 1.3 安装依赖并自检

```bash
npm install                 # 仅 GUI 需要
cargo test --workspace      # 应全部通过
cargo fmt --all -- --check  # 应无输出
cargo clippy --workspace -- -D warnings
npx tsc --noEmit            # 仅 GUI 需要
```

---

## 2. 仓库结构

```
env_switch_tool/
├── Cargo.toml                # Rust workspace 根（不含 src-tauri）
├── crates/
│   ├── domain/               # 纯逻辑，零框架依赖
│   ├── application/          # 用例编排 + Port/DTO
│   ├── infrastructure/       # Port 实现：TOML、shell 写入、hosts 文件、提权
│   └── cli/                  # clap 入口 + 命令实现 + shell hook 生成
├── src-tauri/                # GUI 后端（独立 cargo 项目，workspace 中 exclude）
│   ├── src/commands.rs       # 20 个 #[tauri::command]
│   ├── src/tray.rs           # 系统托盘
│   ├── binaries/             # CLI sidecar（gitignore，由 CI 构建）
│   └── tauri.conf.json
├── src/                      # React 19 前端（Vite root）
│   ├── App.tsx               # 全局状态与布局
│   ├── components/           # 6 个组件
│   ├── i18n/index.ts         # en/zh 文案表
│   └── hooks/useTheme.ts
├── docs/                     # 文档（见 §8）
└── .github/workflows/        # CI、PR 审查、安全审计、Stale
```

**注意**：`src-tauri` 是独立的 cargo 项目，`cargo test --workspace` **不会**编译它。GUI 需要单独 `cd src-tauri && cargo build`。

---

## 3. 分层与依赖规则

依赖只能单向：`domain ← application ← infrastructure ← cli / src-tauri`

| 层 | crate | 允许依赖 | 禁止 |
|---|---|---|---|
| Domain | `envtools-domain` | 仅 `thiserror`、`chrono` 等纯逻辑库 | serde / clap / tokio / 任何 I/O |
| Application | `envtools-application` | domain | 具体 I/O 实现 |
| Infrastructure | `envtools-infrastructure` | domain、application | 反向依赖 application 的具体用例 |
| Interface | `envtools-cli`、`src-tauri` | 全部 | 被任何内层依赖 |

新增代码前自查：

- [ ] 新类型放在了正确的层？
- [ ] trait 定义在内层、实现在 infrastructure？
- [ ] Domain 层没有引入框架 crate？
- [ ] 没有跨层反向引用？

详细规则见 `.cursor/rules/ddd-architecture.mdc`。

---

## 4. 常见改动路径

### 4.1 新增一个 Domain 概念（值对象 / 聚合行为）

1. **先写失败测试**：`crates/domain/tests/<概念>_test.rs`。
2. 在 `crates/domain/src/model/` 新增文件，并在 `model/mod.rs` 导出。
3. 若涉及持久化，同步修改 `crates/infrastructure/src/persistence/toml_repository.rs` 的序列化结构。
4. 运行 `cargo test -p envtools-domain`。

### 4.2 新增一个 CLI 子命令

1. 在 `crates/cli/src/main.rs` 的 clap 定义中添加变体。
2. 在 `crates/cli/src/commands/mod.rs` 实现函数（保持薄：只做参数转换 + 调用 Use Case）。
3. 若需要新的业务编排，先在 `crates/application/src/use_case/` 建用例并写测试。
4. 在 `crates/cli/tests/cli_test.rs` 加端到端测试（`assert_cmd`）。
5. 更新 `README.md` 与 `docs/USER_GUIDE.md`。

### 4.3 新增一个 GUI 功能

完整链路（四处都要改，缺一处功能就不通）：

```
React 组件 (src/components/)
  → invoke("cmd_name", args)            // @tauri-apps/api/core
  → #[tauri::command] (src-tauri/src/commands.rs)
  → 注册到 invoke_handler (src-tauri/src/lib.rs)
  → Use Case (crates/application/)
```

前端约定：

- 所有用户可见文案放 `src/i18n/index.ts`，通过 `useI18n()` 的 `t()` 渲染，**禁止硬编码**。
- 组件用 `memo` 包裹；列表项用 `group` 类名做悬停操作按钮。
- 深色模式：使用 `dark:` 前缀，**只能使用 Tailwind 默认色阶**（`gray-750` 这类自定义值不会生成类）。

### 4.4 修改 shell 集成行为

shell 集成分两处，改其一必须同步另一处：

| 位置 | 内容 |
|---|---|
| `crates/cli/src/commands/mod.rs` | `generate_bash_hook` / `generate_fish_hook` / `generate_powershell_hook` |
| `crates/infrastructure/src/shell/state_writer.rs` | 状态文件 `active.env` / `active.fish` / `active.ps1` 的写出格式 |

**这是最容易出问题的区域**，务必阅读 [架构文档的 shell 集成章节](ARCHITECTURE.md#5-shell-集成) 并遵守以下不变量：

- **原始值必须可还原**：hook 在首次托管某键时保存 `__ENVTOOLS_ORIG_<KEY>`，每轮先还原再应用。否则禁用环境会把 `PATH` 变成空串。
- **值必须转义，占位符必须保留**：这两件事互相冲突，是本节最容易写错的地方。
  - 普通值里的 `$`、`` ` ``、`"`、`\`（bash）、`'`（fish/pwsh）必须转义或改用单引号，否则用户值里的 `$(...)` 会在 source 时**被执行**。
  - 但 `+PATH=` 这类组合键产生的 `${PATH}` **是占位符，必须保持可展开**，因为 hook 在此之前刚把 `PATH` 还原成正确值。把它转义掉会让 `PATH` 变成字面量 `"${PATH}"`。
  - 正确做法：写出器按 `compositions` 分支——组合键走分段拼接（段用引号包裹，占位符不加引号），普通键整体转义。参见 `write_bash` / `write_powershell` 中的 `uses_existing` 分支。
- **fish 不能用字符串插值**：`set -gx PATH "/x:${PATH}"` 是语法错误。必须写 `set -gx PATH '/x' $PATH`。
- **zsh 不分词**：`for k in $list` 在 zsh 只迭代一次，需 `setopt localoptions shwordsplit`；`${VAR_$x}` 会 bad substitution，用 `eval` 间接取值。
- **`stat` 探测而非判定 OS**：GNU stat 在 Linux 与装过 coreutils 的 macOS 上都用 `-c`，BSD stat 用 `-f`。按 `$OSTYPE` 选择会在 macOS + coreutils 上恒得 0（实测复现）。
- **三处 pwsh 解析必须同格式**：状态写出器产生 `# __ENVTOOLS_INCOMING_KEYS A,B`（注释前缀 + 逗号分隔）。`crates/cli/src/commands/mod.rs` 的 hook 与 `src-tauri/src/lib.rs` 注入的 hook 都必须按这个格式解析——曾出现 CLI 侧漏掉 `# ` 前缀且用空格分割，导致键跟踪完全失效。
- **状态文件首行标记**：`__ENVTOOLS_MANAGED_KEYS`（bash）/ `# __ENVTOOLS_INCOMING_KEYS`（fish、pwsh）是 hook 判断「这一轮要托管哪些键」的唯一依据。注意 bash 的标记行本身会出现在 `managed_keys` 里，转义它无副作用。

`crates/infrastructure/tests/state_writer_test.rs` 中有三条守护测试：
`bash_writer_escapes_command_substitution_and_quotes`、
`bash_writer_expands_placeholder_only_for_composed_keys`、
`powershell_writer_never_expands_variables_in_values`。改动写出逻辑时它们必须保持绿色。

### 4.5 修改 hosts 同步

- 标记块常量在 `crates/infrastructure/src/hosts/writer.rs`：`# >>> envtools managed >>>` / `# <<< envtools managed <<<`。
- **不得破坏用户手写条目**：写入时只替换标记块内内容，标记块外原样保留。
- 禁用全部环境后 sync 应清空标记块，而不是删除整段内容。

---

## 5. 测试

### 5.1 分层策略

| 层 | 位置 | 方式 | 当前数量 |
|---|---|---|---|
| Domain | `crates/domain/tests/*_test.rs` | 直接测领域逻辑，**禁止 mock** | 50 |
| Application | `crates/application/src/tests.rs` | 内存 mock Repository / Writer | 14 |
| Infrastructure | `crates/infrastructure/tests/*_test.rs` | `tempfile` 临时目录真实读写 | 19 |
| CLI 端到端 | `crates/cli/tests/cli_test.rs` | `assert_cmd` 起真实进程 | 14 |
| **合计** | | | **103** |

### 5.2 命令

```bash
cargo test --workspace                      # 全量
cargo test -p envtools-domain               # 单层
cargo test -p envtools-domain test_xxx      # 单测
```

### 5.3 真机验证（不能只靠单元测试的部分）

以下行为**单元测试无法覆盖**，改动后必须在真实 shell 里验证：

- shell hook 在 bash / zsh / fish 中的实际生效与还原
- `PATH` 类变量在启用、禁用、重复同步后的完整性
- `hosts sync` 写入真实 `/etc/hosts` 后的解析结果（`getent hosts <name>`）

已知陷阱：状态文件用**秒级 mtime** 判断变更，同一秒内连续写入不会触发 hook。验证实时更新时，两次写入之间至少间隔 1 秒。

### 5.4 在没有 Windows 机器时验证 Windows 行为

Linux 上可以做三层验证，能力由弱到强：

**第一层：交叉编译**（只证明能编过）

```bash
sudo apt install -y gcc-mingw-w64-x86-64
rustup target add x86_64-pc-windows-gnu
CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc \
  cargo build --workspace --target x86_64-pc-windows-gnu
```

**第二层：跑全部测试**（能证明逻辑正确）

```bash
sudo apt install -y --no-install-recommends wine64

mkdir -p .cargo
cat > .cargo/config.toml <<'TOML'
[target.x86_64-pc-windows-gnu]
linker = "x86_64-w64-mingw32-gcc"
runner = "wine64"
TOML

WINEPREFIX=/tmp/wine-envtools WINEDEBUG=-all \
  cargo test --workspace --target x86_64-pc-windows-gnu
```

> `.cargo/config.toml` 已在 `.gitignore` 中：它把 `wine64` 设成 runner，在真正的 Windows
> 机器上会导致测试无法运行。这是**仅限本机**的配置，不要提交。

**第三层：运行产物并检查生成的文件**

```bash
W=target/x86_64-pc-windows-gnu/debug/envtools.exe
WINEPREFIX=/tmp/wine-envtools WINEDEBUG=-all wine64 $W \
  --config-dir 'Z:\tmp\wincli' group create demo
WINEPREFIX=/tmp/wine-envtools WINEDEBUG=-all wine64 $W \
  --config-dir 'Z:\tmp\wincli' set demo +PATH=/opt/x
WINEPREFIX=/tmp/wine-envtools WINEDEBUG=-all wine64 $W \
  --config-dir 'Z:\tmp\wincli' enable demo
cat /tmp/wincli/active.ps1      # 检查生成内容
```

**三层都验证不了的**：PowerShell 解释器对生成脚本的运行时求值（Wine 没有 PowerShell）、
注册表写入的 `write_system_env` 广播、UAC 提权弹窗、Tauri GUI 在 Windows 下的渲染。

### 5.5 macOS 验证的边界

macOS **不能**照搬 Linux 的验证方式，也不能用 Wine。分级如下：

| 手段 | 可行性 | 覆盖 |
|---|---|---|
| 交叉 `cargo check --target {aarch64,x86_64}-apple-darwin` | ✅ 无需 Apple SDK | 编译正确性、`cfg(target_os = "macos")` 分支语法 |
| 在 Linux 上跑测试 | ❌ | 产物是 Mach-O，Linux 无法执行（Wine 也不支持） |
| 真实 macOS | 只能真机 / CI `macos-latest` | 全部 |

实际做法：

```bash
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo check --workspace --target aarch64-apple-darwin --tests
cargo check --workspace --target x86_64-apple-darwin --tests
```

能验证的只有编译。macOS 专属代码只有三处，审查时逐一看：

| 位置 | 内容 | 风险 |
|---|---|---|
| `crates/infrastructure/src/hosts/elevation.rs` | `osascript ... with administrator privileges` | 引号/反斜杠转义（当前路径含空格会失效） |
| `crates/infrastructure/src/platform/macos.rs` | `launchctl setenv` + `~/.envtools_profile` | **主流程未调用**，属于未使用的适配器 |
| bash/fish hook 的 `stat` | BSD 用 `-f`，GNU 用 `-c` | 见下方不变量 |

**`stat` 不能按操作系统选择。** 早期实现用 `$OSTYPE == linux-gnu*` 判断，在「macOS 装了
coreutils」的机器上会选错分支并恒返回 0，实时刷新静默失效（已实测复现）。现在统一为
探测式：

```bash
mtime=$(stat -c %Y "$f" 2>/dev/null || stat -f %m "$f" 2>/dev/null || echo 0)
```

**macOS 上仍无法验证的**：`osascript` 提权的真实弹窗、`launchctl setenv` 对 GUI 进程的效果、
Tauri 应用在 macOS 的签名与公证、Apple Silicon 上的实际运行。

---

## 6. 本地运行

### 6.1 CLI

```bash
cargo build -p envtools-cli
./target/debug/envtools --config-dir /tmp/envtools-dev group create demo
./target/debug/envtools --config-dir /tmp/envtools-dev group list
```

用 `--config-dir` 隔离，避免污染 `~/.envtools`。

### 6.2 GUI

GUI 的 dev 构建通过 `devUrl` 加载 Vite 服务，因此**必须先起前端**：

```bash
# 终端 1
npm run dev

# 终端 2：sidecar 缺失会导致构建失败
cp target/debug/envtools src-tauri/binaries/envtools-x86_64-unknown-linux-gnu
cd src-tauri && cargo build
./target/debug/envtools-gui
```

`src-tauri/binaries/envtools-*` 在 `.gitignore` 中，由 CI 生成；本地开发需手动复制，否则报 `resource path ... doesn't exist`。

WSL / 容器内没有显示器时可用虚拟屏：

```bash
Xvfb :99 -screen 0 1280x800x24 &
DISPLAY=:99 GDK_BACKEND=x11 WEBKIT_DISABLE_COMPOSITING_MODE=1 ./src-tauri/target/debug/envtools-gui
```

---

## 7. 提交规范

提交信息由 `commit-msg` 钩子强制校验，格式 `<类型>(<信息位>): <描述>`：

| 类型 | 信息位要求 | 示例 |
|---|---|---|
| `feat` | 必填 `#<数字>`（ONES 需求 ID） | `feat(#1234): 新增环境复制` |
| `fix` | 必填，`#<数字>` / `st` / `ac` | `fix(st): 修正深色模式色阶` |
| `perf` `chore` `test` `refactor` `build` `style` `docs` | 可选模块标识（小写开头） | `docs(readme): 重写快速开始` |

`Merge` / `Revert` 开头的信息跳过校验。

提交前本地自检：

```bash
cargo fmt --all
cargo clippy --workspace -- -D warnings
cargo test --workspace
```

---

## 8. 文档索引

| 文档 | 内容 | 何时更新 |
|---|---|---|
| [README.md](../README.md) | 项目定位、特性、快速开始 | 新增用户可见能力时 |
| [USER_GUIDE.md](USER_GUIDE.md) | 完整使用说明、CLI 参考 | 命令/参数/配置格式变更时 |
| [ARCHITECTURE.md](ARCHITECTURE.md) | 分层架构、领域模型、数据流 | 结构或核心流程变更时 |
| [HOSTS_PROFILE.md](HOSTS_PROFILE.md) | hosts 与 profile 专题 | 该功能行为变更时 |
| [DEVELOPMENT.md](DEVELOPMENT.md)（本文） | 二次开发手册 | 构建/测试/流程变更时 |
| [CONTRIBUTING.md](../CONTRIBUTING.md) | 贡献流程、PR 要求 | 协作流程变更时 |
| [githubAction.md](githubAction.md) | CI/CD 流水线说明 | workflow 变更时 |
| [AGENTS.md](../AGENTS.md) | AI 协作上下文 | 项目事实/约定变更时 |

---

## 9. 发布

1. 确保 `main` 上 CI 全绿（三平台测试 + fmt + clippy）。
2. 打 tag 并推送：`git tag v0.2.0 && git push origin v0.2.0`。
3. `ci.yml` 触发 release job：6 个目标并行构建 GUI 安装包与 CLI，生成 SHA256，创建 GitHub Release。

版本号在 `Cargo.toml` 的 `[workspace.package]`、`package.json`、`src-tauri/tauri.conf.json` 三处，需保持一致。
