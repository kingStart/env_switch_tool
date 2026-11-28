# 贡献指南

感谢参与 EnvTools。本文说明代码贡献、评审与合并的完整流程。

---

## 1. 行为准则

- 讨论聚焦技术与事实，不针对个人。
- 提交前确认你有权贡献该代码；本项目采用 MIT 协议（见 `LICENSE`）。
- 不要提交密钥、私有域名、个人 token。配置示例请使用 `example.com` / `localhost`。

---

## 2. 开始之前

| 场景 | 建议先做 |
|---|---|
| 修 Bug | 先搜 Issues 确认未被认领；无则开 Issue 描述复现步骤、平台、shell 版本 |
| 加功能 | 先开 Issue 或 Discussion 对齐设计，避免大改动被拒 |
| 改文档 | 可直接提 PR |
| 改 CI | 可直接提 PR，说明动机与影响面 |

**破坏性变更**（配置格式、CLI 参数、shell hook 协议）必须先在 Issue 中讨论，并在 PR 中提供迁移方案。

---

## 3. 开发流程

```bash
# 1. Fork 并克隆
git clone git@github.com:<you>/env_switch_tool.git
cd env_switch_tool

# 2. 从 main 建分支（命名见 §4）
git checkout -b feat/1234-env-duplicate

# 3. 开发（TDD：先写失败测试）
cargo test --workspace

# 4. 本地自检
cargo fmt --all
cargo clippy --workspace -- -D warnings
cargo test --workspace
npx tsc --noEmit          # 动过前端时

# 5. 提交（信息格式受钩子校验，见 §5）
git commit -m "feat(#1234): 新增环境复制"

# 6. 推送并发起 PR
git push origin feat/1234-env-duplicate
```

---

## 4. 分支命名

| 类型 | 格式 | 示例 |
|---|---|---|
| 功能 | `feat/<issue>-<slug>` | `feat/1234-env-duplicate` |
| 缺陷 | `fix/<issue>-<slug>` | `fix/1250-path-restore` |
| 文档 | `docs/<slug>` | `docs/rewrite-readme` |
| 重构 | `refactor/<slug>` | `refactor/split-policy` |

---

## 5. 提交信息

格式：`<类型>(<信息位>): <描述>`，由 `commit-msg` 钩子校验。

| 类型 | 信息位 | 说明 |
|---|---|---|
| `feat` | 必填 `#<数字>` | ONES 需求 ID；无 ID 时先建 Issue 取其编号 |
| `fix` | 必填，`#<数字>` / `st` / `ac` | `st` 自测问题、`ac` 验收问题、`#` 缺陷单 |
| `perf` `chore` `test` `refactor` `build` `style` `docs` | 可选模块名 | 不能使用 `#` / `st` / `ac` |

约束：

- 描述用中文，动词开头，不复述 diff。
- 一个提交只做一件事；格式化与逻辑改动分开提交。
- 正文说明**为什么**改，而不是改了什么（diff 已经说明）。

---

## 6. PR 要求

PR 模板（`.github/pull_request_template.md`）必须完整填写。合并前需满足：

### 6.1 必须

- [ ] CI 全绿：`test`（3 平台）、`lint`（fmt + clippy）、`build`
- [ ] 新行为有对应测试；Bug 修复附带回归测试
- [ ] 用户可见变更同步更新 `README.md` / `docs/USER_GUIDE.md`
- [ ] 结构或流程变更同步更新 `docs/ARCHITECTURE.md` / `docs/DEVELOPMENT.md`
- [ ] 提权、hosts 写入、shell hook 相关改动：说明**在哪些平台、哪些 shell 上真机验证过**
- [ ] 无新增 `#[allow(...)]`；确需使用时在 PR 中说明理由

### 6.2 评审关注点

评审者会重点检查：

1. **依赖方向** —— 是否出现 domain 依赖框架、内层反向依赖外层
2. **shell 集成不变量** —— 原始值可还原、fish 无字符串插值、zsh 分词与 `eval` 间接取值
3. **hosts 安全** —— 是否只替换标记块、是否可能破坏用户手写条目
4. **i18n** —— 是否硬编码用户可见文案
5. **错误处理** —— 是否用结构化错误而非字符串拼接
6. **测试有效性** —— 测试是否真的能失败（避免永真断言）

### 6.3 自动化检查

| Workflow | 触发 | 作用 |
|---|---|---|
| `ci.yml` | PR / `v*` tag | 三平台测试、fmt、clippy、构建产物 |
| `pr-review.yml` | PR 打开/同步 | Clippy 行内评论、体量标签 |
| `security-audit.yml` | 依赖变更 / 每周一 | `cargo-audit` 漏洞扫描 |
| `stale.yml` | 每周日 | 关闭长期无响应 Issue/PR |

---

## 7. 评审与合并

- 至少 1 名维护者批准。
- 使用 **Squash merge**，squash 后的标题必须符合 §5 的格式。
- 合并后删除分支。
- 不要自行合并自己的 PR（维护者除外）。

---

## 8. 发布

维护者负责：确认 `main` 绿 → 打 `v*` tag → 推送触发 release。版本号三处需一致（`Cargo.toml`、`package.json`、`src-tauri/tauri.conf.json`）。

---

## 9. 常见退回原因

| 现象 | 原因 |
|---|---|
| CI 挂在 clippy | 本地未跑 `cargo clippy -- -D warnings` |
| 提交被拒 | 提交信息不符合 §5 |
| 功能被要求补测试 | 新增分支逻辑无覆盖 |
| shell 改动被要求真机证据 | 仅单元测试，未在真实 bash/zsh/fish 验证 |
| GUI 改动被要求截图 | 布局变更未附前后对比 |
