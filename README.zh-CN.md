# Vitrale

一款使用 Rust 编写的开源系统优化工具，支持 Windows 和 Linux。它展示测量到的数据，解释所做的更改，并且可以撤销这些更改。

[English](README.md) · [Español](README.es.md) · [Português](README.pt-BR.md)

> **早期开发阶段。** 命令行工具和桌面应用可在 Windows 11 上运行。Linux 版本尚未在实体机器上测试。请查看[路线图](ROADMAP.md)。

## 安装

- **Windows 10 或 11**：下载 [Vitrale-setup.exe](https://github.com/zizarps/vitrale/releases/latest/download/Vitrale-setup.exe) 并打开。不需要管理员权限。
- **Linux**：从[最新版本](https://github.com/zizarps/vitrale/releases/latest)页面下载 `.AppImage`、`.deb` 或 `.rpm`。
- **仅命令行**：同一页面中的 `portable` 文件无需安装。

程序目前没有 Windows 证书，因此系统可能会显示警告。请选择**更多信息**，然后选择**仍要运行**。

Windows 安装程序和 AppImage 会自动更新，可以在设置中关闭。

## 目前可用的功能

- **系统信息**：操作系统、处理器、内存、显卡、存储卷和电源。
- **实时监控**：各处理器核心、内存、页面文件、GPU 负载与显存、磁盘、网络、电池，以及占用资源最多的进程。NVIDIA 显卡的温度和功耗读数为可选项。
- **进程**：列表、搜索、排序和父子进程树。
- **优化**：涵盖游戏、性能、电池和隐私。每项优化都会显示确切的数值，保存原有设置，并可将其还原。
- **游戏**：仅在游戏运行期间生效的优化。
- **清理**：旧的临时文件、崩溃转储和缓存。
- **启动项**和已安装的应用程序。
- **诊断**：基于实际测量结果。
- **功能检测**：通过实际读取来确认本机支持哪些读数。
- **命令行**：界面文字支持英语、西班牙语和巴西葡萄牙语，并提供用于脚本的 `--json` 选项。
- **便携模式**：所有数据都保存在程序旁边。

无法获取的读数会附带原因说明，绝不会显示为零。

## 使用方法

```sh
vitrale info
vitrale status
vitrale monitor --interval 2000
vitrale processes --sort memory --limit 10
vitrale processes --tree
vitrale capabilities
vitrale diagnose
vitrale config show
vitrale config set language es
```

会做出更改的命令默认只显示预览，添加 `--yes` 后才会执行：

```sh
vitrale optimizations
vitrale apply --profile privacy
vitrale apply --profile privacy --yes
vitrale history
vitrale restore --all
vitrale clean
vitrale startup list
vitrale games add game.exe
vitrale games watch
```

清理是唯一无法撤销的操作。启用或停用启动项、还原设置以及编辑游戏列表会立即生效。

任何命令都可以添加 `--json`。`vitrale help` 会列出所有选项。

如需使用**便携模式**，请在程序旁边创建一个名为 `portable.marker` 的空文件。之后数据会保存到程序旁的 `data` 文件夹中。

## 构建

需要 [Rust](https://rustup.rs) 1.95 或更高版本。

```sh
cargo build --release
```

生成的程序位于 `target/release/vitrale`。[开发指南](docs/DEVELOPMENT.md)介绍了如何在没有 Visual Studio 的 Windows 上构建。

## 它绝不会做的事

禁用杀毒软件、防火墙或安全更新；“释放”内存；清理注册表；批量删除服务；应用缺乏技术依据的调整；收集遥测数据。

## 文档

- [架构](docs/ARCHITECTURE.md)
- [兼容性](docs/COMPATIBILITY.md)：测试过的内容和环境
- [性能基准](docs/BENCHMARKS.md)
- [优化项目](docs/OPTIMIZATIONS.md)：每项优化的作用和代价
- [安全模型](docs/SECURITY_MODEL.md)
- [前端集成](docs/FRONTEND_INTEGRATION.md)
- [参与贡献](CONTRIBUTING.md)

## 许可证

源代码采用 [MIT](LICENSE) 许可证。

第三方资源保留其各自的许可证，不受 MIT 许可证涵盖：

- 图标：480 Design 的 [Solar Icon Set](https://github.com/480-Design/Solar-Icon-Set)，采用 [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) 许可证
- 字体：Inter 和 Sora，采用 [SIL Open Font License 1.1](https://openfontlicense.org) 许可证
