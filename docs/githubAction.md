# CI/CD 流水线

本项目使用四个 GitHub Actions workflow 覆盖持续集成、PR 审查、安全审计与仓库维护。所有流水线定义在 `.github/workflows/`。

---

## 1. 流水线总览

```
PR 打开/更新
  ├── CI          → fmt · clippy · 三平台测试 · 构建验证
  └── PR Review   → Clippy 行内评论 · 格式建议 · 体量标签

main 分支代码变更（改依赖时）
  └── Security    → cargo-audit 漏洞扫描

定时任务
  ├── Security    → 每周一 08:00 UTC 扫描依赖漏洞
  ├── Dependabot  → 每周一检测 Cargo / npm / Actions 依赖更新
  └── Stale       → 每周日清理长期无响应的 Issue/PR

推送 v* 标签
  └── CI          → 6 目标并行构建（P0 三个必成，P1 三个可选）→ 打包 → 生成校验和 → 创建 Release
```

---

## 2. `ci.yml` — 主流水线

**触发**

| 事件 | 条件 |
|---|---|
| `pull_request` | 目标分支为 `main` |
| `push` | 仅 `v*` 标签（普通 push 不触发，用于发布） |

**并发**：同 workflow + 同 ref 只保留最新一次运行，旧的自动取消。

### 2.1 Job 依赖图

```
test ──┐
       ├──→ build ──→ release
lint ──┘
```

### 2.2 `test`

矩阵：`ubuntu-latest` / `macos-latest` / `windows-latest`，`fail-fast: false`（一个平台失败不影响其他）。

执行：`cargo test --workspace`（103 个测试）。

> `src-tauri` 在 workspace 中被 `exclude`，因此不在此处编译。

### 2.3 `lint`

单跑 `ubuntu-latest`：

```bash
cargo fmt --all -- --check
cargo clippy --workspace -- -D warnings
```

任何警告视为失败。

### 2.4 `build`

矩阵覆盖 6 个目标，按优先级分两档（见 `AGENTS.md` §构建流水线）：

| 优先级 | platform | arch | runner | rust_target | 主要产物 |
|---|---|---|---|---|---|
| **P0** | windows | x86_64 | windows-latest | `x86_64-pc-windows-msvc` | NSIS 安装包 |
| **P0** | linux | x86_64 | ubuntu-latest | `x86_64-unknown-linux-gnu` | **deb** |
| **P0** | linux | aarch64 | ubuntu-24.04-arm64 | `aarch64-unknown-linux-gnu` | **deb**（原生 ARM64 runner） |
| P1 | macos | aarch64 | macos-latest | `aarch64-apple-darwin` | dmg / app.tar.gz |
| P1 | macos | x86_64 | macos-13 | `x86_64-apple-darwin` | dmg / app.tar.gz |
| P1 | windows | aarch64 | windows-latest | `aarch64-pc-windows-msvc` | NSIS 安装包 |

- **P0 失败即阻塞 release**（`needs: [build]` 会等待全部矩阵项，P0 的失败使 build job 失败）。
- **P1 设 `continue-on-error: ${{ matrix.optional == true }}`**，失败只标黄不阻塞发布，artifact 仍可上传。
- Tauri `bundle.targets` 为 `"all"`，按平台自动出包：Windows→NSIS，Linux→deb/AppImage，macOS→dmg。
- 若某平台工具链损坏（如 tauri-build 的 build.rs 资源问题），优先降级该目标到 P1，而不是删掉矩阵项，保留构建覆盖面。

步骤：

1. 安装 Rust 与系统依赖（Linux 装 GTK/WebKit）
2. 安装 Node.js 并 `npm ci`
3. 构建 CLI
4. 将 CLI 复制为 Tauri sidecar（`src-tauri/binaries/envshelf-<target>`）
5. `tauri build` 生成安装包
6. 打包 CLI 为 `tar.gz`（Unix）/ `zip`（Windows）
7. 上传两类 artifact：`installer-<platform>-<arch>`、`cli-<platform>-<arch>`

### 2.5 `release`

依赖 `build` 全部成功，仅在推送 `v*` 标签时实际产出：

1. 下载全部 artifact
2. 生成 `sha256sums.txt`
3. 用 `softprops/action-gh-release` 创建 GitHub Release 并附上安装包与 CLI 产物

---

## 3. `pr-review.yml` — PR 自动审查

**触发**：PR `opened` / `synchronize` / `reopened`。

| Job | 工具 | 作用 |
|---|---|---|
| `clippy-review` | `giraffate/clippy-action` | 把 Clippy 警告以行内评论贴到 diff 对应行 |
| `fmt-review` | `reviewdog/action-suggester` | 把 rustfmt 修正作为可一键应用的代码建议 |
| `size-label` | `CodelyTV/pr-size-labeler` | 按改动行数打 XS / S / M / L / XL 标签 |

审查者会先看体量标签决定评审深度；行内评论可直接在 PR 页面处理。

---

## 4. `security-audit.yml` — 依赖安全

**触发**

- `main` 分支上 `**/Cargo.toml` 或 `**/Cargo.lock` 变更
- 每周一 08:00 UTC 定时

工具：`rustsec/audit-check`。发现已知漏洞（RUSTSEC 公告）时自动创建 Issue。

---

## 5. `dependabot.yml` — 依赖更新

| 生态 | 目录 | 频率 | 开放 PR 上限 | 策略 |
|---|---|---|---|---|
| Cargo | `/` | 每周一 | 5 | minor + patch 合并为一个 PR |
| npm | `/` | 每周一 | 3 | 按 dependabot 默认 |

Dependabot 自动发起 PR，等待人工审核合入，不会自动合并。

---

## 6. `stale.yml` — 过期清理

**触发**：每周日 00:00 UTC。

| 类型 | 无活动天数 | 关闭前宽限 | 豁免标签 |
|---|---|---|---|
| Issue | 60 | 14 | `pinned`、`in-progress` |
| PR | 30 | 14 | `pinned`、`in-progress` |

被标记 `stale` 后收到提醒；回复或移除标签会重置计时。

---

## 7. 发布流程

```bash
# 1. 确保 main 绿
git checkout main && git pull

# 2. 同步三处版本号（必须一致）
#    Cargo.toml [workspace.package].version
#    package.json version
#    src-tauri/tauri.conf.json version

# 3. 打标签并推送
git tag v0.2.0
git push origin v0.2.0
```

推送后 `ci.yml` 自动执行：测试 → lint → 6 目标构建 → 创建 Release。

### 产物清单

```
installer-linux-x86_64            # .deb / .AppImage / .rpm
installer-linux-aarch64
installer-macos-x86_64            # .dmg
installer-macos-aarch64
installer-windows-x86_64          # .msi / .exe
installer-windows-aarch64
cli-linux-x86_64.tar.gz
cli-linux-aarch64.tar.gz
cli-macos-x86_64.tar.gz
cli-macos-aarch64.tar.gz
cli-windows-x86_64.zip
cli-windows-aarch64.zip
sha256sums.txt
```

---

## 8. 本地复现 CI 检查

```bash
cargo fmt --all -- --check
cargo clippy --workspace -- -D warnings
cargo test --workspace
npx tsc --noEmit && npm run build     # 前端
cd src-tauri && cargo build           # GUI 后端
```

CI 与本地唯一的差异是平台矩阵；Linux 上的通过不代表 Windows / macOS 通过。
