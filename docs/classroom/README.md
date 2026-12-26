# 星罗教室手册

下载仓库后，在浏览器打开 [index.html](index.html)。在 GitHub 上点 HTML 文件会看到源码。发到教室时，建议使用[带图的单文件版](#发到教室)。搜索「误清」「只有 Esc」「黑屏」可以直达处理步骤。练习和表单都在本机运行，关闭网页前请复制报修单或打印验收记录。

| 分册 | 使用场合 | 页数 |
| --- | --- | ---: |
| 老师 | 用一节勾股定理课练习圈画、恢复、跳页、白板推导和截图 | 4 |
| 电教委员 | 课前试机，上课遇到问题时查处理办法，下课后填写报修单 | 3 |
| 电教主任 | Linux 样机安装，WPS 加载项登记，试讲验收，升级与回退 | 4 |

全册共 12 页，含一页可点击的目录。纸质手册按 A4 纵向排版，每个主题占一页。只要一张课前检查表时，打开「上课前试机」，点右上角「打印」，选「当前页」。浏览器中关闭页眉页脚，使用 100% 比例。

## 老师

[写字、擦除与恢复](index.html#write) · [课件翻页](index.html#slides) · [白板推导](index.html#board) · [保存板书](index.html#keep)

第一次使用可以从「误清」练习开始。退出白板、开始或结束放映前，先把要留的内容截图，打开图片确认。

## 电教委员

[上课前试机](index.html#ready) · [课堂故障处理](index.html#help) · [交接和报修](index.html#handoff)

课前用老师的账号试写、翻页和投影。遇到问题时，记下哪个屏幕、哪一页、做了什么操作。报修时隐去学生信息和课件名。

## 电教主任

[安装样机](index.html#install) · [登记 WPS 加载项](index.html#connect) · [试讲验收单](index.html#accept) · [升级和回退](index.html#support)

批量部署前先查[功能对照](../releases/README.md#功能对照)。手册中的截图分类与部分设置对应当前源码。3.3 stable.2 的截图请直接到系统「图片」目录按时间查找。

## 发到教室

从仓库根目录运行以下命令。只制作单文件 HTML 时，使用 Node.js 即可。生成的 `output/pdf/星罗教室手册.html` 已带图，可以单独复制到教室电脑上，离线打开。

```sh
node docs/classroom/build.cjs
```

需要批量打印 PDF 时，在能加载 Playwright 和 Chromium 的环境里运行下列命令。也可以用环境变量 `CHROME_PATH` 指定本机 Chrome。中文排版需要安装微软雅黑或思源黑体等中文字体。

```sh
node docs/classroom/build.cjs --pdf
```

默认输出目录为 `output/pdf/`。`星罗教室手册·全册.pdf` 带目录，另有老师、电教委员和电教主任三个独立 PDF。给老师单独发放时只需复制对应分册。

## 维护

正文在 [index.html](index.html)，[guide.css](guide.css) 分别处理浏览器和纸张排版，[guide.js](guide.js) 负责导航、课堂练习、检查表和打印。更新课件或操作说明后，重新生成并检查页数、目录跳转、表格行和页脚。

验证离线版时，把生成的 HTML 单独复制到空目录，断网打开。检查首页和 11 个主题能否跳转、搜索能否定位到「只有 Esc」、报修单是否可复制。打印时核对全册目录和各分册的第一页，避免多出空白页。

课件与白板示例沿用 [3.3 课件图](../assets/readme/3.3-stable/ladder.png) 和 [白板图](../assets/readme/3.3-main/green-board.png)。[figures](figures) 里的五张操作图由 [render_ui](../../rust/examples/render_ui.rs) 按当前代码绘制。在 `rust` 目录运行 `cargo run --locked --example render_ui -- <输出目录>`，核对后按同名替换即可。
