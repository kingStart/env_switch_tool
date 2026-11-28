# EnvTools

跨平台环境管理工具：一个环境同时包含环境变量与 Hosts 域名映射，配合场景（Profile）一键切换。支持 CLI / GUI 双模式，已打开终端实时生效。

## 特性

- **环境管理**: 一个环境同时承载环境变量和域名映射，一键启用/禁用
- **环境变量**: 按环境管理变量（Java/Node/Go/Production...），支持 PATH 合并
- **Hosts 域名映射**: 管理本地域名解析，随环境启用/禁用，自动写入系统 hosts 文件
- **快速复制**: 一键复制环境（含全部变量与映射），副本默认不启用
- **Profile 场景**: 将多个环境绑定为场景（如"全栈开发"），一键激活整套配置
- **实时生效**: 修改后所有已打开终端自动获取新环境变量，无需重启
- **跨平台**: Windows / Linux / macOS，支持 bash / zsh / fish / PowerShell
- **PATH 智能合并**: 支持 prepend / append / override 三种模式
- **优先级冲突解决**: 多环境同时启用时，高优先级值胜出
- **导入/导出**: JSON 格式，团队共享配置
- **GUI + 系统托盘**: 图形化管理，托盘快速切换
- **零配置**: `envtools init` 自动检测 shell 并注入 hook
- **安全提权**: Hosts 文件操作按需弹出 UAC/sudo 提权

## 快速开始

```bash
# 编译安装
cargo install --path crates/cli

# 初始化（自动注入 shell hook）
envtools init

# 创建环境并添加变量
envtools group create java -d "Java 17" -p 10
envtools set java JAVA_HOME=/usr/lib/jvm/java-17 +PATH=/usr/lib/jvm/java-17/bin

# 启用（所有终端立即生效）
envtools enable java

# 同一个环境里同时添加环境变量和域名映射
envtools hosts add java 127.0.0.1 api.local
envtools hosts add java 127.0.0.1 db.local
envtools enable java
envtools hosts sync  # 需要管理员权限

# 快速复制一个环境（副本默认未启用）
envtools group duplicate java java-staging

# 创建场景（Profile）
envtools profile create fullstack-dev -g java
envtools profile activate fullstack-dev  # 一键启用所有关联环境
```

## 架构

DDD 分层设计 + TDD 驱动开发，详见 [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)。

## 文档

- [架构设计](docs/ARCHITECTURE.md)
- [用户指南](docs/USER_GUIDE.md)
- [Hosts & Profile 功能说明](docs/HOSTS_PROFILE.md)

## 开发

```bash
# 运行测试
cargo test --workspace

# 构建 CLI
cargo build --release -p envtools-cli

# 构建 GUI (需要 Node.js)
npm install
npm run build
cd src-tauri && cargo build --release
```

## License

MIT
