// ============================================================
// Sidera联动桥（加载项内运行）
//   · 监听 WPS 放映事件 → 上报批注 app (127.0.0.1:16666 /push)
//   · 轮询 /poll 取 START/NEXT/PREV/EXIT/GOTO，通过 WPS 接口执行
// 配合 app 的“WPS 联动”使用：批注缓存按真实页号驱动，
// 页内动画步不动批注。
// ============================================================
var BRIDGE_URL = 'http://127.0.0.1:16666';
var BRIDGE_START_COMMAND = 'SlideShowFromCurrent';
// false = 默认低负载模式：只读 pos/click、只执行 NEXT/PREV。
// 测试模式由 Sidera 的 /config 打开，额外提供页码、跳页和开始放映。
var BRIDGE_FULL = window._sideraFullMode === true;
var BRIDGE_MODE_LOCKED = typeof window._sideraFullMode === 'boolean';
var BRIDGE_SSE_OPEN = false;
var BRIDGE_SSE = null;
var BRIDGE_WS = window._sideraWs || null;
var BRIDGE_WS_OPEN = window._sideraWsOpen === true;
var BRIDGE_CHANNEL = window._sideraChannel || 'none';

function OnAddinLoad(ribbonUI) {
    var app = bridgeApplication()
    // Some WPS hosts expose a ribbonUI property whose getter or setter throws.
    // The optional ribbon reference must not prevent slideshow synchronization.
    try {
        if (ribbonUI && app && typeof app.ribbonUI != 'object') app.ribbonUI = ribbonUI
    } catch (e) {}
    startBridge()
    return true
}

function OnSaPing() {
    var finished = false
    function finish(online) {
        if (finished) return
        finished = true
        clearTimeout(timer)
        alert(online ? '已连接 Sidera' : '未连接，请先打开 Sidera。')
    }
    var timer = setTimeout(function () { finish(false) }, 3000)
    bridgeFetch('/hello?m=health-check', function () { finish(false) }, null,
                function (text) { finish(text === 'OK sidera') })
    return true
}

function bridgeApplication() {
    try {
        if (window.Application) return window.Application
        if (window.wps && typeof window.wps.WppApplication == 'function')
            return window.wps.WppApplication()
        return window.wps ? window.wps.Application : null
    } catch (e) { return null }
}
function bridgeShowContext() {
    try {
        var app = bridgeApplication()
        if (!app) return null
        var a = app.ActivePresentation
        if (!a && app.Presentations && app.Presentations.Count > 0)
            a = app.Presentations.Item(1)
        var sw = a ? a.SlideShowWindow : null
        if (sw) return { window: sw, presentation: a }
        if (app.SlideShowWindows && app.SlideShowWindows.Count > 0) {
            sw = app.SlideShowWindows.Item(1)
            var deck = null
            try { deck = sw.Presentation } catch (e) {}
            return { window: sw, presentation: deck }
        }
        return null
    } catch (e) { return null }
}
function bridgeView() {
    try {
        var context = bridgeShowContext()
        return context ? context.window.View : null
    } catch (e) { return null }
}
function bridgeHash(text) {
    var hash = 2166136261
    for (var i = 0; i < text.length; i++) {
        hash ^= text.charCodeAt(i)
        hash = Math.imul ? Math.imul(hash, 16777619) : (hash * 16777619)
    }
    return (hash >>> 0) % 2147483646 + 1
}
function bridgeDocumentId(context, state) {
    try {
        var app = bridgeApplication()
        var deck = context ? context.presentation : app && app.ActivePresentation
        var name = deck && String(deck.FullName || deck.Name || '')
        if (!name) return -1
        // Reuse the value already read for the fingerprint. Never send a
        // directory, a cloud URL or the editor's active document name.
        if (context && state) {
            var leaf = name
            if (/^[a-z]+:\/\//i.test(leaf)) {
                leaf = leaf.split(/[?#]/)[0].split('/').pop()
                try { leaf = decodeURIComponent(leaf) } catch (e) {}
            }
            state.file = leaf.split(/[\\/]/).pop()
        }
        return bridgeHash(name + '\n' + (context ? 'show' : 'edit'))
    } catch (e) { return -1 }
}
var _lastShowPage = window._sideraLastShowPage || (window._sideraLastShowPage = -1)
var _lastShowTotal = window._sideraLastShowTotal || (window._sideraLastShowTotal = -1)
var _lastShowPageAt = window._sideraLastShowPageAt || 0
var _lastPagePos = -1
var _lastSlideIndex = -1
var _pageStaleCount = 0

function bridgePageState(context, view) {
    var result = { page: -1, total: -1 }
    function positive(value) {
        var n = Number(value)
        return isFinite(n) && n > 0 && n <= 2147483647 && Math.floor(n) === n ? n : -1
    }
    try {
        var app = bridgeApplication()
        var deck = context ? context.presentation : app && app.ActivePresentation
        if (!deck) return result
        try {
            var count = Number(deck.Slides.Count)
            if (count === 0) return result
            result.total = positive(count)
        } catch (e) {}
        // Use the actual deck index, not the order within a custom slideshow.
        try {
            var current = view || (!context && app.ActiveWindow && app.ActiveWindow.View)
            var slideIndex = positive(current && current.Slide && current.Slide.SlideIndex)
            var rawPos = positive(view && view.CurrentShowPosition)
            var namedShow = !!(view && view.IsNamedShow)
            if (slideIndex > 0) {
                // Some WPS advanced/presenter windows keep returning the old
                // SlideIndex while CurrentShowPosition advances. Only use the
                // show position as a fallback for a full (non-named) deck.
                if (!namedShow && rawPos > 0 && _lastPagePos > 0 && rawPos !== _lastPagePos
                    && slideIndex === _lastSlideIndex) {
                    _pageStaleCount++
                } else {
                    _pageStaleCount = 0
                }
                result.page = (!namedShow && _pageStaleCount >= 2) ? rawPos : slideIndex
                _lastPagePos = rawPos
                _lastSlideIndex = slideIndex
            } else {
                result.page = -1
            }
        } catch (e) {}
        if (result.total > 0 && result.page > result.total) result.page = -1
    } catch (e) {}
    return result
}
var _lastShowPos = window._sideraLastShowPos || (window._sideraLastShowPos = -1)
var _lastShowAt = window._sideraLastShowAt || 0
function bridgeState(allowEnd) {
    var hold = allowEnd === false
    var st = { pos: -1, click: -1, ready: 0, page: -1, total: -1, jump: 0, deck: -1, doc: -1 }
    try {
        var context = bridgeShowContext()
        st.doc = bridgeDocumentId(context, st)
        var v = context ? context.window.View : null
        if (v) {
            try {
                var raw = Number(v.CurrentShowPosition)
                if (isFinite(raw) && raw > 0) {
                    st.pos = raw
                    _lastShowPos = raw
                    _lastShowAt = Date.now()
                } else if (!hold || _lastShowPos < 1 || Date.now() - _lastShowAt > 2500) {
                    st.pos = isFinite(raw) ? raw : -1
                } else {
                    st.pos = _lastShowPos
                }
                st.click = (typeof v.GetClickIndex == 'function') ? v.GetClickIndex() : -1
            } catch (e) {}
        } else if (hold && _lastShowPos > 0 && Date.now() - _lastShowAt <= 2500) {
            // WPS briefly drops SlideShowWindow during transitions; reporting
            // -1 immediately made the toolbar flap between Start and End.
            st.pos = _lastShowPos
        }
        if (st.pos < 1 && _geometry) bridgeResetGeometry()
        if (v && st.pos > 0) {
            try {
                var pointer = Number(v.PointerType)
                if (isFinite(pointer) && window._sideraPointerBaseline === undefined)
                    window._sideraPointerBaseline = pointer
            } catch (e) {}
        }
        if (!BRIDGE_FULL) { return st }
        var pages
        if (v) {
            pages = bridgePageState(context, v)
        } else if (hold && _lastShowPage > 0 && Date.now() - _lastShowPageAt <= 2500) {
            pages = { page: _lastShowPage, total: _lastShowTotal }
        } else {
            pages = bridgePageState(null, null)
        }
        st.page = pages.page; st.total = pages.total
        if (st.page > 0) {
            _lastShowPage = st.page
            _lastShowTotal = st.total
            _lastShowPageAt = Date.now()
        }
        var jump = bridgeJumpTarget(context, pages)
        if (jump) { st.jump = 1; st.deck = jump.epoch }
        if (!v) {
            st.ready = st.pos > 0 ? 0 : (bridgeStartTarget() ? 1 : 0)
            return st
        }
    } catch (e) {}
    return st
}
function bridgeSyncConfig() {
    if (BRIDGE_MODE_LOCKED) return
    bridgeFetch('/config', null, null, function (text) {
        var full = text === 'mode=full'
        if (full === BRIDGE_FULL) return
        BRIDGE_FULL = full
        // Force the next state push to report the new field set.
        _lastState.pos = -2; _lastState.click = -2; _lastState.page = -2
        _lastState.total = -2; _lastState.jump = -2; _lastState.deck = -2; _lastState.doc = -2
        bridgePushIfChanged()
    })
}
function bridgeJumpTarget(context, pages) {
    try {
        var app = bridgeApplication()
        context = context || bridgeShowContext()
        var deck = context ? context.presentation : app && app.ActivePresentation
        var view = context ? context.window.View : app && app.ActiveWindow && app.ActiveWindow.View
        if (!deck || !view || typeof view.GotoSlide !== 'function') return null
        pages = pages || bridgePageState(context, context ? view : null)
        if (!(pages.page > 0 && pages.total >= pages.page)) return null
        var name = String(deck.FullName || deck.Name || '')
        if (!name) return null
        // Bind a queued jump to the active document and editing/showing session.
        // A replacement document must not receive an old wheel selection.
        var key = name + '\n' + pages.total + '\n' + (context ? 'show' : 'edit')
        var identity = window._sideraDeckIdentity
        if (!identity || identity.key !== key) {
            identity = { key: key, epoch: bridgeHash(key) }
            window._sideraDeckIdentity = identity
        }
        return { view: view, total: pages.total, epoch: identity.epoch }
    } catch (e) { return null }
}
function bridgeStartTarget() {
    try {
        var app = bridgeApplication()
        // 只启动当前文档；没有活动文档时不猜测列表里的第一份文件。
        var presentation = app && app.ActivePresentation
        if (!presentation || !presentation.Slides || !(Number(presentation.Slides.Count) > 0)) return null
        if (app.SlideShowWindows && app.SlideShowWindows.Count > 0) return null
        var bars = app.CommandBars
        if (!bars || typeof bars.ExecuteMso != 'function') return null
        if (typeof bars.GetEnabledMso == 'function' && !bars.GetEnabledMso(BRIDGE_START_COMMAND)) return null
        return bars
    } catch (e) { return null }
}
function bridgeStream() {
    var stream = window._sideraRequestStream
    if (!stream) stream = window._sideraRequestStream = {
        id: Date.now().toString(36) + '-' + Math.random().toString(36).slice(2), sequence: 0 }
    return stream
}
function bridgeStateMessage(name, st, toolbar) {
    var message = 'EVENT ' + name + ' pos=' + st.pos + ' click=' + st.click + ' ready=' + st.ready
    if (st.page > 0 || st.total > 0) message += ' page=' + st.page + ' total=' + st.total
    if (st.jump === 1 && st.deck > 0) message += ' jump=1 deck=' + st.deck
    if (st.doc > 0) message += ' doc=' + st.doc
    if (st.pos > 0 && st.file && name !== 'SlideShowEnd') {
        // A malformed UTF-16 name must not prevent the page event.
        try {
            var encoded = encodeURIComponent(st.file)
            if (encoded.length <= 3072) message += ' file=' + encoded
        } catch (e) {}
    }
    if (toolbar) message += ' nav=toolbar'
    // Identify this add-in instance so multiple WPS windows can be told apart.
    message += ' sid=' + encodeURIComponent(bridgeStream().id)
    return message
}
function bridgeFetch(path, onResult, signal, onText) {
    try {
        if (/^\/(push|poll)\?/.test(path)) {
            var stream = bridgeStream()
            path += '&sid=' + encodeURIComponent(stream.id) + '&seq=' + (++stream.sequence)
        }
        var options = { cache: 'no-store' }
        if (signal) options.signal = signal
        fetch(BRIDGE_URL + path, options)
            .then(function (r) {
                if (!r.ok) throw new Error('Bridge HTTP request failed')
                return r.text()
            })
            .then(function (t) {
                var c = (t || '').trim()
                if (onText) onText(c)
                else if (onResult) onResult(c === 'OK')
                else if (path.split('?')[0] === '/poll' && c) bridgeCmd(c)
            })
            .catch(function () { if (onResult) onResult(false) })
    } catch (e) { if (onResult) onResult(false) }
}
function bridgePointerBaseline() {
    var baseline = window._sideraPointerBaseline
    if (typeof baseline === 'number' && isFinite(baseline)) return baseline
    // Prefer WPS enum constants when the JS API exposes them.
    try {
        var types = window.wps && window.wps.PpSlideShowPointerType
        if (types && isFinite(Number(types.ppSlideShowPointerArrow)))
            return Number(types.ppSlideShowPointerArrow)
    } catch (e) {}
    try {
        var app = bridgeApplication()
        if (app && isFinite(Number(app.ppSlideShowPointerArrow)))
            return Number(app.ppSlideShowPointerArrow)
    } catch (e) {}
    // PowerPoint-compatible value; used only if no baseline was recorded.
    return 1
}
function bridgeSetPointerArrow(view) {
    var target = bridgePointerBaseline()
    try {
        view.PointerType = target
    } catch (e) {
        bridgeChannelLog('CURSOR failed')
        return false
    }
    // WPS may handle the physical shortcut after this command; settle again.
    setTimeout(function () {
        try {
            var current = bridgeView()
            if (current) current.PointerType = target
        } catch (e) {}
    }, 140)
    bridgeChannelLog('CURSOR ' + target)
    return true
}
// WPS 可能在 Next/Previous 返回前同步触发多个事件。只在调用期间暂存，
// 不把来源留给稍后的轮询，否则页内动画后的键盘翻页也会被当作侧栏操作。
var _navigationEvents = null
function bridgeNavigate(view, cmd) {
    var before = bridgeState()
    var events = [], after = null
    _navigationEvents = events
    try {
        if (cmd === 'NEXT') view.Next()
        else view.Previous()
        after = bridgeState()
        bridgeSend('COMMAND_OK ' + cmd)
    } finally {
        _navigationEvents = null
        var changed = after && before.pos > 0 && after.pos > 0 && before.pos !== after.pos
            && before.deck === after.deck && !events.some(function (ev) {
                return ev.name === 'SlideShowBegin' || ev.name === 'SlideShowEnd'
            })
        var reported = false
        events.forEach(function (ev) {
            var toolbar = changed && ev.state.pos === after.pos
            if (toolbar) reported = true
            bridgeSend(bridgeStateMessage(ev.name, ev.state, toolbar))
        })
        // Previous 有时只上报旧页码，甚至没有回调。直接发送已确认的新位置。
        if (changed && !reported) bridgeSend(bridgeStateMessage('SlideShowState', after, true))
    }
}
// Keep only numbers and rectangles between steps. Retaining WPS proxy
// objects here can keep a closed presentation alive.
var _geometry = null
function bridgeResetGeometry() {
    _geometry = null
    window._sideraLayoutJob = null
}
function bridgeGeometryCache(doc) {
    var sid = bridgeStream().id
    if (!_geometry || doc <= 0 || _geometry.doc !== doc || _geometry.sid !== sid)
        _geometry = {doc:doc, sid:sid, layers:[], sequences:[]}
    return _geometry
}
function bridgeCached(items, key) {
    if (!key) return null
    for (var i = 0; i < items.length; i++) {
        var entry = items[i]
        if (entry.key === key && Date.now() - entry.at < 10000) return entry.value
    }
    return null
}
function bridgeStore(items, key, value, limit) {
    if (!key) return
    for (var i = items.length - 1; i >= 0; --i)
        if (items[i].key === key || Date.now() - items[i].at >= 10000) items.splice(i,1)
    if (items.length >= limit) items.shift()
    items.push({key:key, at:Date.now(), value:value})
}

// WPP exposes MsoAnimEffect numbers here, not the preset ids in a PPTX.
// Classify by the effect on the footprint after playback. A colour change
// never counts as an entrance, and a movie command never hides its poster.
function bridgeEffectClass(kind, media) {
    if (!Number.isInteger(kind)) return 'unknown'
    if (media && (kind === 83 || kind === 84 || kind === 85 || kind === 150)) return 'media'
    if (kind === 11 || kind === 28) return 'transient' // Flash Once, Credits
    if (kind >= 1 && kind <= 53) return 'build'
    if (kind >= 86 && kind <= 149) return 'path'
    if (kind === 54 || kind === 56 || kind === 60 || (kind >= 63 && kind <= 76)
        || kind === 78 || kind === 80 || kind === 82) return 'paint'
    if (kind >= 54 && kind <= 82) return 'transform'
    return 'unknown'
}

// Accept a single relative motion with an explicit origin. For a cubic Bézier,
// the control hull bounds the sweep. Absolute paths and combined transforms
// cannot safely be projected from the design-time shape alone.
function bridgeMotion(effect) {
    var behaviors = effect.Behaviors
    if (!behaviors || behaviors.Count !== 1) return
    var item = behaviors.Item(1)
    if (item.Type !== 1) return
    var relative = effect.EffectParameters.Relative
    if (relative !== -1 && relative !== true && relative !== 1) return
    var path = item.MotionEffect.Path
    if (typeof path !== 'string' || path.length > 4096) return
    var parts = path.trim().split(/[\s,]+/)
    if (parts.length < 7 || parts.shift() !== 'M' || +parts.shift() !== 0 || +parts.shift() !== 0
        || parts.pop() !== 'E') return
    var p = {x:0,y:0,l:0,r:0,t:0,b:0}
    for (var i=0; i<parts.length;) {
        var op = parts[i++]
        if (op === 'Z' && i === parts.length) { p.x = p.y = 0; break }
        if (op !== 'L' && op !== 'C') return
        for (var n = op === 'C' ? 3 : 1; n; --n) {
            p.x = +parts[i++]; p.y = +parts[i++]
            if (!(Math.abs(p.x) <= 4 && Math.abs(p.y) <= 4)) return
            p.l = Math.min(p.l,p.x); p.r = Math.max(p.r,p.x)
            p.t = Math.min(p.t,p.y); p.b = Math.max(p.b,p.y)
        }
    }
    return p
}

// On some WPP versions an automatic opening group consumes click 1. Others
// count only actual page clicks. Never shift the following groups by guessing.
function bridgeSchedule(plan, clicks) {
    var manual = 0, step = 0, start = 0, end = 0
    plan.forEach(function (e) { if (e.trigger === 1) ++manual })
    if (manual + 1 === clicks && (plan[0].trigger === 2 || plan[0].trigger === 3)) step = 1
    plan.forEach(function (e) {
        if (e.trigger === 1) { ++step; start = end = 0 }
        else if (e.trigger === 3) start = end
        else if (e.trigger !== 2) e.independent = true
        e.step = step
        e.start = start += e.delay
        e.end = start + e.duration
        end = Math.max(end, e.end)
    })
    return step === clicks
}

// A list of non-overlapping [start,end) intervals within the requested click.
// End 0 is open. Replaying from the original state handles backsteps, skipped
// clicks and repeated entrances without keeping live WPS objects in the cache.
function bridgeWindows(events, click) {
    var initial, changes = [], modified = false, ranges = []
    function change(step, time, show) {
        if (step <= click) changes.push({step:step, time:time, show:show, order:changes.length})
    }
    for (var i = 0; i < events.length; ++i) {
        var e = events[i]
        if (e.independent || e.type === 'unknown') return null
        if (e.type === 'build' || e.type === 'transient') {
            if (initial === undefined) initial = e.exit
            if (!e.exit) change(e.step, e.start, true)
            if (e.exit || e.type === 'transient' || e.rewind) change(e.step, e.end, e.exit && e.rewind)
        } else if (e.type === 'transform' || e.type === 'path') {
            if (e.step <= click && !(e.rewind && e.step < click)) modified = true
        }
        if (e.after === 2) change(e.step, e.end, false)
        if (e.after === 3) change(e.step + 1, 0, false)
    }
    changes.sort(function (a,b) { return a.step - b.step || a.time - b.time || a.order - b.order })
    var visible = initial !== false
    var from = 0
    for (var j = 0; j < changes.length; ++j) {
        var c = changes[j], at = c.step < click ? 0 : c.time
        if (!Number.isFinite(at) || at < 0 || at > 600000) return null
        if (visible === c.show) continue
        if (visible && from < at) ranges.push([from,at])
        if (c.show) from = at
        visible = c.show
    }
    if (visible) ranges.push([from,0])
    return modified && ranges.length ? null : ranges
}

function bridgeOverlap(a,b) {
    if (!a || !b) return null
    var spans = [], i = 0, j = 0
    while (i < a.length && j < b.length) {
        var start = Math.max(a[i][0], b[j][0])
        var x = a[i][1] || Infinity, y = b[j][1] || Infinity
        var end = Math.min(x,y)
        if (start < end) spans.push([start,end === Infinity ? 0 : end])
        if (x <= y) ++i
        if (y <= x) ++j
    }
    return spans
}

// Only a LAYOUT request from Sidera may read geometry. Keep these reads out
// of navigation callbacks, command acknowledgements and the /push sequence.
function bridgeReadLayout(cmd) {
    var match = /^LAYOUT (\d{1,20}) (\d+) (-?\d+) (-?\d+) (-?\d+)(?: ([0-9a-f]{32}))?$/.exec(cmd)
    if (!match) return
    var id = match[1], pos = +match[2], page = +match[3], click = +match[4], doc = +match[5]
    var job = {}, started = Date.now(), cache = bridgeGeometryCache(doc)
    window._sideraLayoutJob = job
    var width, height, index, stack = [], boxes = [], count = 0, inheritedCount = 0, background = false
    var nextEffect, misses = 0, pictureSlot = 0, layers = [], layerKey = null, lastCheck = 0
    var nextLine, lineBudget = 32, refinements = []
    var backdropRGB
    var effects = Object.create(null), uncertain = Object.create(null), unbounded = false
    var motions = Object.create(null)
    var always = [[0,0]], paragraphBudget = 64
    function finish(data) {
        if (window._sideraLayoutJob !== job) return
        window._sideraLayoutJob = null
        bridgeFetch('/layout?sid=' + encodeURIComponent(bridgeStream().id) + '&id=' + id
            + '&data=' + (data && data.length <= 3800 ? data : 'unknown'))
    }
    function check(ok) { if (!ok) throw new Error('Layout unavailable') }
    function number(n) { return typeof n === 'number' && isFinite(n) }
    function off(flag) { return flag === 0 || flag === false }
    function optional(get) { try { return get() } catch (e) { return undefined } }
    function active() {
        var ctx = bridgeShowContext()
        var view = ctx && ctx.window && ctx.window.View
        if (!view || !ctx.presentation) return null
        check(Number(view.CurrentShowPosition) === pos && (doc <= 0 || bridgeDocumentId(ctx) === doc))
        if (click >= 0) check(Number(view.GetClickIndex()) === click)
        var slide = view.Slide
        if (!slide) return null
        var current = Number(slide.SlideIndex)
        check(current > 0 && (page <= 0 || page === current) && (!index || index === current))
        index = current
        return { view: view, slide: slide, setup: ctx.presentation.PageSetup }
    }

    // Only primitive values enter the short-lived plan cache.
    function readEffect(effect) {
        var shape = effect.Shape, target = shape.Id
        check(Number.isInteger(target) && target > 0)
        var kind = optional(function () { return effect.EffectType })
        var type = bridgeEffectClass(kind, (kind >= 83 && kind <= 85 || kind === 150) && shape.Type === 16)
        var motion = (type === 'path' || kind === 0) && optional(function () { return bridgeMotion(effect) })
        if (motion) type = 'path'
        var timing = optional(function () { return effect.Timing })
        var trigger = optional(function () { return timing.TriggerType })
        var delay = optional(function () { return timing.TriggerDelayTime })
        var duration = optional(function () { return timing.Duration })
        var repeats = optional(function () { return timing.RepeatCount })
        var repeatTime = optional(function () { return timing.RepeatDuration })
        var reverse = optional(function () { return timing.AutoReverse })
        var rewind = optional(function () { return timing.RewindAtEnd })
        var after = optional(function () { return effect.EffectInformation.AfterEffect })
        var exit = optional(function () { return effect.Exit })
        // WPP throws for Paragraph on a whole-object build.
        var paragraph = type !== 'media' && optional(function () { return effect.Paragraph })
        if ((type === 'build' || type === 'transient') && !off(exit)
            && exit !== -1 && exit !== 1 && exit !== true) type = 'unknown'
        if (after < 0 || (paragraph && (!Number.isInteger(paragraph) || paragraph < 0))) type = 'unknown'
        var ms = number(duration) && duration >= 0 ? duration * 1000 : 0
        if (repeats > 1) ms *= repeats
        if (reverse) ms *= 2
        if (repeatTime > 0) ms = repeatTime * 1000
        if (ms <= 0 && (type === 'transient' || after === 2 || rewind || reverse)) type = 'unknown'
        return { target:target, type:type, trigger:trigger, paragraph:paragraph || 0, motion:motion,
            exit:!off(exit), after:after, rewind:!!(rewind || reverse),
            delay:delay == null ? 0 : Math.round(delay*1000), duration:Math.round(ms) }
    }

    function applyEffects(plan, clicks) {
        var valid = bridgeSchedule(plan, clicks) && click >= 0 && click <= clicks
        plan.forEach(function (e) {
            if (e.type === 'media' || (e.type === 'paint' && !e.after)) return
            var target = e.target
            if (e.type === 'path') {
                if (valid && !e.independent && (e.step > click || (e.rewind && e.step < click))) return
                if (valid && !e.independent && e.motion && !e.paragraph && !e.after && !motions[target]
                    && e.start >= 0 && e.end <= 600000) {
                    motions[target] = e
                    return
                }
                unbounded = true
            }
            if (!valid || e.independent) { uncertain[target] = true; return }
            var tracks = effects[target] || (effects[target] = Object.create(null))
            var track = tracks[e.paragraph] || (tracks[e.paragraph] = [])
            track.push(e)
        })
        Object.keys(effects).forEach(function (id) {
            var tracks = effects[id]
            Object.keys(tracks).forEach(function (p) { tracks[p] = bridgeWindows(tracks[p], click) })
        })
    }

    function effectReader(view, slide) {
        var clicks = optional(function () { return view.GetClickCount() })
        var timeline = optional(function () { return slide.TimeLine })
        var triggers = optional(function () { return timeline.InteractiveSequences })
        var groups = optional(function () { return triggers.Count })
        var main = mainEffectReader(timeline, slide, clicks)
        if (!(groups > 0)) return main
        // An independent trigger has no main-sequence click index. Localise
        // uncertainty to its target instead of discarding unrelated geometry.
        check(Number.isInteger(groups) && groups <= 24)
        var group = 0, seq, item = 0, count = 0, total = 0
        return function () {
            if (main) {
                if (!main()) main = null
                return true
            }
            if (item === count) {
                seq = triggers.Item(++group)
                count = seq.Count
                item = 0
                check(Number.isInteger(count) && count > 0 && total + count <= 24)
                total += count
            }
            var e = readEffect(seq.Item(++item))
            if (e.type !== 'media' && !(e.type === 'paint' && !e.after)) {
                uncertain[e.target] = true
                if (e.type === 'path') unbounded = true
            }
            return item < count || group < groups
        }
    }
    function mainEffectReader(timeline, slide, clicks) {
        var seq = optional(function () { return timeline.MainSequence })
        if (!seq) { check(clicks === 0); return }
        var n = seq.Count
        if (n === 0) { check(clicks == null || clicks <= 0); return }
        check(Number.isInteger(n) && n > 0 && n <= 128)
        var slideId = optional(function () { return slide.SlideID })
        var key = doc > 0 && slideId > 0 && [index,slideId,n,clicks].join('/')
        var cached = bridgeCached(cache.sequences, key)
        if (cached) { applyEffects(cached, clicks); return }
        var plan = [], i = 0
        return function () {
            plan.push(readEffect(seq.Item(++i)))
            if (i < n) return true
            applyEffects(plan, clicks)
            bridgeStore(cache.sequences, key, plan, 64)
            return false
        }
    }
    function push(items, depth, inherited, ranges) {
        var n = items.Count
        // Empty master prompts must not consume the current slide's budget.
        // Enforce the combined 128-rectangle wire limit after filtering.
        check(depth <= 5 && Number.isInteger(n) && n >= 0)
        if (inherited) check((inheritedCount += n) <= 64)
        else check((count += n) <= 128)
        if (n) stack.push({ items:items, i:1, n:n, depth:depth, inherited:inherited, ranges:ranges || always })
    }

    // Never count master prompt text (title, body, date, etc.) as slide text.
    function readLayers(slide) {
        if (off(optional(function () { return slide.DisplayMasterShapes }))) return
        var layout = optional(function () { return slide.CustomLayout })
        var showMaster = !off(optional(function () { return layout.DisplayMasterShapes }))
        var base = showMaster && optional(function () { return slide.Master.Shapes })
        var extra = optional(function () { return layout.Shapes })
        var design = optional(function () { return slide.Design.Index })
        var variant = optional(function () { return layout.Index })
        // A slide can override the background without changing its layout.
        var key = doc > 0 && design > 0 && variant > 0 && [design,variant,showMaster,width,height,backdropRGB,
            base ? base.Count : 0, extra ? extra.Count : 0].join('/')
        var known = bridgeCached(cache.layers, key)
        if (known) { layers = known; return }
        layerKey = key
        if (base) push(base, 0, true)
        if (extra) push(extra, 0, true)
    }

    function transparent(paint) {
        return paint && (off(paint.Visible) || paint.Transparency === 1)
    }
    function unpainted(s) {
        return transparent(s.Fill) && transparent(s.Line)
            && !(optional(function () { return s.Shadow.Visible }) || optional(function () { return s.Glow.Radius })
                || optional(function () { return s.ThreeD.Visible }) || optional(function () { return s.Reflection.Type }))
    }
    function solidRGB(fill) {
        if (!fill || fill.Type !== 1) return
        var visible = fill.Visible
        if (!(visible === -1 || visible === true || visible === 1) || fill.Transparency !== 0) return
        var color = fill.ForeColor.RGB
        if (Number.isInteger(color) && color >= 0 && color <= 0xffffff) return color
    }
    function insetBackdrop(s) {
        // An inset canvas on a layout can be indistinguishable from the slide.
        // Unknown fill, geometry, outline or text must keep the shape in play.
        return s.AutoShapeType === 1 && transparent(s.Line) && solidRGB(s.Fill) === backdropRGB
            && (off(s.HasTextFrame) || off(s.TextFrame.HasText)) && off(s.Shadow.Visible)
            && s.Glow.Radius === 0 && off(s.ThreeD.Visible) && s.Reflection.Type === 0
    }
    function picture(s) {
        if (!match[6] || pictureSlot >= 4 || typeof s.Export !== 'function') return ''
        // The Linux bridge owns this private tmpfs directory. No path supplied
        // by the document (or by an arbitrary export command) is accepted.
        var format = s.PictureFormat
        if (!format || format.CropLeft || format.CropRight || format.CropTop || format.CropBottom
            || s.HorizontalFlip || s.VerticalFlip || s.Line.Visible || s.Shadow.Visible) return ''
        var slot = pictureSlot++
        s.Export('/dev/shm/sidera-layout-' + match[6] + '/' + slot + '.png', 2, 64, 64, 4)
        return 'p' + slot + ':'
    }
    // WPP includes the extra paragraph leading in each line's BoundHeight.
    // Only discount its lower fifth for uniform, unshifted, multiple-spaced
    // text. Keep the full line for fixed spacing or uncertain font metrics.
    function lowerLeading(t, h) {
        var p = t.ParagraphFormat, rule = p.LineRuleWithin, spacing = p.SpaceWithin
        if (!(rule === -1 || rule === true || rule === 1) || !number(spacing) || spacing <= 1) return 0
        var font = t.Font, size = font.Size, normal = h / spacing
        if (!number(size) || size <= 0 || normal < size || normal > 1.5 * size
            || font.BaselineOffset !== 0 || !off(font.Underline) || !off(font.Shadow)) return 0
        return Math.min((h - normal) / 5, size * 0.4)
    }
    // Lines includes soft wraps. Read one per batch step and retain the
    // paragraph rectangle until every character and line has been accounted for.
    function lineReader(tf, t, box, slot, ranges) {
        if (lineBudget < 2 || tf.Orientation !== 1) return
        // Explicit arguments also work on WPP versions that reject Lines().
        var n = t.Lines(1, 17).Count
        if (!Number.isInteger(n) || n < 2 || n > 16 || n > lineBudget) return
        var start = t.Start, end = start + t.Length, rows = [], prev = box[1]
        if (!Number.isInteger(start) || !Number.isInteger(end) || end <= start) return
        lineBudget -= n
        var rowHeight = t.BoundHeight / n
        var inset = optional(function () { return lowerLeading(t, rowHeight) }) || 0
        return function () {
            var line = t.Lines(rows.length + 1, 1), len = line.Length
            if (line.Start !== start || !Number.isInteger(len) || len <= 0) return false
            start += len
            var x = line.BoundLeft, y = line.BoundTop, w = line.BoundWidth, h = line.BoundHeight
            if (![x,y,w,h].every(number)) return false
            var row = [x,y,x+w,y+h].map(function (v) { return Math.round(v*10) })
            // Adjacent WPP floats may round to opposite tenths of a point.
            if (row[0] < box[0] || row[2] > box[2] || row[0] >= row[2]
                || row[1] < prev - 1 || row[1] < box[1] || row[3] > box[3] || row[1] >= row[3]) return false
            prev = row[3]
            if (inset && Math.abs(h - rowHeight) < 0.1) row[3] = Math.round((y+h-inset)*10)
            if (row[3] <= row[1]) return false
            rows.push(timed(ranges,row.join(',')))
            if (rows.length < n) return true
            if (start === end) refinements.push({slot:slot, rows:rows})
            return false
        }
    }
    function timed(ranges, box) {
        if (!ranges) return '~' + box
        return ranges.map(function (span) {
            return (span[0] || span[1] ? 't' + span[0] + ',' + span[1] + ':' : '') + box
        }).join(';')
    }
    function movingBox(e, ranges, x, y, w, h) {
        var p = e.motion
        function add(l,t,r,b,spans,flag) {
            if (!spans.length) return
            var rect = [Math.max(l,0),Math.max(t,0),Math.min(r,width),Math.min(b,height)]
                .map(function (v) { return Math.round(v*10) })
            if (rect[2] > rect[0] && rect[3] > rect[1]) boxes.push(timed(spans,flag+rect.join(',')))
        }
        if (e.step === click) {
            if (e.start) add(x,y,x+w,y+h,bridgeOverlap(ranges,[[0,e.start]]),'')
            if (e.end > e.start) add(x+width*p.l,y+height*p.t,x+w+width*p.r,y+h+height*p.b,
                bridgeOverlap(ranges,[[e.start,e.end]]),'~')
            ranges = bridgeOverlap(ranges,[[e.end,0]])
        }
        if (!e.rewind) { x += width*p.x; y += height*p.y }
        add(x,y,x+w,y+h,ranges,'')
    }
    // WPP includes a trailing paragraph separator even when the enclosing
    // TextRange.Length omits it. Validate the entire range before replacing
    // the fallback box. Never read Text or infer lengths from characters.
    function paragraphReader(t, tracks, ranges, slot) {
        var n = t.Paragraphs(1,33).Count, start = t.Start, end = start + t.Length
        if (!Number.isInteger(n) || n < 1 || n > 32 || n > paragraphBudget
            || !Number.isInteger(start) || !Number.isInteger(end) || end <= start
            || Object.keys(tracks).some(function (p) { return +p > n })) return
        paragraphBudget -= n
        var i = 0, rows = []
        return function () {
            var p = t.Paragraphs(++i,1), len = p.Length
            if (p.Start !== start || !Number.isInteger(len) || len < 1) return false
            start += len
            var spans = tracks[i] === undefined ? ranges : bridgeOverlap(ranges, tracks[i])
            if (!spans || spans.length) {
                var x = p.BoundLeft, y = p.BoundTop, w = p.BoundWidth, h = p.BoundHeight
                if (![x,y,w,h].every(number) || w <= 0 || h <= 0) return false
                var rect = [Math.max(0,x),Math.max(0,y),Math.min(width,x+w),Math.min(height,y+h)]
                    .map(function (v) { return Math.round(v*10) })
                if (rect[2] > rect[0] && rect[3] > rect[1]) rows.push(timed(spans,rect.join(',')))
            }
            if (i < n) return true
            if (start === end || start === end+1) refinements.push({slot:slot, rows:rows})
            return false
        }
    }
    function readShape(s, depth, inherited, parent) {
        if (off(s.Visible)) return
        var type = s.Type
        if (inherited && type === 14) return
        var target = !inherited && s.Id, tracks = effects[target]
        var ranges = tracks && tracks[0] !== undefined ? bridgeOverlap(parent,tracks[0]) : parent
        var split = tracks && Object.keys(tracks).some(function (p) { return +p > 0 })
        var ambiguous = uncertain[target] || !ranges
        if (!ambiguous && !ranges.length) return
        var rotation = s.Rotation, angle = rotation || 0
        var move = motions[target]
        if (type === 6 && angle === 0 && !ambiguous && !split && !move) {
            push(s.GroupItems, depth + 1, inherited, ranges)
            return
        }
        var x = s.Left, y = s.Top, w = s.Width, h = s.Height, plainText = false
        check([x,y,w,h,angle].every(number) && w >= 0 && h >= 0)
        if (inherited && depth === 0 && type === 1 && rotation === 0 && backdropRGB !== undefined
            && w >= width * 0.95 && h >= height * 0.95 && x >= 0 && y >= 0
            && x+w <= width && y+h <= height
            && Math.abs(2*x+w-width) <= width * 0.01 && Math.abs(2*y+h-height) <= height * 0.01
            && optional(function () { return insetBackdrop(s) })) return
        // A table's TextFrame may expose just the first cell. Keep its full box.
        if (type === 1 || type === 5 || type === 17 || type === 14) {
            // A painted box occupies the full shape even with centred text.
            // When WPP lacks paint information, keep the legacy text fallback.
            try {
                var clear = optional(function () { return unpainted(s) })
                if (clear && type !== 14 && off(s.HasTextFrame)) return
                var useText = clear || (clear == null && (type === 17 || type === 14))
                var tf = useText && s.TextFrame, hasText = tf && tf.HasText
                if (clear && type !== 14 && off(hasText)) return
                if (hasText && angle === 0) {
                    var t = tf.TextRange
                    var bounds = [t.BoundLeft,t.BoundTop,t.BoundWidth,t.BoundHeight]
                    if (bounds.every(number) && bounds[2] > 0 && bounds[3] > 0) {
                        x = bounds[0]; y = bounds[1]; w = bounds[2]; h = bounds[3]
                        plainText = clear
                    }
                }
            } catch (e) {} // An unsupported text range still has a usable shape box.
        }
        if (angle) {
            var rad = angle * Math.PI / 180, a = Math.abs(Math.cos(rad)), b = Math.abs(Math.sin(rad))
            var rw = w*a + h*b, rh = w*b + h*a
            x += (w-rw)/2; y += (h-rh)/2; w = rw; h = rh
        }
        if (w === 0) { x -= 0.5; w = 1 }
        if (h === 0) { y -= 0.5; h = 1 }
        if (move && !ambiguous && !split) return movingBox(move,ranges,x,y,w,h)
        if (move) unbounded = true
        var l = Math.max(0,x), u = Math.max(0,y)
        var r = Math.min(width,x+w), d = Math.min(height,y+h)
        if (r <= l || d <= u) return
        var fullImage = false
        if (r-l >= width*0.97 && d-u >= height*0.97) {
            if (inherited) return
            // A slide-sized photograph is not evidence that the overlaid
            // labels have no reliable position. Keep scanning foregrounds.
            fullImage = type === 13 || type === 11
            if (type === 1 && !tracks && !ambiguous) { background = true; return }
        }
        var box = [l,u,r,d].map(function(v) { return Math.round(v*10) })
        if (box[0] >= box[2] || box[1] >= box[3]) return
        var rect = box.join(',')
        if (split && !ambiguous) {
            // A permanent fill or outline still occupies the shape between text builds.
            if (plainText && angle === 0)
                nextLine = optional(function () {
                    if (tf.Orientation === 1) return paragraphReader(t, tracks, ranges, boxes.length)
                })
            if (clear !== false) ambiguous = true
        }
        var prefix = ''
        if (!ambiguous && !fullImage && !inherited && angle === 0 && depth === 0 && x >= 0 && y >= 0
            && x+w <= width && y+h <= height && (l < width*.2 || r > width*.8)) {
            if (type === 13 && ranges.length === 1) prefix = optional(function () { return picture(s) }) || ''
            if (plainText && !split) nextLine = optional(function () { return lineReader(tf, t, box, boxes.length, ranges) })
        }
        var output = inherited ? layers : boxes
        output.push(timed(ambiguous ? null : ranges, (fullImage && !ambiguous ? '~' : prefix) + rect))
    }
    function readBatch() {
        if (window._sideraLayoutJob !== job) return
        try {
            var start = Date.now()
            check(start - started < 1500)
            // Keep yielding after 8 ms, but avoid reopening the document and
            // querying the WPS view on every short batch. Always recheck on send.
            if (!width || nextEffect || start - lastCheck >= 40) {
                var frame = active()
                if (!frame && !width && misses++ < 2) { setTimeout(readBatch, 140); return }
                check(frame)
                lastCheck = start
            }
            if (!width) {
                width = frame.setup.SlideWidth; height = frame.setup.SlideHeight
                check(number(width) && number(height) && width > 0 && height > 0)
                var fill = optional(function () { return frame.slide.Background.Fill })
                if (optional(function () { return fill.Type }) === 6) unbounded = true
                backdropRGB = optional(function () { return solidRGB(fill) })
                nextEffect = effectReader(frame.view, frame.slide)
                readLayers(frame.slide)
                push(frame.slide.Shapes, 0, false)
            }
            while (nextEffect || nextLine || stack.length) {
                if (nextEffect) {
                    if (!nextEffect()) nextEffect = null
                } else if (nextLine) {
                    if (!optional(nextLine)) nextLine = null
                } else {
                    var top = stack[stack.length-1]
                    if (top.i > top.n) { stack.pop(); continue }
                    readShape(top.items.Item(top.i++), top.depth, top.inherited, top.ranges)
                }
                if (Date.now() - start >= 8) { setTimeout(readBatch, 0); return }
            }
            check(active())
            if (layerKey) bridgeStore(cache.layers, layerKey, layers, 16)
            boxes = boxes.concat(layers)
            // A path can leave its original box. Keep every known overlap
            // even when a moving object may be anywhere on the slide.
            if (unbounded) boxes.push('~0,0,'+Math.round(width*10)+','+Math.round(height*10))
            if (boxes.length === 1 && boxes[0] === '~0,0,'+Math.round(width*10)+','+Math.round(height*10)
                && !refinements.length) { finish(); return }
            var used = boxes.length ? boxes.join(';').split(';').length : 0
            check(used <= 128)
            if (background && !boxes.length) { finish(); return }
            // Do not lose other objects or turn a valid dense slide into unknown.
            var size = Math.round(width*10) + ',' + Math.round(height*10)
            var spare = 128 - used, chars = 3800 - size.length - 1 - boxes.join(';').length
            refinements.forEach(function (group) {
                var text = group.rows.join(';'), extra = text.length - boxes[group.slot].length
                var delta = (text ? text.split(';').length : 0) - boxes[group.slot].split(';').length
                if (delta > spare || extra > chars) return
                spare -= delta
                chars -= extra
                boxes[group.slot] = text
            })
            boxes = boxes.filter(Boolean)
            boxes.unshift(size)
            finish(boxes.join(';'))
        } catch (e) { finish() }
    }
    setTimeout(readBatch, 0)
}

function bridgeCmd(cmd) {
    if (typeof cmd === 'string' && cmd.indexOf('LAYOUT ') === 0) { bridgeReadLayout(cmd); return }
    var jump = /^GOTO ([1-9][0-9]{0,9}) ([1-9][0-9]{0,9})$/.exec(cmd)
    var thumb = /^THUMB ([1-9][0-9]{0,9}) (.+)$/.exec(cmd)
    if (!jump && !thumb && cmd !== 'START' && cmd !== 'NEXT' && cmd !== 'PREV' && cmd !== 'EXIT' && cmd !== 'CURSOR') return
    if (!BRIDGE_FULL && cmd !== 'NEXT' && cmd !== 'PREV' && cmd !== 'CURSOR' && cmd !== 'EXIT' && !thumb) return
    try {
        var v = bridgeView()
        if (thumb) {
            var app = bridgeApplication()
            var deck = app && app.ActivePresentation
            if (!deck) throw new Error('No presentation')
            var page = Number(thumb[1])
            var slide = deck.Slides.Item(page)
            if (!slide || typeof slide.Export !== 'function') throw new Error('Slide.Export unavailable')
            slide.Export(thumb[2], 'PNG', 320, 180)
            bridgeSend('COMMAND_OK THUMB')
            return
        }
        if (jump) {
            var destination = bridgeJumpTarget()
            var page = Number(jump[1]), epoch = Number(jump[2])
            if (!destination || destination.epoch !== epoch || page > destination.total)
                throw new Error('Page selection no longer belongs to the active document')
            destination.view.GotoSlide(page)
        } else if (cmd == 'START') {
            var target = !v && bridgeStartTarget()
            if (!target || Date.now() < (window._sideraStartingUntil || 0))
                throw new Error('No presentation ready to start')
            window._sideraStartingUntil = Date.now() + 3000
            // 使用 WPS 自身的“当页开始”，执行时读取当前页；不改文档放映范围。
            target.ExecuteMso(BRIDGE_START_COMMAND)
        } else if (cmd == 'CURSOR') {
            if (!v || !bridgeSetPointerArrow(v)) throw new Error('WPS pointer is not writable')
        } else {
            if (!v) throw new Error('No slideshow')
            if (cmd !== 'EXIT') return bridgeNavigate(v, cmd)
            v.Exit()
        }
        bridgeSend('COMMAND_OK ' + cmd)
        if (jump) bridgePushIfChanged()
    } catch (e) {
        bridgeSend('COMMAND_FAILED ' + cmd)
    }
}
function bridgePoll() {
    if (window._sideraPollInFlight) return
    var started = (typeof performance === 'object' && performance.now) ? performance.now() : Date.now()
    var st = bridgeState()
    var elapsed = ((typeof performance === 'object' && performance.now) ? performance.now() : Date.now()) - started
    if (elapsed > 200 && Date.now() >= (window._sideraSlowUntil || 0)) {
        window._sideraSlowUntil = Date.now() + 5000
        bridgeFetch('/push?m=' + encodeURIComponent('SLOW state ' + Math.round(elapsed) + 'ms'))
    }
    var controller = typeof AbortController == 'function' ? new AbortController() : null
    var pending = { timer: null }
    window._sideraPollInFlight = pending
    var finish = function () {
        if (window._sideraPollInFlight !== pending) return false
        clearTimeout(pending.timer)
        window._sideraPollInFlight = null
        return true
    }
    pending.timer = setTimeout(function () {
        finish()
        if (controller) controller.abort()
    }, 1500)
    bridgeFetch('/poll?wait=1&m=' + encodeURIComponent(bridgeStateMessage('SlideShowState', st)),
        finish, controller ? controller.signal : null, function (cmd) {
            // 已过期轮询的迟到回复不得在下一次放映中执行。
            if (finish() && cmd) bridgeCmd(cmd)
        })
}
var BridgeSlideEvents = ['SlideShowBegin', 'SlideShowEnd', 'SlideShowNextSlide', 'SlideShowNextClick', 'SlideShowOnNext', 'SlideShowOnPrevious'];
// 轮询式状态上报：解决“上一页”没有后续新页号事件的问题
// （WPS 的 Next 会补发 NextClick/NextSlide，但 Previous 常只有 OnPrevious 且带旧 pos）
// 仅记录收到成功回复的快照；同页重载脚本时保留确认状态和在途请求。
var _lastState = window._sideraLastState || (window._sideraLastState = { pos: -1, click: -1, ready: 0, page: -1, total: -1, jump: 0, deck: -1, doc: -1 });
function bridgePushIfChanged(eventName, force, allowEnd) {
    try {
        if (window._sideraStateInFlight) return
        var st = bridgeState(allowEnd)
        if (force || st.pos !== _lastState.pos || st.click !== _lastState.click || st.ready !== _lastState.ready ||
            st.page !== _lastState.page || st.total !== _lastState.total || st.jump !== _lastState.jump ||
            st.deck !== _lastState.deck || st.doc !== _lastState.doc) {
            var message = bridgeStateMessage(eventName || 'SlideShowState', st)
            if (BRIDGE_CHANNEL === 'ws' && BRIDGE_WS && BRIDGE_WS.readyState === 1) {
                if (bridgeSend(message)) bridgeRememberState(st)
                return
            }
            var controller = typeof AbortController == 'function' ? new AbortController() : null
            var pending = { timer: null }
            window._sideraStateInFlight = pending
            var finish = function (ok) {
                // 超时请求的迟到回复不能确认旧页，也不能清除较新的在途请求。
                if (window._sideraStateInFlight !== pending) return
                clearTimeout(pending.timer)
                window._sideraStateInFlight = null
                // 失败时服务端可能已处理请求；即使回到上次确认页，也必须重新同步。
                _lastState.pos = ok ? st.pos : -1
                _lastState.click = ok ? st.click : -1
                _lastState.ready = ok ? st.ready : -1
                _lastState.page = ok ? st.page : -1
                _lastState.total = ok ? st.total : -1
                _lastState.jump = ok ? st.jump : -1
                _lastState.deck = ok ? st.deck : -1
                _lastState.doc = ok ? st.doc : -1
            }
            pending.timer = setTimeout(function () {
                finish(false)
                if (controller) controller.abort()
            }, 3000)
            bridgeFetch('/push?m=' + encodeURIComponent(message),
                finish, controller ? controller.signal : null)
        }
    } catch (e) {}
}
function bridgeSetChannel(channel) {
    BRIDGE_CHANNEL = channel
    window._sideraChannel = channel
}

function bridgeChannelLog(message) {
    if (BRIDGE_MODE_LOCKED) return
    if (BRIDGE_CHANNEL === 'ws' && BRIDGE_WS && BRIDGE_WS.readyState === 1) {
        try { BRIDGE_WS.send('WS ' + message); return } catch (e) {}
    }
    bridgeFetch('/push?m=' + encodeURIComponent('CHANNEL ' + message))
}

function bridgeSend(message) {
    if (BRIDGE_CHANNEL === 'ws' && BRIDGE_WS && BRIDGE_WS.readyState === 1) {
        try { BRIDGE_WS.send(message); return true } catch (e) { return false }
    }
    if (BRIDGE_CHANNEL === 'sse' || BRIDGE_CHANNEL === 'poll') {
        bridgeFetch('/push?m=' + encodeURIComponent(message))
        return true
    }
    return false
}

function bridgeRememberState(st) {
    _lastState.pos = st.pos
    _lastState.click = st.click
    _lastState.ready = st.ready
    _lastState.page = st.page
    _lastState.total = st.total
    _lastState.jump = st.jump
    _lastState.deck = st.deck
    _lastState.doc = st.doc
}

function bridgeHandleData(data) {
    data = (data || '').trim()
    if (!data) return
    if (data === 'STATE') {
        bridgePushIfChanged('SlideShowState', true)
        return
    }
    if (data.indexOf('MODE ') === 0) {
        var full = data.slice(5) === 'full'
        if (full !== BRIDGE_FULL) {
            BRIDGE_FULL = full
            _lastState.pos = -2; _lastState.click = -2; _lastState.page = -2
            _lastState.total = -2; _lastState.jump = -2; _lastState.deck = -2; _lastState.doc = -2
        }
        bridgePushIfChanged('SlideShowState', true)
        return
    }
    bridgeCmd(data)
}

function bridgeStartWs() {
    if (window._sideraWsStarted) return
    window._sideraWsStarted = true
    if (typeof WebSocket !== 'function') {
        bridgeChannelLog('WS unavailable')
        bridgeStartSse()
        return
    }
    try {
        var ws = new WebSocket(BRIDGE_URL.replace(/^http/, 'ws') + '/ws')
        BRIDGE_WS = ws
        window._sideraWs = ws
        var opened = false
        var failTimer = setTimeout(function () {
            if (opened) return
            try { ws.close() } catch (e) {}
            BRIDGE_WS_OPEN = false
            window._sideraWsOpen = false
            bridgeChannelLog('WS fallback timeout')
            bridgeStartSse()
        }, 5000)
        function markOpen() {
            if (opened) return
            opened = true
            clearTimeout(failTimer)
            BRIDGE_WS_OPEN = true
            window._sideraWsOpen = true
            bridgeSetChannel('ws')
            bridgeChannelLog('open')
            bridgePushIfChanged('SlideShowState', true)
        }
        function handleMessage(event) {
            markOpen()
            bridgeHandleData(event && event.data ? event.data : '')
        }
        ws.onopen = markOpen
        if (typeof ws.addEventListener === 'function') {
            ws.addEventListener('open', markOpen)
            ws.addEventListener('message', handleMessage)
        } else {
            ws.onmessage = handleMessage
        }
        ws.onclose = function () {
            BRIDGE_WS_OPEN = false
            window._sideraWsOpen = false
            if (BRIDGE_CHANNEL === 'ws') {
                bridgeSetChannel('none')
                bridgeChannelLog('WS closed')
                bridgeStartSse()
            } else if (!opened && !window._sideraSseStarted) {
                bridgeChannelLog('WS closed before open')
                bridgeStartSse()
            }
        }
        ws.onerror = function () {
            if (!opened) {
                BRIDGE_WS_OPEN = false
                window._sideraWsOpen = false
            }
        }
    } catch (e) {
        bridgeChannelLog('WS failed')
        bridgeStartSse()
    }
}

function bridgeSseLog(message) {
    if (BRIDGE_MODE_LOCKED) return
    bridgeFetch('/push?m=' + encodeURIComponent('SSE ' + message))
}

function bridgeStartPolling() {
    if (window._sideraPollStarted) return
    window._sideraPollStarted = true
    bridgeSetChannel('poll')
    bridgeFetch('/hello?m=sidera-bridge')
    bridgeSyncConfig()
    setInterval(function () {
        try {
            var current = bridgeApplication()
            var currentApi = current && (current.ApiEvent || (window.wps && window.wps.ApiEvent))
            if (window._sideraEventOwner !== currentApi) startBridge()
        } catch (e) {}
        window._sideraConfigTick = (window._sideraConfigTick || 0) + 1
        if (window._sideraConfigTick % 30 === 0) bridgeSyncConfig()
        bridgePoll()
    }, 300)
}

function bridgeStartSse() {
    if (window._sideraSseStarted) return
    window._sideraSseStarted = true
    if (typeof EventSource !== 'function') {
        bridgeSseLog('unavailable')
        if (window._sideraAllowPoll) bridgeStartPolling()
        else bridgeSetChannel('none')
        return
    }
    try {
        var es = new EventSource(BRIDGE_URL + '/events?sid=' + encodeURIComponent(bridgeStream().id))
        BRIDGE_SSE = es
        var opened = false
        var failTimer = setTimeout(function () {
            if (opened) return
            try { es.close() } catch (e) {}
            BRIDGE_SSE_OPEN = false
            bridgeSseLog('fallback timeout')
            if (window._sideraAllowPoll) bridgeStartPolling()
            else bridgeSetChannel('none')
        }, 5000)
        function markOpen() {
            if (opened) return
            opened = true
            clearTimeout(failTimer)
            BRIDGE_SSE_OPEN = true
            bridgeSetChannel('sse')
            bridgeSseLog('open')
            // Some CEF/EventSource builds omit the open event; receiving any
            // SSE data also proves the stream is live.
            bridgePushIfChanged('SlideShowState', true)
        }
        function handleMessage(event) {
            markOpen()
            bridgeHandleData(event && event.data ? event.data : '')
        }
        es.onopen = markOpen
        if (typeof es.addEventListener === 'function') {
            es.addEventListener('open', markOpen)
            es.addEventListener('message', handleMessage)
        } else {
            es.onmessage = handleMessage
        }
        es.onerror = function () {
            BRIDGE_SSE_OPEN = false
        }
    } catch (e) {
        BRIDGE_SSE_OPEN = false
        bridgeSseLog('failed')
        bridgeStartPolling()
    }
}

function scheduleBridgeStart() {
    if (window._sideraStartRetry != null) return
    window._sideraStartRetry = setTimeout(function () {
        window._sideraStartRetry = null
        startBridge()
    }, 500)
}
function startBridge() {
    // 手动重试或重复 onLoad 取代尚未执行的重试，避免定时器不断累积。
    if (window._sideraStartRetry != null) {
        clearTimeout(window._sideraStartRetry)
        window._sideraStartRetry = null
    }
    // 启动探针：只要本 JS 被执行，就先报到一次，便于诊断
    try {
        if (!window._sideraBootPinged) {
            window._sideraBootPinged = true
            bridgeFetch('/hello?m=sidera-boot')
        }
    } catch (e) {}
    var app = bridgeApplication()
    if (!app) {
        scheduleBridgeStart()               // 等 Application 就绪
        return
    }
    // 事件监听为“可选增强”：即使没有 ApiEvent，也要启动轮询上报真实页号
    // 状态保存在 window 上，同一页面重复执行脚本时也不重复注册。
    var eventsReady = true
    try {
        var api = app.ApiEvent || (window.wps && window.wps.ApiEvent)
        if (window._sideraEventOwner !== api) {
            window._sideraEventOwner = api
            window._sideraEventHandlers = {}
        }
        var handlers = window._sideraEventHandlers || (window._sideraEventHandlers = {})
        if (api) {
            for (var i = 0; i < BridgeSlideEvents.length; i++) {
                (function (ev) {
                    if (handlers[ev]) return
                    try {
                        var handler = function () {
                            if (window._sideraEventOwner !== api) return
                            var allowEnd = ev === 'SlideShowEnd'
                            if (allowEnd || ev === 'SlideShowBegin') bridgeResetGeometry()
                            var st = bridgeState(allowEnd)
                            if (_navigationEvents) _navigationEvents.push({ name: ev, state: st })
                            else bridgeSend(bridgeStateMessage(ev, st))
                            if (BRIDGE_CHANNEL !== 'none') {
                                setTimeout(function () { bridgePushIfChanged(ev, false, allowEnd) }, 180)
                            }
                        }
                        if (ev === 'SlideShowEnd') window._sideraPointerBaseline = undefined
                        api.AddApiEventListener(ev, handler)
                        handlers[ev] = handler
                    } catch (e) { eventsReady = false }
                })(BridgeSlideEvents[i])
            }
        } else {
            eventsReady = false
        }
    } catch (e) { eventsReady = false }
    if (!eventsReady) scheduleBridgeStart()
    // WebSocket is the primary bidirectional channel; SSE is the fallback.
    bridgeStartWs()
}
