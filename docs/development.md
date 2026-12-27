# 构建、测试与运行时内存

## 原生入口

从 0.2.0 起，开发、桌面测试和发布都通过 `src-tauri/src/main.rs` 创建 GPUI 应用。`gpui_platform_windows` 使用 Direct3D 11 渲染。应用只有一个 Windows 桌面入口，已移除 React、Vite、Tauri 运行时及 WebView IPC。`src-tauri/` 是保留下来的 Rust 工程目录名。

GPUI 工作区直接调用 Rust 查询函数。后台任务以 `Arc<Comparison>` 共享已发布的只读比较，传递枚举、整数、分页结果及原始图像缓冲。导入进度通过 `Progress` 读取，任务结束时返回完整摘要、取消或错误。比较编号和布局请求编号用于拒绝迟到的结果。

## Windows x64 开发环境

需要 Rust MSVC 工具链、Visual Studio 的“使用 C++ 的桌面开发”工作负载、Windows SDK（含 `fxc.exe`）、Node.js 和 pnpm 12.8.1。仓库使用 GPUI 0.3.0 及其 Windows 平台实现。建议从项目根目录运行以下命令。

```sh
pnpm install --frozen-lockfile
pnpm dev
pnpm test
pnpm test:desktop
pnpm build
pnpm bundle:nsis
pnpm test:installer
```

- `pnpm dev` 和 `pnpm build` 分别调用 Cargo 的开发运行和 Release 构建。`pnpm test` 调用 `cargo test --manifest-path src-tauri/Cargo.toml --locked`。继续提交 `pnpm-lock.yaml` 和 `src-tauri/Cargo.lock`。pnpm 负责命令入口，应用运行时不启动 Node.js、浏览器或 WebView。
- `pnpm test:desktop` 需要有图形桌面的 Windows 会话。测试启动真实窗口，在临时目录创建自包含 CSV，向该窗口分发 GPUI 文件拖放、鼠标、键盘和触控板像素滚动事件，完成断言后退出。可选环境变量 `WIZTREE_TEST_SHOTS` 指向已有目录时会保存测试窗口截图。常规测试不启动图形界面。
- 桌面测试覆盖空启动、主题切换、交换快照、错误输入、范围确认与分页、图块和树联动、排序、折叠、深度、详情、统计、失败和取消。在 GPUI 窗口中切换 100%、125%、150%、200% 缩放系数来检查拖放命中。另用滚轮行增量和带有微小偏移的触控板像素增量验证横纵分离，检查导出根和扩展名双向翻页，以及按名称排序时切换指标后继续加载。实体触控板、跨屏拖放、系统选取框和标题栏行为可再手动检查。
- 打包需要 NSIS 3（含 MUI2 及简体中文资源）。可将 `MAKENSIS` 设为 `makensis.exe` 的完整路径。未指定时依次检查 PATH、Program Files、%LOCALAPPDATA% 下的 NSIS 目录及仓库内的 `.tools/NSIS/makensis.exe`。使用便携工具时保留 NSIS 的 Include、Contrib、Stubs 和 Plugins 等目录，工具目录不提交到 Git。打包时核对 Cargo 与 package.json 的版本和 EXE 架构，不会自动安装。
- `pnpm test:installer` 另编译一份测试安装包，用独立的用户注册表项和临时目录验证静默安装、覆盖安装、快捷方式、卸载和相邻文件保留。测试快捷方式写在测试目录中。
- 默认产物是 `src-tauri/target/release/wiztree-diff.exe` 与 `src-tauri/target/release/bundle/nsis/WizTree Diff_<版本>_x64-setup.exe`。MSVC 运行库按 `.cargo/config.toml` 静态链接。应用使用系统图形、字体与 Shell 组件。安装包为当前用户安装，默认路径为 `%LOCALAPPDATA%\WizTree Diff`，复用旧版的安装目录登记。构建脚本不进行代码签名。

## 代码结构

保留 `src-tauri/` 目录名和原位置的 Cargo 锁文件。`src-tauri/src/` 内的主要模块如下。

| 模块 | 职责 |
| --- | --- |
| `main.rs`、`ui/mod.rs`、`ui/layout.rs`、`ui/style.rs` | 原生窗口、工作区状态、面板、焦点与主题 |
| `ui/import.rs`、`runtime.rs` | 文件选择和拖放、导入任务、取消、结果发布与布局生命周期 |
| `import.rs`、`store.rs` | 流式解析、紧凑路径并集、实际父子关系、导出范围和聚合 |
| `diff.rs`、`file_categories.rs`、`file_extensions.rs` | 分页、排序、直接定位、精确详情及文件路径统计 |
| `ui/tree_model.rs`、`ui/tree.rs`、`ui/navigation.rs` | 树缓存、虚拟列表、面包屑和选择同步 |
| `global_treemap.rs`、`ui/map.rs` | 当前视图的布局、栅格化、空间索引、纹理、标签与高亮 |
| `ui/inspector.rs`、`system_icons.rs`、`ui/icons.rs` | 详情、分类、扩展名与有界的系统图标缓存 |
| `types.rs`、`ui/format.rs` | Rust 共享查询类型与精确数值格式化 |

`src-tauri/tests/` 使用自包含 Rust 集成测试。`ui/desktop_test.rs` 保存显式运行的窗口测试。`scripts/` 中的 Node.js 脚本只用于打包和安装验证。

## 生命周期和内存

程序启动时没有比较结果和已选路径，不读、不迁移、不清除旧版缓存。只解析用户本次选定的 CSV。导出记录中的原文件不参与读取。系统图标使用规范化扩展名和虚拟文件名查询，指定 `SHGFI_USEFILEATTRIBUTES`。图标缓存上限 512 项，最多同时请求 256 个键。

导入由后台任务执行。新构建与当前 `Arc<Comparison>` 分离。解析、匹配、校验和汇总成功后，在同一个短锁内判定取消和发布顺序。失败或已取消的任务丢弃新构建，保留旧比较与布局。大对象在锁外释放。构建时会同时容纳上一份结果和新数据，内存随输入规模、路径与冷字段增长。

目录树、导出根和扩展名每页最多 200 条，游标绑定到当前比较和实际排序位置。树使用虚拟列表，最多缓存 10,000 条记录。分支请求有独立序号，定位按真实排序位置合并，选择和排序变更会使旧定位失效。目录扩展名按侧和真实目录汇总，缓存统计、字符串及排序索引的总预算为 16 MiB，超出后按需重算。查询结果只在比较、选择、指标和页码仍有效时应用。

占用图独立于比较发布。每次只请求当前模式、指标和目录深度。两侧记录合计达到 1,000,000 时，初始不请求图表。布局与栅格化串行，后台任务设有取消点。Rust 保留完整的双精度几何和空间索引，2400 × 1600 的 RGBA 栅格就地交换颜色通道后交给 GPUI。绘制时单独处理文字、选择和悬停。栅格使用透明底和带透明度的扩展名色块，GPUI 负责按当前主题合成。调整窗口或切换主题时复用纹理、几何和命中索引。已开始的视图在收起后可继续完成，再次展开同一视图会复用结果。

替换时最多保留旧布局与请求的新布局。新帧首次绘制后释放旧句柄和 GPUI 图像。命中与高亮绑定已绘制的布局，切换期间禁用旧图交互。失败可以重试。更多比较和计量规则见[数据口径](data-model.md)。

## 发布核对

1. 用 `pnpm install --frozen-lockfile` 核对 pnpm 锁文件，运行 `pnpm test` 和 `pnpm test:desktop`。检查导入、取消、范围确认、列表滚动、选中高亮和主题切换。
2. 运行 `pnpm bundle:nsis` 生成 Release EXE 和安装包。将 EXE 单独复制到空目录，确认可打开空工作区，比较自备测试 CSV，退出后再启动应为空。
3. 运行 `pnpm test:installer` 验证覆盖安装和卸载。发布时只取当前版本的两个 EXE。`target/` 下可能保留其他版本或测试工具，整个构建目录不应分发。

## 标签发布

[Windows release 工作流](../.github/workflows/release.yml) 只在首次推送 `vX.Y.Z` 格式的正式版标签时自动发布。普通分支推送、预发布标签（如 `v0.2.0-rc.1`）、移动或删除标签都不会发布。发布前请在有图形桌面的 Windows 机器上运行 `pnpm test:desktop`。

1. 将 `package.json` 和 `src-tauri/Cargo.toml` 的版本设为同一个三段数字版本，例如 `0.2.0`。变更版本后运行 `cargo check --manifest-path src-tauri/Cargo.toml` 更新 `src-tauri/Cargo.lock`，提交版本文件、锁文件和待发布的代码。
2. 确认工作流已推送到默认分支。可在 **Actions → Windows release → Run workflow** 选择待测分支试跑。手动运行只生成 `windows-x64-<运行尝试次数>` 构建产物，保留 7 天，即使选择标签也不会发布。
3. 在通过验证的提交上创建并推送标签。以 0.2.0 为例，以下最后一条命令会触发正式发布。

```sh
git tag -a v0.2.0 -m "WizTree Diff 0.2.0"
git push origin refs/tags/v0.2.0
```

构建和发布均在 `windows-2025` 上运行，只交付 Windows x64 版本。构建任务使用只读仓库权限，执行锁文件安装、`pnpm test`、`pnpm bundle:nsis` 和 `pnpm test:installer`。标签、应用版本、架构或测试检查失败都会阻止发布。

只有发布任务获得 `contents: write` 权限。它会核对本次构建的 SHA-256 和远端标签指向的提交，再用内置的 `GITHUB_TOKEN` 创建带自动生成说明的 [GitHub Release](https://github.com/alkali210/wiztree-diff/releases)。无需配置个人访问令牌。

每个 Release 附带独立程序 `wiztree-diff-0.2.0-windows-x64.exe`、安装包 `wiztree-diff-0.2.0-windows-x64-setup.exe` 和 `SHA256SUMS.txt`，文件名随版本变化。构建暂时失败时可在 Actions 中重跑。工作流不覆盖已有 Release，已发布版本的修正请使用新版本和新标签。

## 大文件对照

2026-12-26 在同一台 Windows x64 电脑上使用同一对本地导出，比较旧版 `031a0b6` 和 WizTree Diff 0.2.0 切换原生入口时的 Release 构建（在加入浅色主题前测量）。下表取各三次独立启动的中位数。样本合计 6,878,304 条记录，路径并集 4,032,295 个节点。差异 / 大小、无限深度下有 3,506,568 个文件路径、1,000,711 个图块，绝对变化 275,232,485,520 字节，净增长 30,622,271,778 字节。

| 指标 | 旧版 | GPUI |
| --- | ---: | ---: |
| 开始比较至摘要就绪 | 5.130 s | 4.298 s |
| 确认范围后点击展开至差异图绘制完成 | 822 ms | 597 ms |
| 进程树峰值工作集 | 2,241.5 MiB | 1,871.1 MiB |
| 进程树峰值私有提交量 | 2,224.2 MiB | 2,100.7 MiB |

两版均先选定文件、手动开始，等待比较摘要出现，确认范围后单独测量展开主图。旧版由本机测试驱动观察工作区和 Canvas 的绘制帧。新版使用单独编译的 Release 测量入口驱动同一 GPUI 窗口，检查首次展开前没有布局请求，并在新图提交后的下一帧结束计时。计时不含人为核对范围的时间。新窗口确认范围后首批树行就绪的中位时间约 16 ms。

进程内存约每 30 ms 采样一次，旧版包括 WebView 子进程，工作集求和可能重复计算共享页。另一次 GPUI 压力测试连续切换 15 个模式、指标与深度组合，进程峰值工作集 2,145.7 MiB，私有提交量峰值 2,312.9 MiB。每次画面完成后读取 Windows GPU 进程内存计数器，切换后的专用显存约 84 MiB，共享显存约 16–17 MiB。上述结果仅描述本机样本，未包含保留旧比较同时重新导入的峰值。示例导出和临时测量入口不进入发布物。
