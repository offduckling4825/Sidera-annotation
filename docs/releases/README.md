# 发行记录与构建核对

[下载与安装](../../README.md#安装与开始使用) · [更新记录](../../CHANGELOG.md) · [测试与验收](../TEST_ENVIRONMENT.md) · [历史审查](../audit/README.md)

选安装包时，先看 [README 的系统与架构表](../../README.md#安装与开始使用)。要查某次发行到底包含哪些文件，请打开[Sidera 发布页](https://github.com/offduckling4825/Sidera-annotation/releases)，按完整标签核对附件。仓库中只为部分版本单独保存了发布说明。

## 功能对照

[已发布的 3.3 stable.2](#33-electro-stable2) 与[开发中的源码](../../CHANGELOG.md#unreleased)可能显示相同的版本号。下载的包请按文件名和校验值识别。自行构建时可用 `git rev-parse --short HEAD` 记录提交号，用 `git status --short` 确认还有哪些本地改动。

| 项目 | 3.3 stable.2 发行包 | 当前源码 |
| --- | --- | --- |
| [设置](../SETTINGS_DESIGN.md#新版设置窗口) | 原版设置 | 默认沿用原版。可在「实验性功能」开启独立窗口，支持中英文、搜索和连续滚动 |
| [页面预览缓存](../../wps-addin/README.md#预览与缓存) | 每侧默认 3 页，可设 1–5 页 | 每侧默认 5 页，可设 1–10 页。保留已保存的页数 |
| [放映时的工具栏](../SETTINGS_DESIGN.md#放映工具栏) | 「放映时淡化工具栏」按闲置时间触发 | 定时和智能两种方式互斥。智能淡化分左右判断，留白侧保持原样，无法判断的一侧闲置 6 秒后淡化 |
| [课堂截图](../../README.md#查找课堂截图) | 系统「图片」目录，按时间命名 | 「图片 → Sidera截图」下按白板、放映和其他画面分类。放映时有课件名或页码就写进文件名 |
| [兼容模式书写](../SETTINGS_DESIGN.md#兼容模式书写) | 没有单独的书写实验开关 | X11 和 XWayland 可分别开启「优先响应书写」和「减少工具栏重绘」 |

## 3.3 Electro stable.2

[发行页](https://github.com/offduckling4825/Sidera-annotation/releases/tag/v3.3-Electro-stable.2) · [下载和安装](../../README.md#安装与开始使用) · [七个附件的 SHA-256](#安装包校验值) · [功能变化](../../CHANGELOG.md#stable2)

2026-12-25 的 `v3.3-Electro-stable.2` 对应提交 [`ce5c11d`](https://github.com/offduckling4825/Sidera-annotation/commit/ce5c11d33adbaedaf0f78ef66074d7ccf4ce300f)，汇总 stable.1 之后的课堂工具栏、白板撤销、桌面快捷方式、GPU 默认渲染、设置页显卡信息和多 WPS 窗口修复。附件包括 Linux 双架构各三种格式，以及 Windows x64 的 ZIP。

| 来源 | 版本或文件名示例 |
| --- | --- |
| Cargo | `3.3.0-Electro-stable.2` |
| DEB | `sidera_3.3-Electro-stable.2_arm64.deb` |
| RPM | `sidera-3.3-Electro.stable.2.aarch64.rpm` |
| Arch | `sidera-3.3_electro_stable.2-1-aarch64.pkg.tar.zst` |
| Windows | `sidera-windows-x64.zip`，不同标签下文件名相同 |

### 安装包校验值

以下 SHA-256 来自 GitHub [3.3 stable.2 发行附件的元数据](https://api.github.com/repos/offduckling4825/Sidera-annotation/releases/tags/v3.3-Electro-stable.2)。Linux 可运行 `sha256sum 文件名`，Windows 可用 [Get-FileHash](../../windows/README.md#当前状态)。其他标签下的同名 ZIP 和自行构建的文件需单独核对。

| 文件名 | SHA-256 |
| --- | --- |
| `sidera_3.3-Electro-stable.2_amd64.deb` | `c2b16621d5a9171095add92ffb4ccde4b1851a7ba92bae19854ecc0c2d7441a7` |
| `sidera_3.3-Electro-stable.2_arm64.deb` | `f5d206a150badb6f4900a69d33c997d31aeb8ca85a10602715950908096cbae0` |
| `sidera-3.3-Electro.stable.2.aarch64.rpm` | `9ef09063f611808c74350f2f198d99f2517082254ed2b70e45e0044dbb6394d3` |
| `sidera-3.3-Electro.stable.2.x86_64.rpm` | `c6244d3800ae2b34fae7bc431d9a355f36926645a39d20e1e4a3aa2421dfb13c` |
| `sidera-3.3_electro_stable.2-1-aarch64.pkg.tar.zst` | `20bfb17267977816bba4256a5432ad47369340cef3c3085bcbbdce7c3e5f4a9c` |
| `sidera-3.3_electro_stable.2-1-x86_64.pkg.tar.zst` | `1cb397e452e42fbcebd44297264be016cc5619ec1d78af80f4a3f03aa1c0556a` |
| `sidera-windows-x64.zip` | `88943694a534c6ba7cf6f368fb67af5c3756002971f2c5c43bb1e9d01df9467a` |

## 3.3 Electro stable.1

[发行页与对应附件](https://github.com/offduckling4825/Sidera-annotation/releases/tag/v3.3-Electro-stable.1) · [该标签的附件校验信息](https://api.github.com/repos/offduckling4825/Sidera-annotation/releases/tags/v3.3-Electro-stable.1) · [功能变化](../../CHANGELOG.md)

2026-12-19 发布的 `v3.3-Electro-stable.1` 指向 [`2e7e24c`](https://github.com/offduckling4825/Sidera-annotation/commit/2e7e24c204e7622d961d3e7b1a2fa1be11707a9e)。附件包括 Linux 双架构各三种格式，以及 Windows x64 的 ZIP。核对文件时留意下表中的标点和架构名。

| 来源 | 版本或文件名示例 |
| --- | --- |
| Cargo | `3.3.0-Electro-stable.1` |
| DEB | `sidera_3.3-Electro-stable.1_arm64.deb` |
| RPM | `sidera-3.3-Electro.stable.1.aarch64.rpm` |
| Arch | `sidera-3.3_electro_stable.1-1-aarch64.pkg.tar.zst` |
| Windows | `sidera-windows-x64.zip`，不同标签下文件名相同 |

## 维护者核对入口

| 要核对的内容 | 查阅位置 |
| --- | --- |
| 发行标签、Cargo 版本、DEB 文件名 | [版本记录](../../CHANGELOG.md)、[Rust 清单](../../rust/Cargo.toml)、[DEB 打包脚本](../../rust/build_deb.sh) |
| 原生双架构构建和 ARM64 补包 | [两条工作流的区别与已知限制](ARM64.md) |
| 本地交叉构建、实际依赖和测试报告 | [打包与构建输入](../TEST_ENVIRONMENT.md#打包与构建输入) |
| Windows x64 产物及实机验证 | [Windows 工作区](../../windows/README.md) |

需要回退到 [3.3 首个正式版](https://github.com/offduckling4825/Sidera-annotation/releases/tag/v3.3-Electro-stable)时，按该标签重新核对文件名与校验值。

## 历史版本

下面按日期倒序排列。安装命令、测试数字和校验值只对应记录中的构建。早期课堂定制包由贡献者单独发布。核对时请使用对应的构建记录和校验清单。

| 日期 | 版本 | 查阅重点 |
| --- | --- | --- |
| 2026-11-13 | [3.2-Electro.rc.7](2026-11-13-3.2-Electro-rc.7.md) | 坐标系、圆锥曲线、套索和 WPS 缩略图 |
| 2026-11-11 | [3.2-Electro.rc.5](2026-11-11-3.2-Electro-rc.5.md) | 多窗口放映、UKUI 和希沃白板避让 |
| 2026-11-10 | [3.2-Electro.rc.4](2026-11-10-3.2-Electro-rc.4.md) | 设置窗口清晰度、Ctrl+P 和笔宽 |
| 2026-11-08 | [3.2-Electro-rc.2](2026-11-08-3.2-Electro-rc.2.md) | 工具栏、绘图档位和 Windows 同步修复 |
| 2026-10-25 | [custom.35](2026-10-25-custom35.md) | 小屏幕布局、虚拟机反馈和离线工具 |
| 2026-10-25 | [custom.34](2026-10-25-custom34.md) | 深色模式与两种架构的原生构建 |
| 2026-10-24 | [custom.29](2026-10-24-custom29.md) | 课堂定制版首发与次日 ARM64 补包 |
