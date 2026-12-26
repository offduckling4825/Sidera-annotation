# 测试环境与验收计划

[本地检查](#可重复执行的代码检查) · [打包核对](#打包与构建输入) · [人工验收](#人工验收矩阵) · [记录模板](#性能目标与结果记录) · [历史审查](audit/README.md)

这里按 **当前 Rust 源码和工作流**整理检查方法。复查某个构建时，先记录提交号、安装包哈希和实际启动入口。编译、隔离测试和课堂实机验收分别记录，同一版本换了架构或桌面也要重新核对。

## 环境与支持边界

| 场景 | 现有依据 | 仍需实际操作验证 |
| --- | --- | --- |
| Linux Rust 核心 | [工具链](../rust/rust-toolchain.toml)固定为 1.93.1。[导航回归](../rust/src/navigation_tests.rs)覆盖白板、页码、工具栏与触摸路径 | 设备输入、实际帧率、长课稳定性 |
| X11 / XWayland | 私有 Xvfb 可检查输入区域、窗口映射、焦点与共享内存。历史现象见[兼容修复](audit/COMPATIBILITY_2026-10-24.md) | 目标合成器的透明、点击穿透、真实触摸和多屏 |
| 原生 Wayland | 私有 Sway 检查 layer-shell 缓冲生命周期。[测试桌面](../compat/wayland-lab/README.md)另有完整应用检查 | 具体合成器上的穿透、翻页、截图与剪贴板 |
| GNOME Wayland | [扩展元数据](../compat/gnome-extension/metadata.json)声明 GNOME 46–50。Node 测试覆盖部分扩展逻辑 | 对应 Shell 版本的加载、启动、拖动及缩放。旧虚拟机记录仅涉及当时的 GNOME 50.1 与旧扩展 |
| WPS 演示 | [加载项](../wps-addin/README.md)有脚本、登记和状态同步测试 | 所用 WPS 版本的放映、缩略图导出、窗口切换与断线恢复 |
| Debian 系 amd64 / arm64 | [安装说明](../README.md#安装与开始使用)列出 3.3 stable.2 两个 DEB 的校验值及依赖 | 目标发行版升级、启动、自启与恢复。历史麒麟教室套件另见[专用离线工具](../tools/usb-kit/README.md) |
| Windows x64 | [Windows 工作区](../windows/README.md)有独立构建和打包入口 | 在 Windows 上核对 D3D12 合成、CPU 回退、DPI、穿透、触摸、托盘与 WPS。Linux CI 未覆盖该平台的实机操作 |

<details>
<summary>查看 RC1 与早期版本的测试记录</summary>

### 3.3 RC1 代码复核

2026-12-12 对 RC1 源码 `1ab3424` 的复核覆盖了以下两类检查。Rust 在 WSL Linux 中运行，JavaScript 使用 Node.js 运行。结果仅适用于本次执行的测试集合。

| 检查 | 结果 | 范围 |
| --- | --- | --- |
| `cd rust && cargo test --locked` | 236 项通过，18 项按配置跳过 | 默认测试集。图形协议专项见[运行方法](#可重复执行的代码检查)。 |
| WPS 桥、状态同步和 GNOME 模块的 Node 测试 | 54 项通过 | 使用脚本与受控测试环境，真实 WPS 与 GNOME Shell 交互另行验证。 |

另用共享核心复现了[开启页面预览缓存后旧页笔迹丢失](ISSUES.md#s05--页缓存静默丢失与容量差异)。当时的常规测试集没有覆盖这个连续翻页场景。现行[页缓存](../rust/src/page_cache.rs)已保留窗口外的压缩和落盘记录，回归时按 G07 检查跨页返回。

### 小屏幕设置回归

[custom.35](releases/2026-10-25-custom35.md) 检查过 320×240 至 1920×1080 的八组逻辑分辨率、两种橡皮触发方式、深浅主题和 100% / 150% / 200% 缩放。当时核对了按钮可达性、点击区域、页码边界和原生像素绘制。复测时，原版按页检查最后一项和「完成」按钮。新版窗口连续滚动到底，确认末项可操作、弹窗按钮可见，并用右上角的 × 关闭窗口。

### 2026-10-25 虚拟机验收

当时的 VMware 环境为 Ubuntu 26.04.1 amd64、GNOME 50.1 Wayland、glibc 2.43。覆盖安装 `custom.35` 后，37 个安装文件核对通过，旧配置保留，扩展文件版本为 6。安装时未结束旧进程。后续用户反馈以下三组操作在该虚拟机上通过。

- 画笔、橡皮、撤回、点击穿透、工具栏拖拽。
- WPS 当页开始、翻页、跳页、结束和断线恢复。
- 当时的白板保留行为、小屏幕设置、深浅主题及所列触摸操作。未记录触屏型号。**现行 Rust 版主动退出白板会清空板书。**

此前的 XWayland 穿透和 `custom.4` WPS 联动也有[历史人工记录](audit/README.md)。这些结果只覆盖各自测试配置，不能外推到其他 GNOME 版本、桌面、架构或学校触屏。

### 历史构建与学校设备

- 早期开发环境包含 WSL Ubuntu 26.04 amd64、Rust/Cargo 1.93.1、GCC 15.2、Qt 5.15.18、Python 3.14、Xvfb、bubblewrap、Sway 1.11 与 wlroots 0.19.2。Windows 侧使用 PowerShell 和 Node 24.19。详见[复查结果](audit/REVIEW_2026-10-24.md)。
- `custom.35` 的 amd64 和 ARM64 构建各通过 136 项隔离检查，包含 107 项 Rust、11 项 X11、2 项 Wayland 和 16 项启动检查。见当时的[发布任务](https://github.com/shi-zhe-lei/Sidera-annotation-dev/actions/runs/40124628783)和[常规 CI](https://github.com/shi-zhe-lei/Sidera-annotation-dev/actions/runs/40124628700)。
- 教室报告记录银河麒麟 V10 SP1、飞腾 D2000/8 E8C、ARM64、UKUI 原生 X11、glibc 2.31、Qt 5.12，当时已安装 Sidera 2.6。`custom.35` 低 ABI 构建在 QEMU 与 glibc 2.31 下通过 107 项普通 Rust 和 16 项启动检查。离线安装器有 31 项隔离检查，以及安装、自启接管、关闭与恢复流程记录。当次 U 盘套件核对了 51 个文件。
- 当时仍待学校实体设备上的安装、升级、自启、原版恢复、触摸及长时间课堂检查。以目标机的后续报告为准。

</details>

## 准备独立开发环境

以下为 Debian / Ubuntu 测试机上的依赖示例，包含 Rust、C++ 旧版及私有图形会话所需工具。使用 WSL 时，建议在 Linux 本地文件系统内构建，避免把 Windows UNC 路径直接交给 Bash。

```sh
sudo apt-get update
sudo apt-get install -y build-essential pkg-config dpkg-dev binutils \
  qtbase5-dev libx11-dev libxcb1-dev libxext-dev libxtst-dev \
  libwayland-dev libwayland-bin libxkbcommon-dev \
  python3 bubblewrap xvfb xauth sway dbus-x11 fonts-noto-cjk
```

另备 Node.js 24 与 rustup。在仓库根目录运行 `(cd rust && cargo fetch --locked)`，确保所选工具链和依赖可用。字体回归需检查中文字形。应用优先尝试[随包字体](../rust/assets/fonts/)，源码构建与自动测试机也应提供可读取的系统中文字体。

[通用隔离脚本](../tools/run_isolated.py)使用只读系统、临时 HOME/XDG 目录和独立网络、PID 空间。[Wayland 包装器](../tools/run_wayland_isolated.py)另启 D-Bus 会话与无显示器的 Sway。缺少依赖或隔离失败时，请先检查环境，保留测试的隔离选项。

[常规 CI](../.github/workflows/ci.yml)在推送到 `main` 或提交目标为 `main` 的 PR 时启动三个 Ubuntu 24.04 任务。[隔离准备脚本](../.github/scripts/prepare-isolation.sh)只面向临时 GitHub 托管运行器。若本机遇到 `bwrap: loopback: Failed RTM_NEWADDR`，应按发行版规范检查用户命名空间和 AppArmor 配置。测试能否通过应以对应提交的运行结果为准。

## 可重复执行的代码检查

以下命令均从仓库根目录运行。先检查文档与普通 Rust 测试，再按改动范围选择专项检查。

```sh
python3 tools/check_markdown.py
node docs/classroom/build.cjs
(cd rust && cargo test --locked)
```

[Markdown 检查脚本](../tools/check_markdown.py)核对相对链接、图片和本地 Markdown 标题锚点。远程 URL、下载内容和校验值需另查。生成[教室手册](classroom/README.md#维护)后，断网打开单文件 HTML，核对目录、11 个主题、搜索、练习与打印。PDF 全册应为 12 页，老师、电教委员、电教主任分册分别为 4、3、4 页。

普通 `cargo test` 在当前环境中执行，不会启动私有显示服务。需要复现 CI 隔离方式时，使用下列入口。

### Rust 与图形协议

```sh
python3 tools/test_rust.py
python3 tools/test_rust.py --x11
python3 tools/test_rust.py --wayland
```

[测试包装器](../tools/test_rust.py)先用锁定依赖生成测试程序，再在隔离环境中执行。Linux 常规测试中的 24 个默认跳过项分为三组。

| 组别 | 数量 | 如何核对 |
| --- | ---: | --- |
| [X11 输入、放映窗口位置与映射](../rust/src/x11_input_tests.rs)、[触摸与共享内存](../rust/src/x11.rs) | 20 | `--x11` 在私有 Xvfb 中运行。不要在正在使用的桌面上直接运行所有忽略项 |
| [Wayland 缓冲](../rust/src/wayland_tests.rs) | 2 | `--wayland` 在私有 Sway 中运行 |
| [导航](../rust/src/navigation_tests.rs)和[页缓存](../rust/src/page_cache.rs)耗时 | 2 | 另用 `(cd rust && cargo test --release --locked flip_cost_1080p -- --ignored --nocapture)`，按机器单独报告 |

### WPS、扩展和安装包

```sh
node --check wps-addin/main.js
node --check wps-addin/js/bridge.js
node --test wps-addin/tests/bridge.test.cjs wps-addin/tests/state-sync.test.cjs wps-addin/tests/layout.test.cjs
node --test compat/gnome-extension/tests/*.test.mjs
python3 wps-addin/tests/test_install.py
python3 rust/tests/test_build_deb.py
```

Node 测试使用可控的 API、请求与定时器。登记测试在临时目录检查 XML 合并、异常和备份。打包测试使用本机编译的 ELF 与错误输入，检查架构、格式及旧产物保护，不安装生成的包。

#### 放映布局检查

先运行上面的加载项测试和 `python3 tools/test_rust.py wps::slide_layout`。再用无个人信息的课件，在原生 Wayland 和 X11 / XWayland 兼容入口分别试放。单独记录「渲染兼容模式」开关和实际渲染后端。

1. **确认联动。** 命令行可通过 WPS 原生接口打开课件、启动放映、读取当前页和动画步。核对放映窗口、星罗侧栏与加载项日志。若用只读代理把对象提供给原版脚本，单列这组结果。内置加载项直连还需确认 WPS 自行启动脚本、上报页面状态并取得布局请求。`/hello` 成功仅说明服务可达。
2. **核对开关。** 在原版和新版中依次开启「外观 → 定时淡化工具栏」和「实验性功能 → 智能淡化工具栏」，再从新版主页切回定时淡化。每次只应有一个开关开启。关闭当前模式，重启后两项都应关闭。定时模式和两项都关闭时不应读取布局。编辑状态、白板和退出放映后，两栏都应恢复正常显示。
3. **核对内容。** 检查文字、图表、表格、组合、隐藏形状、母版和透明图片。让答案单击出现，再退回上一步。视频分别验证封面、实际播放和暂停，记录播放画面是否变化。用左右留白、单侧遮挡、双侧遮挡和 4∶3 黑边核对位置。智能模式下，让一侧布局无法确定，检查该侧是否闲置 6 秒后分层淡化。另一侧有内容遮挡时应按智能规则淡化，明确留白时应一直保持正常。
4. **核对缓存。** 读取完整布局后翻到下一页，再返回同一动画步，停留超过 1 秒应无新增 `LAYOUT` 请求。切到白板超过 5 分钟，期间不应请求布局。退出白板回到同一步时应直接复用缓存。另测白板期间用 WPS 翻页，退出后应按实际页码和动画步判断。切换课件或放映窗口、断线重连、结束后重新放映或关闭再开启智能淡化后，应重新读取。关闭页面预览缓存后，智能淡化仍应独立工作。
5. **核对迟到回复和清理。** 请求发出后立即翻页或进入白板，检查迟到结果是否被丢弃。Linux 下检查本次测试的临时 PNG 在读取、超时和取消后是否清理。详见[放映布局与隐私](../wps-addin/README.md#放映布局与隐私)。
6. **核对单侧操作。** 分别试用定时淡化和智能淡化。定时模式整栏变淡，智能模式下图标和页码应比背景更清晰。两栏都变淡后，依次在左右两侧点按、长按、拖动、打开画笔或橡皮设置、展开选页框。只有操作侧应恢复正常显示，另一侧仍可独立淡化。检查第一次点按能否直接执行操作。
7. **核对翻页和页内动画。** 开启智能淡化，在仅左侧、仅右侧有内容的两页间来回翻，分别检查首次读取和命中缓存的情况。收到新页布局后，左右两栏应直接切换透明度。让同页标签出现在左栏下方，左栏应立即变淡。退回上一步，若该处恢复留白，左栏应在约 300 毫秒内平滑恢复。恢复途中再次显示标签，左栏应立即变淡。右侧内容未变时，右栏不应跟着闪动。刚开始放映和操作工具栏后，仍应等闲置约 1.2 秒再淡化。
8. **核对连续动画。** 让左侧标签自动出现，右侧标签设为「上一动画之后」，再单击擦除左侧标签。分别检查正常播放、退回、再次前进和直接跳步。两个标签的显示时间应各自生效，回退时不应重播已完成的自动动画。再用逐段显示的文本框、超过 24 项的主序列和带整页图片的课件复查，确认固定内容不会随其他对象消失。

### C++ 旧版与离线安装器

```sh
make -C cpp test
make -C cpp -j4 WITH_WAYLAND=0
make -C cpp -j4 WITH_WAYLAND=1
python3 cpp/tests/test_core_state.py
python3 cpp/tests/test_core_state.py --sanitize
python3 tools/run_isolated.py --timeout 180 -- python3 tools/usb-kit/test_usb_kit.py
```

`make -C cpp test` 调用 `test_bridge_api.py`，与 `test_bridge_lifecycle.py` 共用入口，避免重复计数。状态测试在私有 Sway 中检查页面、白板、缩放、取消和缓冲释放。`--sanitize` 增加 ASan/UBSan，关闭 Qt 进程全局分配的泄漏检查。离线安装器测试使用程序替身，目标机恢复仍需实测。

## 构建与启动诊断

```sh
(cd rust && cargo check --tests --examples --locked)
(cd rust && cargo build --release --locked)
(cd rust && cargo clippy --all-targets --locked)
python3 tools/run_isolated.py --timeout 180 -- \
  python3 rust/tests/test_startup.py rust/target/release/sidera
```

`cargo check` 只做编译检查。启动套件使用 Xvfb、协议夹具与临时用户目录。自定义 `CARGO_TARGET_DIR` 后，最后一个参数应指向实际生成的程序。需要完整应用交互时，再按测试环境选择 [Wayland 测试](../rust/tests/test_wayland_native.py)或 [Mutter 穿透测试](../rust/tests/test_mutter_passthrough.py)，与组件测试分开记录。

## 打包与构建输入

1. **本机打包。** [Rust DEB 脚本](../rust/build_deb.sh)依次查找 `rust/target/container-<架构>/<目标三元组>/release/sidera`、`rust/target/container-<架构>/release/sidera`、`rust/target/release/sidera`。ARM64 目录名用 `aarch64`。检查脚本打印的输入路径，防止打入早期容器产物。
2. **交叉构建。** [容器脚本](../rust/build_container.sh)使用外部 `amd64-sysroot/`、匹配版本的 x86_64 Rust 工具链与 bubblewrap。ARM64 还需要 `aarch64-sysroot/`，并先运行 `rustup target add --toolchain 1.93.1 aarch64-unknown-linux-gnu`。交叉产物位于 `rust/target/container-aarch64/aarch64-unknown-linux-gnu/release/`。请记录两个 sysroot 的来源、版本和校验值。
3. **实际依赖。** [依赖脚本](../tools/deb_dependencies.py)检查 ELF 并使用 dpkg-shlibdeps 计算动态依赖，另加 WPS 登记所需的 Python 3。主机缺少库清单时可能退回固定声明。3.3 stable.2 发布的两个 DEB 都将 Python 3 列在推荐依赖里。核对打包日志时也请检查成品的 `Depends` 和 `Recommends` 字段。仅修改 control 中的版本无法降低二进制所需的系统库版本。
4. **发布核对。** [双架构工作流](../.github/workflows/release.yml)在原生运行器上执行检查，在 `ubuntu:20.04` 容器内编译和打包。[元数据脚本](../tools/release_metadata.py)支持 3.3 标签，并检查 ELF 所需的最高 GLIBC 符号版本，默认上限为 2.31。补建旧标签前，按 [S27](ISSUES.md#s27--ci文档与元数据) 核对容器内的版本来源。

例如，在已构建对应架构 release 程序的 amd64 测试机上，可以加本地后缀打包并只读核对。

```sh
(
  set -eu
  cd rust
  version=3.3-Electro-stable.2+local1
  SIDERA_VERSION="$version" bash build_deb.sh amd64
  pkg="dist/sidera_${version}_amd64.deb"
  dpkg-deb -f "$pkg" Architecture Version Depends
  sha256sum "$pkg"
)
```

## 人工验收矩阵

以下是待执行的检查。操作前先保存课件，用无个人信息的示例文件验证。记录桌面、启动入口、显示器、触控型号和 WPS 版本。对后端未提供的能力，明确填写“不支持”或“不适用”并说明条件。

| 组别 | 操作 | 预期结果 |
| --- | --- | --- |
| G01 / G02 | 两侧分别试写、切橡皮、撤销、清空与恢复，覆盖屏幕边缘 | 笔迹连续，清空和恢复只作用于目标页 |
| G03 | 切换光标，点击底层窗口，再开关侧栏和面板 | 点击穿透正常，无闪烁、残片或失焦 |
| 画笔与橡皮 | 打开画笔面板，分别轻点、长按、划线，再清空、切换笔和橡皮 | 轻点不留点、不占撤销。划线保留起笔。恢复按钮大小不变。用空白样例验证「彻底清除」立即生效 |
| 白板往返 | 先在课件写两笔，再进入空白板。分别用退出按钮和 `Alt+F4` 返回 | 白板初始撤销置灰，回到课件后可撤销第二笔。两种主题和两种板色下，左右栏上下端均可见、可拖 |
| 桌面入口 | 预置改过名称的旧入口、其他同名程序和带自定义参数的入口，再升级、重装和卸载 | 桌面只保留一个自动入口，应用菜单三种入口可见。自定义命令、其他程序与自启动文件不受影响 |
| 重复启动 | 新旧设置中分别输入未提交的数值，点托盘，再次启动程序。普通窗口、最大化、双屏和二级弹窗各试一次 | 首次启动无波纹，重复打开保留草稿。新版两道波纹从边缘向桌面扩散，窗口外点击不受影响，最大化后沿屏幕边缘向外消退，工具栏保持原状。原版覆盖层波纹向外，重复启动时两侧工具栏一起提示 |
| G04 | 单指、多指、掌擦、按住、拖出按钮、取消 | 无重复笔迹或拖动残留。掌擦另记接触面积上报能力 |
| G05 / G09 | 白板多页书写和编辑图形，后台切换课件页或结束放映，然后主动退出白板 | 白板打开时保留内容。退出恢复对应课件状态，再进入从空白第 1 页开始 |
| G06 / G10 | 从第 N 页开始、播放页内动画、用拨轮或输入跳页、点缩略图 | 真正换页时才切换笔迹。预览不误翻页，确认后只跳一次 |
| G07 | 50 个有笔迹页和空页往返，切换预览缓存 | 页码与笔迹对应，已清空页面不意外恢复，跨页和跨课件无误用 |
| G08 | 多窗口放映、断线、重启桥或 WPS、恢复同页或另一页 | 不重复执行过期命令，不误结束其他文稿 |
| G11 / G12 | 1080p、4K、混合 DPI、旋转、双屏、热插拔 | 画布、控件、图形与输入区域匹配 |
| G13 / G14 | 在桌面、放映和放映中的白板各截图一次，试同秒连拍、取消、超时，再粘贴到 WPS 和图片程序 | 按点击时场景分类，放映截图有可用的课件名与页码。重名不覆盖。文件可打开，粘贴结果另记 |
| G15 | 快捷键、翻页、Esc、右键、不可用状态 | 操作准确，失败可辨，没有意外的共享桌面授权 |
| G16 / G17 | 重启、恢复默认、只读配置目录和多个加载项 | 保留有效设置，出错有提示，不破坏其他登记 |
| G18 / G19 | 慢请求、乱序、并发启动和残留 socket | 在隔离环境中核对超时、实例和状态边界 |
| G20 | 新装、升级、两版替换、卸载、自启、离线恢复 | 对应架构与依赖正确，菜单和自启入口可用 |
| G21 | 两小时授课、八小时压力检查和系统校时 | 无崩溃或意外丢页，记录 CPU、RSS 与延迟 |
| G22 | 应用菜单、收藏、任务栏和内置图标 | 见[安装后图标专项](#g22-安装后图标专项) |

**课堂操作补充**

- 进入白板，在不同页画椭圆和双曲线。清除笔迹后图形仍应保留，删除图形和退出白板分别检查。用手指移动、取消或提交框选笔迹。
- 两侧打开选页面板，核对拨轮、缩略图和页码输入的方向。分别测试 WPS 支持与不支持缩略图导出的情况。
- 新配置下检查「设置 → 常规 → 页面预览缓存」默认开启，当前页前后各保留 5 页原图。分别设为 1 页和 10 页，每次都在重启后核对页数，连续翻出保留范围后再回到第 1 页。点重置应恢复为 5 页。关闭缓存后重复翻页，检查笔迹是否完整，另记缩略图预取、磁盘占用和返回延迟。
- 对照默认渲染与「渲染兼容模式」，每次切换后重启星罗，记录实际使用的后端。新白板应显示纯色背景，添加坐标系后再显示网格，移除后网格应消失。分别核对透明叠加、圆锥曲线、缩放与截图。
- 在 X11 下打开希沃白板 5 或 Sapientia，检查侧栏是否自动避让。关闭白板软件，再核对侧栏能否恢复。
- 调整侧栏尺寸、位置和放映淡化。核对首触操作、收起倒计时与恢复。用光标返回有笔迹页应展开绘图组，空页应收回。
- 在小屏幕、高 DPI 和多屏上切换浅色、深色与跟随系统。检查文字、按钮可达性、点阵及白板背景，确认主题变化不改变已有笔迹颜色。详见[主题检查](DARK_MODE.md)。

### G22 安装后图标专项

记录包版本、架构、SHA-256 与图标缺失位置。先核对包内 SVG/PNG、desktop 引用、权限和解码，再在源码目录外、不设 `SIDERA_ICON` 的会话中检查菜单、搜索、收藏、设置与启动页。

分别记录全新安装、升级和卸载重装。无任务栏项的透明覆盖层可标为不适用。如果需要手动复制资源或刷新缓存才能显示，请把原始结果与补救步骤分开记录。

## 性能目标与结果记录

待目标机器校准的参考目标为空闲 CPU 平均低于单核 3%，60 Hz 本地笔迹 P95 ≤ 33 ms，WPS 命令 P95 ≤ 500 ms。另记 1080p / 4K、21 / 50 页、12 次撤销、白板和双屏场景的峰值 RSS。这些数字仅用于设定目标。

```text
日期 / 测试团队或网名
分支 / 提交 / 本地改动
实现 / 版本 / 包 SHA-256 / 启动入口
发行版 / 内核 / 架构 / 桌面 / 会话
屏幕 / 缩放 / 触控型号 / 显卡与驱动 / 实际渲染后端
WPS / 加载项 / 扩展 / Portal / 剪贴板 / uinput
用例 ID / 操作 / 预期 / 实际
通过 / 失败 / 未执行 / 不支持 / 不适用
脱敏证据 / CPU / RSS / 延迟
```

反馈前移除真实姓名、个人路径、课件内容和设备标识。普通问题见[贡献指南](../CONTRIBUTING.md)，敏感问题按[安全政策](../SECURITY.md)报告。
