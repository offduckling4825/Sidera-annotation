//! The rows, jump targets, bilingual search and help share one catalogue.
use super::*;

type Pair = (&'static str, &'static str);
pub(crate) fn title(tab: Tab) -> Pair {
    match tab {
        Tab::Home => ("主页", "Home"),
        Tab::General => ("常规", "General"),
        Tab::Appearance => ("外观", "Appearance"),
        Tab::Addins => ("加载项", "Add-ins"),
        Tab::Experimental => ("实验性功能", "Experiments"),
        Tab::Developer => ("开发者选项", "Developer options"),
        Tab::About => ("关于", "About"),
    }
}
pub(crate) fn localized(s: &state::State, v: Pair) -> &'static str {
    s.tr(v.0, v.1)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Entry {
    Autostart,
    StartupDelay,
    AutoExpand,
    Renderer,
    Cpu,
    Gpu,
    Process,
    Cache,
    PreviewPages,
    Timer,
    Theme,
    AccentColor,
    Alpha,
    Scale,
    Position,
    Fade,
    Icons,
    Wps,
    Register,
    Remove,
    Window,
    ReduceWait,
    SkipRedraw,
    SmartFade,
    Threshold,
    EraseScale,
    IgnoreTap,
    PenTapTime,
    PenTapFinger,
    PenTapPointer,
    Version,
    Credits,
    License,
    Repository,
    Logs,
    Diagnostics,
    Language,
    Quit,
}
use Entry::*;

pub(crate) fn entries(tab: Tab) -> &'static [Entry] {
    match tab {
        Tab::Home => &[],
        Tab::General => &[
            Autostart,
            StartupDelay,
            AutoExpand,
            Renderer,
            Cpu,
            Gpu,
            Process,
            Cache,
            PreviewPages,
            Timer,
            Language,
            Quit,
        ],
        Tab::Appearance => &[Theme, AccentColor, Alpha, Scale, Position, Fade, Icons],
        Tab::Addins => &[Wps, Register, Remove],
        Tab::Experimental => &[Window, ReduceWait, SkipRedraw, SmartFade],
        Tab::Developer => &[Threshold, EraseScale, IgnoreTap, PenTapTime, PenTapFinger, PenTapPointer],
        Tab::About => &[Version, Credits, License, Repository, Logs, Diagnostics],
    }
}
struct Words {
    names: Pair,
    help: Pair,
    icon: &'static str,
    keywords: &'static str,
}
impl Entry {
    fn words(self) -> Words {
        let (names,help,icon,keywords)=match self{
            Autostart=>(("开机自动启动", "Start Sidera at sign-in"),
                ("登录桌面后启动 Sidera。", "Start Sidera when you sign in."),
                "launch", "自动启动 自启动 开机 登录 launch autostart"),
            StartupDelay=>(("自动启动延迟", "Startup delay"),
                ("5–20 秒", "5–20 seconds"),
                "clock", "开机 延迟 时间 startup"),
            AutoExpand=>(("自动展开时间", "Reopen toolbars after"),
                ("工具栏收起后等待 1–20 分钟，默认 2 分钟。", "Wait 1–20 minutes after collapse. The default is 2 minutes."),
                "clock", "收起 恢复 自动 展开 时间 分钟 重新 collapse reopen"),
            Renderer=>(("显卡渲染", "Current renderer"),
                ("", ""),
                "gpu", "当前显卡 渲染接口 GPU 硬件加速 tiny-skia wgpu OpenGL Vulkan"),
            Cpu=>(("渲染兼容模式", "Use CPU rendering"),
                ("关闭时优先使用显卡，开启后只用 CPU。重启 Sidera 后生效。", "Prefer the GPU when off. Turn on to use only the CPU after restarting Sidera."),
                "gpu", "渲染 软件 加速 cpu"),
            Gpu=>(("渲染后端", "Graphics API"),
                ("当前显卡同时支持 OpenGL 和 Vulkan。", "This device supports both OpenGL and Vulkan."),
                "display", "图形接口 加速 显卡 渲染 硬件 gpu opengl vulkan"),
            Process=>(("进程屏蔽", "Process blocking"),
                ("按进程名或程序路径设置暂停规则。", "Match processes by name or executable path."),
                "pause", "暂停进程 应用 程序 暂停 软件 process suspend"),
            Cache=>(("页面预览缓存", "Page preview cache"),
                ("在内存中保留相邻页的原图，其余页写入 ~/.cache/sidera/pages。", "Keep nearby pages in memory. Other pages are saved in ~/.cache/sidera/pages."),
                "cache", "预览 翻页 缓存 幻灯片 放映 ppt cache"),
            PreviewPages=>(("前后页数", "Pages on each side"),
                ("前后各保留 1–10 页，默认 5 页。", "Keep 1–10 pages on each side, 5 by default."),
                "copy", "翻页 预览页数 缓存 课件 数量 cache"),
            Timer=>(("课堂计时器", "Class timer"),
                ("在左右工具栏底部显示计时器。", "Show a timer on both toolbars."),
                "timer", "计时器 时间 课堂 倒计时 秒表 clock timer"),
            Theme=>(("显示模式", "Color mode"),
                ("浅色、深色或跟随系统。", "Choose light, dark or your system setting."),
                "contrast", "模式 外观 浅色 深色 深浅 亮色 暗色 夜间 跟随系统 dark light mode theme"),
            AccentColor=>(("主题色", "Accent color"),
                ("选择预设颜色或自定义颜色。", "Choose a preset or create a custom color."),
                "accent", "自定义 强调色 主题色 颜色 蓝色 个性化 accent colour"),
            Alpha=>(("工具栏不透明度", "Toolbar opacity"),
                ("12–100%", "12–100%"),
                "opacity", "透明 背景 可见度 transparency"),
            Scale=>(("工具栏大小", "Toolbar size"),
                ("50–140%", "50–140%"),
                "size", "缩放 高度 比例 调整 大小 比例 scale width"),
            Position=>(("工具栏启动位置", "Toolbar starting position"),
                ("0% 靠顶，100% 靠底。拖动屏幕上的工具栏不会改变启动位置。", "0% is the top, 100% the bottom. Moving the toolbar on screen won’t change this setting."),
                "margins", "开机 启动 位置 高度 默认 initial location"),
            Fade=>(("定时淡化工具栏", "Timed toolbar fading"),
                ("放映时，左右工具栏各自闲置 6 秒后整栏变淡。", "During a slide show, each toolbar fades as a whole after 6 seconds of inactivity."),
                "layers", "放映时淡化工具栏 透明 自动消失 翻页 放映 wps ppt pptx fade toolbars during slide shows"),
            Icons=>(("工具栏图标模式", "Show icons only"),
                ("只显示图标，不显示按钮文字。", "Hide the labels under toolbar icons."),
                "grid", "标签 文字 按钮 图标 only"),
            Wps=>(("WPS 联动", "WPS integration"),
                ("始终开启，打开 WPS 演示后自动连接。", "Always on. Connects automatically when you open WPS Presentation."),
                "wpp", "wps 控制翻页 联动 演示文稿 ppt 插件 addin integration"),
            Register=>(("重新登记加载项", "Register the add-in again"),
                ("修复当前用户的 WPS 加载项登记。", "Repair the WPS add-in registration for the current user."),
                "refresh", "wps 故障 修复 联动 加载项 add-in"),
            Remove=>(("清除加载项登记", "Unregister the add-in"),
                ("停止页码同步和放映控制，保留屏幕批注。", "Stop slide controls and page syncing. Screen annotation stays available."),
                "plug", "wps 联动 移除 加载项 插件 取消 注册 add-in"),
            Window=>(("新版设置窗口", "New Settings window"),
                ("下次打开设置时使用独立窗口，支持中英文切换。", "Open Settings in a separate window with Chinese and English support next time."),
                "window", "设置界面 设置窗口 新版 实验 语言 window"),
            ReduceWait=>(("优先响应书写", "Prioritize pen input"),
                ("连续书写时，减少两次处理笔迹之间的等待。", "Reduce the wait between pen updates while writing."),
                "ink", "兼容模式 x11 书写 延迟 跟笔 响应 低延迟 latency"),
            SkipRedraw=>(("减少工具栏重绘", "Reduce toolbar redraws"),
                ("在画布中间书写时，跳过两侧工具栏的重绘。", "Skip toolbar redraws when writing away from the edges."),
                "tools", "兼容模式 x11 重绘 性能 书写 redraw"),
            SmartFade=>(("智能淡化工具栏", "Smart toolbar fading"),
                ("挡住课件的一侧会淡化背景，图标和页码保持清晰。无法判断是否遮挡时，该侧闲置 6 秒后变淡。",
                 "Fade the background on the side covering content. Icons and page numbers stay legible. If coverage is unclear, that side fades after 6 seconds of inactivity."),
                "wpp", "ppt WPS 放映 遮挡 自动透明 左右 分别 工具栏分层透明 fade toolbars over slide content layered transparency"),
            Threshold=>(("手掌识别阈值", "Palm detection threshold"),
                ("触点直径达到这个值时开始擦除。手指书写时如果误擦，可调高这个值。", "Erasing starts at this contact diameter. Increase it if writing with a finger triggers the eraser."),
                "palm", "触摸 手掌 擦除 橡皮擦 识别 直径 阈值 阀值 开发者 palm touch eraser"),
            EraseScale=>(("手掌擦除倍率", "Palm eraser scale"),
                ("按触点直径调整擦除范围，不改变工具栏橡皮擦的大小。", "Multiplies the contact diameter. The toolbar eraser keeps its own size."),
                "erase", "橡皮擦 范围 大小 手掌 掌擦 开发者 eraser palm"),
            IgnoreTap=>(("轻点关闭时不落笔", "Ignore taps that dismiss pen settings"),
                ("画笔面板打开时，轻点画布可关闭面板，不留下墨点。直接拖动仍可书写。", "With pen settings open, tap the canvas to dismiss them without leaving a dot. Drag to write."),
                "touch", "画笔设置 面板 第一笔 墨点 点击 触摸 pen panel touch tap"),
            PenTapTime=>(("轻点时长上限", "Maximum tap duration"),
                ("按住超过这个时长，保留笔迹。", "Hold longer than this to keep the stroke."),
                "timer", "轻点判定 时间 阈值 画笔设置 开发者 tap"),
            PenTapFinger=>(("手指移动容差", "Finger movement limit"),
                ("手指移出此范围，保留整笔。", "Move farther with a finger to keep the stroke."),
                "hand", "手指 轻点判定 画笔设置 开发者 touch tap"),
            PenTapPointer=>(("鼠标与笔移动容差", "Mouse and pen movement limit"),
                ("鼠标或触控笔移出此范围，保留整笔。", "Move farther with a mouse or pen to keep the stroke."),
                "nib", "鼠标 笔 轻点判定 画笔设置 开发者 tap"),
            Version=>(("版本", "Version"),
                ("", ""),
                "about", "3.3 版本 版本号 Sidera 星罗 version"),
            Credits=>(("项目成员", "Credits"),
                ("", ""),
                "about", "作者 团队 顾问 贡献者 Carl_Jin Gary_6Stones ofkuyu"),
            License=>(("开源许可", "License"),
                ("Copyright © 2026 Carl_Jin · 本软件不提供担保。", "Copyright © 2026 Carl_Jin · This software comes without warranty."),
                "shield", "GNU GPL v3 版权 许可协议 开源 license warranty copyright"),
            Repository=>(("项目仓库", "Project repository"),
                (state::repository_slug(), state::repository_slug()),
                "code", "项目地址 github 源码 项目仓库 仓库 项目主页 source code repository"),
            Logs=>(("运行日志", "Application log"),
                ("查看最近 400 行记录，或清空日志。", "View the last 400 lines or clear the log."),
                "file", "运行日志 日志记录 打开 清空日志 清除 删除 logs log file clear debug"),
            Diagnostics=>(("系统诊断", "System diagnostics"),
                ("查看系统、显示、渲染和 WPS 连接信息。", "View system, display, rendering and WPS details."),
                "sys", "系统信息 系统诊断 屏幕 分辨率 后端 快捷键 缩放 诊断信息 diagnostics Linux system information display"),
            Language=>(("设置语言", "Settings language"),
                ("只改变设置界面。工具栏、白板和通知仍使用原来的语言。", "Only Settings changes language. Toolbars, the whiteboard and notifications are unchanged."),
                "lang2", "中文 简体中文 英文 英语 English Chinese language 显示 语言"),
            Quit=>(("退出 Sidera", "Quit Sidera"),
                ("", ""),
                "quit", "退出 星罗 关闭应用 exit quit Sidera"),
        };
        Words { names, help, icon, keywords }
    }
    pub(crate) fn tab(self) -> Tab {
        Tab::ALL.into_iter().find(|&t| entries(t).contains(&self)).expect("settings category")
    }
    pub(super) fn icon(self) -> &'static str {
        self.words().icon
    }
    pub(super) fn label(self, s: &state::State) -> &'static str {
        localized(s, self.words().names)
    }
    pub(super) fn help(self, s: &state::State) -> &'static str {
        localized(s, self.words().help)
    }
    pub(crate) fn slider(self) -> Option<SliderId> {
        Some(match self {
            Alpha => SliderId::Alpha,
            Scale => SliderId::Scale,
            Position => SliderId::Position,
            StartupDelay => SliderId::StartupDelay,
            AutoExpand => SliderId::AutoExpand,
            PreviewPages => SliderId::PreviewPages,
            Threshold => SliderId::Threshold,
            EraseScale => SliderId::EraseScale,
            PenTapTime => SliderId::PenTapTime,
            PenTapFinger => SliderId::PenTapFinger,
            PenTapPointer => SliderId::PenTapPointer,
            _ => return None,
        })
    }
    pub(super) fn toggle(self, app: &App) -> Option<(SetHit, bool)> {
        use SetHit as H;
        Some(match self {
            Autostart => (H::Autostart, app.settings_ui.autostart),
            Cpu => (H::GpuRender, app.render_compat),
            Cache => (H::PreviewCache, app.preview_cache_enabled),
            Timer => (H::ClassroomTimer, app.classroom_timer_enabled),
            Icons => (H::ToolbarIconsOnly, app.toolbar_icons_only),
            Fade => (H::FadeToolbarDuringShow, app.toolbar_fade == ToolbarFade::Timed),
            Window => (H::SettingsWindow, app.settings_ui.preferences.enabled),
            SmartFade => (H::SmartToolbarFade, app.toolbar_fade == ToolbarFade::Smart),
            ReduceWait => (H::X11ReduceWait, app.x11_writing.reduce_wait),
            SkipRedraw => (H::X11SkipToolbarRedraw, app.x11_writing.skip_toolbar_redraw),
            IgnoreTap => (H::PenTapEnabled, app.pen_tap.enabled),
            _ => return None,
        })
    }
    pub(crate) fn available(self, app: &App) -> bool {
        match self {
            PenTapTime | PenTapFinger | PenTapPointer => app.pen_tap.enabled,
            Gpu => both_backends(app),
            ReduceWait | SkipRedraw => cfg!(unix),
            _ => true,
        }
    }
}
fn normalize(text: &str) -> String {
    text.chars().filter(|ch| ch.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}
pub(crate) fn matches(app: &App) -> Vec<Entry> {
    let s = &app.settings_ui;
    let query = normalize(&s.fluent.query);
    if query.is_empty() {
        return vec![];
    }
    let mut results = vec![];
    for tab in Tab::ALL {
        let group = title(tab);
        for &e in entries(tab) {
            if !e.available(app) {
                continue;
            }
            let w = e.words();
            let other = if s.english() { w.names.0 } else { w.names.1 };
            let items = [e.label(s), other, w.keywords, group.0, group.1, w.help.0, w.help.1];
            if let Some(rank) = items.iter().position(|v| normalize(v).contains(&query)) {
                let rank = if normalize(items[0]) == query { 0 } else { rank + 1 };
                results.push((rank, e))
            }
        }
    }
    results.sort_by_key(|r| r.0);
    results.into_iter().take(5).map(|(_, e)| e).collect()
}
