# WizTree Diff

Windows x64 本地 WizTree CSV 快照对比工具。Rust 与 GPUI 在同一进程中完成比较和绘制，独立 EXE 无需安装 Node.js 或 WebView2。默认使用浅色界面，可切换深色或跟随系统。

## 使用

1. 直接运行 `wiztree-diff.exe`，或使用 Windows x64 安装包。分别选择或拖入之前、之后的 CSV，需要时点击中间的交换按钮。
2. 点击“开始比较”。遇到范围警告时，先核对两侧导出根，再确认继续。
3. 默认以“差异 / 大小”展示全局变化。点击图块或目录树中的行，在右侧查看原始字段、增减和统计。两份 CSV 合计达到 100 万条记录时，先显示目录树和统计，点击“展开占用图”才计算主图。

输入须为 UTF-8 WizTree 树形导出，包含完整路径和“文件名称、大小、分配”三列，大小使用原始字节。差异图按每条文件路径的绝对变化分配面积，分配值按路径保留。程序只读取所选 CSV，退出后清空比较数据。

## 开发

需要 Windows x64、Rust MSVC、Visual Studio C++、Windows SDK、Node.js 与 pnpm 12.8.1。打包另需 NSIS 3。

```sh
pnpm install --frozen-lockfile
pnpm dev
pnpm test
pnpm test:desktop
pnpm build
pnpm bundle:nsis
pnpm test:installer
```

EXE 位于 `src-tauri/target/release/`，安装包位于其 `bundle/nsis/` 子目录。推送与项目版本一致的 `vX.Y.Z` 标签后，GitHub Actions 会测试并发布 Windows x64 版本。详见[标签发布](docs/development.md#标签发布)。

[使用说明](docs/usage.md) · [数据口径](docs/data-model.md) · [构建、测试与性能](docs/development.md) · [协作约定](AGENTS.md) · [MIT 许可](LICENSE)
