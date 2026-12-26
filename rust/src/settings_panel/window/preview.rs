//! Desktop placement trial. The settings surface is hidden while this is
//! active. Paint the real sidebars with a translation, leaving the saved
//! position, live anchor, selected tool and clear/undo history untouched.
use super::*;

#[derive(Clone, Copy)]
pub(crate) struct Desktop {
    pub rails: [R; 2],
    pub travel: i32,
    pub panel: R,
    pub slider: R,
    pub apply: R,
    pub cancel: R,
}
impl Desktop {
    pub(crate) fn new(app: &App) -> Option<Self> {
        if !app.settings_ui.modern {
            return None;
        }
        let percent = app.settings_ui.fluent.position?;
        let width = app.sb_width();
        let height = app.sb_height();
        let travel = (app.screen_h - height).max(0);
        let y = ((i64::from(travel) * i64::from(percent) + 50) / 100) as i32;
        let rails = [app.sb_x_left(), app.sb_x_right()].map(|x| box_at(x, y, width, height));
        let w = (app.screen_w - 2 * width - 40).clamp(200, 520);
        let h = if w < 341 && app.settings_ui.english() {
            199
        } else if w < 416 {
            178
        } else {
            155
        };
        let panel = box_at((app.screen_w - w) / 2, ((app.screen_h - h) / 2).max(0), w, h);
        let by = bottom(panel) - 56;
        let slider = box_at(panel.x + 54, by - 54, w - 108, 42);
        let bw = (panel.w - 42) / 2;
        let apply = box_at(panel.x + 17, by, bw, 44);
        let cancel = R { x: right(apply) + 8, ..apply };
        Some(Self { rails, travel, panel, slider, apply, cancel })
    }
    pub(crate) fn hit(self, x: i32, y: i32) -> Option<Hit> {
        let pairs = [
            (Action::Accept, self.apply),
            (Action::Cancel, self.cancel),
            (Action::Position, self.slider),
            (Action::DragSample(false), inset(self.rails[0], -6)),
            (Action::DragSample(true), inset(self.rails[1], -6)),
        ];
        pairs.into_iter().find_map(|(action, r)| {
            r.contains(x, y).then_some(Hit { action, rect: r, visible: r, zone: None })
        })
    }
    pub(crate) fn regions(self) -> [R; 3] {
        [inset(self.rails[0], -6), inset(self.rails[1], -6), self.panel]
    }
}
pub(crate) fn draw(app: &App, fonts: &Fonts, ctx: &mut Ctx, dirty: R) {
    let Some(d) = Desktop::new(app) else { return };
    for (i, r) in d.rails.into_iter().enumerate() {
        if intersect(dirty, inset(r, -3)).is_some() {
            ui::draw_settings_sidebar(app, fonts, ctx, i == 1, r)
        }
    }
    if intersect(dirty, inset(d.panel, -18)).is_none() {
        return;
    }
    let mut map = Regions::default();
    let mut v = View::desktop(app, fonts, ctx, &mut map);
    let p = v.p;
    let panel = d.panel;
    let pos = app.settings_ui.fluent.position.unwrap_or(50);
    let label = if panel.w < 340 {
        v.tr("拖动任一侧工具栏调整启动位置", "Drag either toolbar to set its starting position")
    } else {
        v.tr("上下拖动任一侧工具栏，调整启动位置", "Drag either toolbar to set its starting position")
    };
    let label = if panel.w < 340 && v.s().english() { "Drag either toolbar up or down" } else { label };
    let lines = wrap(fonts, label, 14.0, panel.w - 92);
    v.shadow(panel, false);
    v.ctx.fill_round(panel, 8.0, c(p.dialog));
    v.ctx.stroke_round(panel, 8.0, p.line(), 1.0);
    v.lines(box_at(panel.x + 19, panel.y + 17, panel.w - 92, 42), &lines, 14.0, 19, p.ink);
    v.bold(box_at(right(panel) - 68, panel.y + 11, 62, 30), &format!("{pos}%"), 17.0, p.accent);
    v.center(R { x: panel.x + 10, w: 42, ..d.slider }, "0%", 12.0, p.muted);
    v.center(R { x: right(d.slider) + 1, w: 46, ..d.slider }, "100%", 12.0, p.muted);
    v.slider(Action::Position, d.slider, pos as f32 / 100.0);
    v.rule(panel.x + 1, d.apply.y - 5, panel.w - 2);
    v.button(Action::Accept, d.apply, v.tr("应用", "Apply"), true, true);
    v.button(Action::Cancel, d.cancel, v.tr("取消", "Cancel"), false, true);
}
