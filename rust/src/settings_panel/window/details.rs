//! One ContentDialog shell for confirmations, the colour draft, process
//! rules, diagnostics and logs. Only the body scrolls; actions stay put.
pub(crate) use super::lists::Lines;
pub(super) use super::picker::colors;
use super::*;
use state::Dialog;

struct Message<'a> {
    title: &'a str,
    body: &'a str,
    detail: &'a str,
    confirm: &'a str,
    safe_default: bool,
}
fn message(app: &App) -> Message<'_> {
    let s = &app.settings_ui;
    let tr = |zh: &'static str, en: &'static str| s.tr(zh, en);
    let (title,body,detail,confirm,safe_default)=match s.dialog{
        Some(dialog @ Dialog::Developer)=>{
            let (body,hint)=developer_notice(rect(app).w<380);
            (tr(dialog.title(),"Open developer options?"),
             tr(body,"If palm detection is too sensitive, writing with a finger may erase ink. A short stroke may be mistaken for a tap that closes pen settings."),
             tr(hint,"Use the reset button to restore a default value."),
             tr(dialog.action(),"Open"),false)
        },
        Some(Dialog::Addins)=>(
            tr("进入加载项设置？","Open WPS add-in settings?"),
            tr("修改登记可能影响翻页和放映同步。WPS 联动正常时，无需修改。","Registration changes can affect slide navigation and syncing. Leave the add-in as it is if slide controls work."),
            tr("如需修改，请先保存课件并完全退出 WPS。","Save your slides and quit WPS completely before making changes."),
            tr("了解风险，继续","Continue"),false),
        Some(Dialog::Register)=>(
            tr("重新登记 WPS 加载项？","Register the WPS add-in again?"),
            tr("请先保存课件并完全退出 WPS。Sidera 会重新写入当前用户的加载项登记，不会修改课件。","Save your slides and quit WPS. Sidera will register the add-in for the current user without changing any presentation files."),
            "",tr("重新登记","Register"),false),
        Some(Dialog::Remove)=>(
            tr("清除 WPS 加载项登记？","Unregister the WPS add-in?"),
            tr("请先保存课件并完全退出 WPS。清除后，工具栏将无法控制放映或同步页码，屏幕批注仍可使用。","Save your slides and exit WPS. Toolbar controls and slide syncing will stop. You can still annotate the screen."),
            tr("重新登记即可恢复联动。课件不会被删除。","Register again to restore the controls. Your presentations will be kept."),tr("清除登记","Unregister"),true),
        Some(Dialog::ClearLogs)=>(
            tr("清空运行日志？","Clear the application log?"),
            tr("已有日志会被删除，无法撤回。诊断功能、批注和个人设置不受影响。","This permanently deletes existing log entries. Diagnostics, annotations and settings are unaffected."),
            "",tr("清空日志","Clear log"),true),
        None if app.confirm_quit=>(
            tr("要退出 Sidera 吗？","Quit Sidera?"),
            tr("未保存的批注将丢失。只想关闭设置时，请使用窗口右上角的关闭按钮。","Unsaved annotations will be lost. Use the window’s close button to close Settings only."),
            "",tr("退出","Quit"),true),
        None if s.picker.is_some()=>(tr("选择主题色","Choose a custom accent color"),"","",tr("应用","Apply"),false),
        None if app.process_block_open=>(tr("进程屏蔽","Process blocking"),"","","",false),
        None=>match s.inspector{
            Inspector::Notice=>(tr("操作结果","Result"),app.diag_text.as_str(),"","",false),
            Inspector::Logs=>(tr("运行日志","Application log"),"","","",false),
            Inspector::Diagnostics=>(tr("系统诊断","System diagnostics"),"","","",false),
        }
    };
    Message { title, body, detail, confirm, safe_default }
}

pub(super) fn modal(v: &mut View) {
    let s = &v.app.settings_ui;
    let p = v.p;
    let out = s.overlay_closing_at > 0;
    let alpha = if out { 1.0 - elapsed(s.overlay_closing_at, EXIT) } else { elapsed(s.overlay_at, FADE) };
    let zoom = if out {
        1.0 + 0.04 * exit(elapsed(s.overlay_closing_at, EXIT))
    } else {
        1.0 + 0.05 * (1.0 - entrance(elapsed(s.overlay_at, ENTER)))
    };
    let background = if s.fluent.replacing && !out { 1.0 } else { alpha };
    v.ctx.fill_round(v.f.bounds, 0.0, alpha_color(background));
    let cmd = message(v.app);
    let process = v.app.process_block_open;
    let reader = v.app.show_diag && s.inspector != Inspector::Notice && s.dialog.is_none();
    let picker = s.picker.is_some();
    let bounds = v.f.bounds;
    let width = if process {
        624
    } else if reader {
        562
    } else if picker {
        426
    } else {
        412
    };
    let width = width.min(bounds.w - 28);
    let pad = if width < 370 {
        17
    } else if process {
        24
    } else {
        25
    };
    let cols = width - pad * 2;
    let heading = wrap(v.fonts, cmd.title, 20.0, cols);
    let first = wrap(v.fonts, cmd.body, 14.0, cols);
    let second = wrap(v.fonts, cmd.detail, 14.0, cols);
    let top = if process { 20 } else { 24 };
    let gap = if process {
        10
    } else if picker {
        18
    } else {
        12
    };
    let intro = top + heading.len() as i32 * 28 + gap;
    let content = if process {
        lists::process_height(v, cols)
    } else if reader {
        426
    } else if picker {
        picker::height(v, cols)
    } else {
        (first.len() + second.len()) as i32 * 21 + if second.is_empty() { 26 } else { 38 }
    };
    let footer = if bounds.h < 440 {
        58
    } else if process || width < 370 {
        66
    } else {
        78
    };
    let total = intro + content;
    let h = (total + footer).min(bounds.h - if bounds.h < 480 { 20 } else { 44 });
    let area = centered(bounds, width, h);
    v.map.modal = Some(area);
    let body = box_at(area.x + 1, area.y + 1, width - 2, h - footer - 1);
    // Keep a usable list in a very short window by scrolling the form above it.
    let flexible = process || reader;
    let list_height = (body.h - intro).max(if process { lists::process_min(v, cols) } else { 116 });
    let extent = if flexible { intro + list_height } else { total };
    let offset = s.fluent.offset(Zone::Dialog).min((extent - body.h - 1).max(0));
    let popup = |v: &mut View| {
        v.shadow(area, true);
        v.ctx.fill_round(area, 8.0, c(p.base));
        v.ctx.fill_round(R { h: body.h + 8, ..area }, 8.0, c(p.dialog));
        v.ctx.fill_round(box_at(area.x + 1, bottom(body), width - 2, 12), 0.0, c(p.base));
        v.ctx.stroke_round(area, 8.0, alpha_black(p.dark), 1.0);
        v.layer(body, 1.0, 1.0, |v| {
            v.zone = Some(Zone::Dialog);
            let mut y = area.y + top - offset;
            let x = area.x + pad;
            for line in &heading {
                v.bold(box_at(x, y, cols, 28), line, 20.0, p.ink);
                y += 28;
            }
            y += gap;
            let block = box_at(x, y, cols, list_height);
            if picker {
                picker::draw(v, block)
            } else if process {
                lists::process(v, block)
            } else if reader {
                lists::inspector(v, block)
            } else {
                v.lines(block, &first, 14.0, 21, p.ink);
                v.lines(R { y: y + first.len() as i32 * 21 + 12, ..block }, &second, 14.0, 21, p.ink);
            }
        });
        v.scrollbar(Zone::Dialog, body, extent - 1, right(body) - 4);
        v.rule(area.x + 1, bottom(body), width - 2);
        let buttons = box_at(area.x + pad, bottom(body) + (footer - 44) / 2, cols, 44);
        let close = v.tr("关闭", "Close");
        if !cmd.confirm.is_empty() {
            let w = (cols - 8) / 2;
            let b = R { w, ..buttons };
            let valid = !picker || s.editor.as_ref().is_none_or(|e| e.error.is_empty());
            v.button(Action::Accept, b, cmd.confirm, !cmd.safe_default, valid);
            v.button(
                Action::Cancel,
                R { x: right(b) + 8, ..b },
                v.tr("取消", "Cancel"),
                cmd.safe_default,
                true,
            );
        } else if reader && s.inspector == Inspector::Logs {
            let b = R { w: (cols - 8) / 2, ..buttons };
            v.button(
                Action::Set(SetHit::ClearLog),
                b,
                v.tr("清空日志", "Clear log"),
                false,
                !v.u().log_empty,
            );
            v.button(Action::Cancel, R { x: right(b) + 8, ..b }, close, true, true);
        } else {
            let w = if process { 110 } else { 167.min(cols) };
            if process {
                let help = v.tr("按进程名或完整路径匹配。", "Match by name or full path.");
                let lines = wrap(v.fonts, help, 12.0, cols - w - 12);
                if lines.len() <= 2 {
                    v.lines(
                        centered(R { w: cols - w - 12, ..buttons }, cols - w - 12, 16 * lines.len() as i32),
                        &lines,
                        12.0,
                        16,
                        p.muted,
                    );
                }
            }
            v.button(Action::Cancel, R { x: right(buttons) - w, w, ..buttons }, close, true, true);
        }
    };
    if alpha < 1.0 || zoom != 1.0 {
        v.layer(inset(area, -35), alpha, zoom, popup)
    } else {
        popup(v)
    }
}
fn alpha_color(a: f32) -> tiny_skia::Color {
    alpha(0, (0.4 * 255.0 * a) as u8)
}
fn alpha_black(dark: bool) -> tiny_skia::Color {
    alpha(0, if dark { 114 } else { 45 })
}

pub(in crate::settings_panel) fn dialog_rect(app: &App) -> R {
    app.settings_ui.fluent.map.borrow().modal.unwrap_or_else(|| centered(rect(app), 1, 1))
}
pub(in crate::settings_panel) fn picker_rect(app: &App) -> R {
    dialog_rect(app)
}
pub(in crate::settings_panel) fn picker_controls(app: &App) -> Vec<(PickerHit, R)> {
    app.settings_ui
        .fluent
        .map
        .borrow()
        .hits
        .iter()
        .filter_map(|h| {
            if let Some(ui::Control::Picker(p)) = h.action.control(app) {
                Some((p, h.visible))
            } else {
                None
            }
        })
        .collect()
}
