# 项目协作约定

## 项目与布局

WizTree Diff 是 Windows 本地 WizTree CSV 对比应用，使用 GPUI 原生界面和 Rust 紧凑内存结构。保留原 Rust 工程目录名 `src-tauri/` 和其中的锁文件。

- `src-tauri/src/main.rs` 启动应用。`src-tauri/src/ui/` 包含工作区、导入、目录树、占用图、检查栏、格式化和桌面回归测试。
- `src-tauri/src/` 中的其余模块负责导入、存储、比较、统计、treemap 和任务生命周期。
- `src-tauri/tests/` 存放 Rust 集成测试。测试输入应自包含。
- `scripts/` 包含 NSIS 打包和安装测试。`docs/` 包含详细使用说明、数据契约和开发说明。README 只保留概述、使用及必要命令。

## 实现约束

- 先阅读相关代码，沿用现有结构。优先正确、简单、可维护的实现，不引入重复通路或兼容别名。
- CSV 只读，不访问导出路径所指向的原文件。导入保持流式并复用缓冲。Rust 可保存紧凑路径并集和侧值，不保存整份 CSV 或重复完整路径。界面按需读取分页和详情。
- 路径匹配、大小计算和聚合在 Rust。字节与增减用精确整数或十进制文本，MFT 保留任意长度十进制文本。浮点数仅用于布局、比例和命中等显示计算。
- 修改 `src-tauri/src/types.rs` 的共享类型时，同步更新调用方及相关测试。
- 分配值按文件路径保留，不按 MFT 去重。目录 aggregate 与文件路径汇总不得混用。具体规则见 `docs/data-model.md`。
- treemap 保持全局范围。差异按逐文件路径绝对变化独立布局，目录层级和选择高亮不能悄悄改变统计范围。只计算当前请求视图，不预生成三模式或全量持久化。
- 保持分页与有界缓存。异步响应必须防止旧比较或旧选择覆盖新状态。拖放、绘图和命中统一使用 GPUI 逻辑坐标。
- 不持久化比较数据，不恢复旧清单、数据库或 CSV。重启为空工作区，每次由用户手动选择并开始。失败或取消保留本进程上一份完整结果。
- 保持最小权限。系统图标仅查询文件类型，不向 Shell 传入 CSV 记录中的路径。

## 命令与验证

使用 pnpm，保留 `pnpm-lock.yaml` 和 `src-tauri/Cargo.lock`，不要引入另一套包管理锁文件。

```sh
pnpm install --frozen-lockfile
pnpm dev
pnpm build
pnpm test
cargo test --locked --manifest-path src-tauri/Cargo.toml
pnpm test:desktop
pnpm bundle:nsis
pnpm test:installer
```

运行覆盖改动路径的测试。交互改动需在真实桌面窗口验证，不能只以编译成功代替行为验证。测试关注行为、边界、精度、状态变化和错误，不固定无关文案、实现细节或 mock 转发。
