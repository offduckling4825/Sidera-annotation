const assert = require('node:assert/strict');
const { test } = require('node:test');
const fs = require('node:fs');
const vm = require('node:vm');
const path = require('node:path');
const source = fs.readFileSync(path.join(__dirname, '../js/bridge.js'), 'utf8');

function collection(items) {
  return { Count: items.length, Item(i) { return items[i-1]; } };
}

function shape(id, type, left, top, width, height) {
  return { Id:id, Type:type, Visible:-1, Left:left, Top:top, Width:width, Height:height };
}

function fixture(shapes, effects = []) {
  const requests = [], pending = [];
  const slide = { SlideIndex:4, TimeLine:{ MainSequence:collection(effects) } };
  let reads = 0;
  Object.defineProperty(slide, 'Shapes', { get() { reads++; return collection(shapes); } });
  const view = { CurrentShowPosition:2, Slide:slide, click:0,
    GetClickIndex() { return view.click; }, GetClickCount() { return effects.length; } };
  const deck = { Name:'private.pptx', SlideShowWindow:{View:view}, PageSetup:{SlideWidth:960,SlideHeight:540} };
  const stream = {id:'main',sequence:32};
  const ctx = vm.createContext({
    window: { Application:{ActivePresentation:deck}, _sideraRequestStream:stream, _sideraChannel:'poll' },
    setTimeout(fn) { pending.push(fn); return fn; },
    clearTimeout(fn) { const i = pending.indexOf(fn); if (i !== -1) pending.splice(i,1); },
    fetch(url) { requests.push(new URL(url));return Promise.resolve({ok:true,text:async()=>'OK'}); },
  });
  vm.runInContext(source, ctx);
  function request(id = 1, token = '', doc = 0) {
    ctx.bridgeCmd('LAYOUT '+id+' 2 4 '+view.click+' '+doc+(token?' '+token:''));
  }
  function runBatch() { pending.shift()(); }
  function flush() {
    let turns = 0;
    while (pending.length) {
      assert.ok(++turns < 200, 'layout retries must be bounded');
      runBatch();
    }
    assert.equal(stream.sequence,32);
    const url = requests.at(-1);
    assert.equal(url.pathname,'/layout');
    assert.equal(url.searchParams.get('sid'),'main');
    return url.searchParams.get('data');
  }
  return {ctx, slide, view, deck, requests, request, runBatch, flush, reads:()=>reads};
}

test('regular state reads and navigation do not inspect the slide geometry', () => {
  const f = fixture([]);
  f.ctx.bridgeState();
  f.ctx.bridgeHandleData('STATE');
  assert.equal(f.reads(),0);
  assert.ok(f.requests.every(url=>url.pathname!=='/layout'));
});

test('a layout request reads text bounds only and leaves tables intact', () => {
  const tf = {HasText:-1,TextRange:{BoundLeft:405,BoundTop:183.6,BoundWidth:150,BoundHeight:36,
    get Text() { throw new Error('do not read contents'); }}};
  const hidden = {...shape(5,17,0,0,120,250),Visible:0};
  const f = fixture([{...shape(2,17,0,180,960,104),TextFrame:tf},
    { ...shape(3,19,440,150,230,96),TextFrame:tf }, hidden,
    { ...shape(4,6,10,50,258,202),GroupItems:collection([shape(7,1,10,50,30,33)]) }]);
  f.ctx.bridgeHandleData('LAYOUT 7 2 4 0 0');
  assert.equal(f.reads(),0, 'defer enumeration until after the navigation callback');
  assert.equal(f.flush(),'9600,5400;4050,1836,5550,2196;4400,1500,6700,2460;100,500,400,830');
  assert.equal(f.requests.length,1);
  assert.equal(f.requests[0].searchParams.get('id'),'7');
  assert.ok(!f.requests[0].href.includes('private'));
});

test('skip only demonstrably empty, unpainted text boxes', () => {
  const empty = {...shape(1,17,4,200,25,40), TextFrame:{HasText:0},
    Fill:{Visible:0}, Line:{Visible:false}};
  const f = fixture([empty, {...empty,Id:2,Left:44,Fill:{Visible:-1}},
    {...empty,Id:3,Left:84,Line:{Visible:true}}, {...empty,Id:4,Left:124,Fill:undefined}]);
  f.request();
  assert.equal(f.flush(),'9600,5400;440,2000,690,2400;840,2000,1090,2400;1240,2000,1490,2400');
});

test('a filled or outlined box retains its edges while unpainted text is tight', () => {
  const center={HasText:-1,TextRange:{BoundLeft:405,BoundTop:205,BoundWidth:150,BoundHeight:36}};
  for(const type of [1,5,14,17]){
    const box={...shape(1,type,0,200,960,50),TextFrame:center,Fill:{Visible:0},Line:{Visible:0}};
    const f=fixture([box,{...box,Fill:{Visible:-1}},{...box,Line:{Visible:-1}}]);
    f.request();
    assert.equal(f.flush(),'9600,5400;4050,2050,5550,2410;0,2000,9600,2500;0,2000,9600,2500');
  }
});

function wrappedText() {
  // WPP reports the full 2.5-line advance, even for a short last line.
  // The third and fourth lines meet just either side of a rounding boundary.
  const lines = [15.550001,99.550003,183.550003,267.549988,351.549988].map((y,i)=>({
    Start:i*10+1, Length:10, BoundLeft:21.950001, BoundTop:y,
    BoundWidth:i===4 ? 629.95 : 916.15, BoundHeight:84,
  }));
  const range = {
    Start:1, Length:50, BoundLeft:21.950001, BoundTop:15.550001, BoundWidth:916.15, BoundHeight:420,
    ParagraphFormat:{LineRuleWithin:-1,SpaceWithin:2.5},
    Font:{Size:28,BaselineOffset:0,Underline:0,Shadow:0},
    Lines(first,n) { return n===1 ? lines[first-1] : {Count:Math.min(lines.length,n)}; },
  };
  const box = {...shape(1,17,15,12,930,516),Fill:{Visible:0},Line:{Visible:0},
    TextFrame:{HasText:-1,Orientation:1,TextRange:range}};
  return {box,range,lines};
}

test('soft wraps leave the lower right clear while the left and upper right still contain text', () => {
  const {box,range,lines}=wrappedText();
  let reads=0;
  Object.defineProperty(range,'Text',{get(){reads++;throw Error('private');}});
  const f=fixture([box]);
  f.request();
  const first='9600,5400;220,156,9381,895;220,996,9381,1735;220,1836,9381,2575;220,2675,9381,3415';
  assert.equal(f.flush(),first+';220,3515,6519,4255');
  lines[4].BoundWidth=916.15;
  f.request(2);
  assert.equal(f.flush(),first+';220,3515,9381,4255');
  assert.equal(reads,0);
});

test('fixed spacing, mixed sizes and shifted or decorated text keep the full line height', () => {
  for (const edit of [r=>r.ParagraphFormat.LineRuleWithin=0,r=>r.Font.Size=-2,
    r=>r.Font.BaselineOffset=-0.25,r=>r.Font.Underline=-1,r=>delete r.Font]) {
    const {box,range}=wrappedText();
    edit(range);
    const f=fixture([box]);
    f.request();
    assert.match(f.flush(),/;220,2675,9381,3515;220,3515,6519,4355$/);
  }
});

test('incomplete, overlapping or unsupported line ranges fall back to the whole paragraph', () => {
  for (const edit of [s=>s.box.TextFrame.Orientation=2,s=>delete s.range.Lines,
    s=>s.lines.pop(),s=>s.lines[2].Start++,s=>s.lines[2].BoundTop=100,
    s=>s.lines[2].BoundWidth=NaN,s=>s.lines[3].BoundLeft=-1,
    s=>Object.defineProperty(s.lines[4],'Length',{get(){throw Error('unsupported');}})]) {
    const sample=wrappedText();
    edit(sample);
    const f=fixture([sample.box]);
    f.request();
    assert.equal(f.flush(),'9600,5400;220,156,9381,4356');
  }
});

test('line refinement never displaces other slide objects or exceeds the layout budget', () => {
  const {box}=wrappedText();
  const rest=Array.from({length:127},(_,i)=>shape(i+2,1,10,20,2,2));
  const f=fixture([box,...rest]);
  f.request();
  assert.equal(f.flush(),'9600,5400;220,156,9381,4356'+';100,200,120,220'.repeat(127));
  const many=fixture(Array.from({length:7},(_,i)=>({...box,Id:i+1})));
  many.request();
  const data=many.flush().split(';');
  assert.equal(data.length,1+6*5+1);
  assert.equal(data.at(-1),'220,156,9381,4356');
});

test('a picture backdrop cannot suppress foreground builds or establish clear edges', () => {
  const title = shape(2,17,120,100,300,40);
  const bg = fixture([title]);
  bg.slide.Background={Fill:{Type:6}};
  bg.request();assert.equal(bg.flush(),'9600,5400;1200,1000,4200,1400;~0,0,9600,5400');
  const f = fixture([shape(1,13,0,-.17,960,540.34),title],[effect(title,6)]);
  f.request();assert.equal(f.flush(),'unknown');
  f.view.click=1;f.request();
  assert.equal(f.flush(),'9600,5400;~0,0,9600,5400;1200,1000,4200,1400');
  const malformed=fixture([title]);
  malformed.slide.TimeLine.InteractiveSequences=collection([{}]);
  malformed.request();assert.equal(malformed.flush(),'unknown');
});

test('missing optional properties do not disable static slides', () => {
  const f = fixture([shape(1,17,4,200,25,40)]);
  const unsupported = () => { throw new Error('not implemented'); };
  Object.defineProperty(f.slide,'Background',{get:unsupported});
  Object.defineProperty(f.slide.TimeLine,'InteractiveSequences',{get:unsupported});
  f.view.GetClickCount=unsupported;
  f.request();
  assert.equal(f.flush(),'9600,5400;40,2000,290,2400');
  f.view.GetClickCount=()=>0;
  Object.defineProperty(f.slide,'TimeLine',{get:unsupported});
  f.request(2);
  assert.equal(f.flush(),'9600,5400;40,2000,290,2400');
});

test('whole-shape entrance uses the current click even with Visible=true', () => {
  const text = shape(3,17,10,210,290,70);
  const effect = {Shape:text, Timing:{TriggerType:1}, EffectType:1, Exit:0};
  const f=fixture([text],[effect]);
  f.request();
  assert.equal(f.flush(),'9600,5400');
  f.view.click=1;
  f.request(2);
  assert.equal(f.flush(),'9600,5400;100,2100,3000,2800');
  effect.Exit=-1;
  f.request(3);
  assert.equal(f.flush(),'9600,5400', 'a clicked exit hides the target');
  f.view.click=0;
  f.request(4);
  assert.equal(f.flush(),'9600,5400;100,2100,3000,2800');
});

function effect(target, type = 1, trigger = 1, exit = 0) {
  return {Shape:target, EffectType:type, Timing:{TriggerType:trigger}, Exit:exit,
    get Paragraph() { throw new Error('unsupported on WPP'); }};
}

function build(target, type, trigger, seconds, delay=0, exit=0, extra={}) {
  const item=effect(target,type,trigger,exit);
  Object.assign(item.Timing,{Duration:seconds,TriggerDelayTime:delay},extra);
  return item;
}

test('persistent WPP entrance and exit presets reverse without affecting the other edge', () => {
  const tag=shape(2,17,0,200,100,50), fixed=shape(3,17,900,200,60,50);
  for(let type=1;type<=53;++type) {
    if(type===11 || type===28) continue;
    const f=fixture([tag,fixed],[effect(tag,type),effect(tag,type,1,-1)]);
    for(const step of [0,1,2,1,0,2,0]) {
      f.view.click=step;f.request();
      assert.equal(f.flush(),'9600,5400'+(step===1?';0,2000,1000,2500':'')+';9000,2000,9600,2500',
        'preset '+type+' step '+step);
    }
  }
});

test('initial automatic groups use the WPP click count and chain after the longest simultaneous item', () => {
  const a=shape(1,17,0,200,100,50), b=shape(2,17,900,200,60,50), c=shape(3,17,0,300,40,20);
  for(const initial of [0,1]) {
    const f=fixture([a,b,c],[build(a,22,3,.7),build(b,48,2,.2,.05),build(c,23,3,.5,.1),effect(a,9,1,-1)]);
    f.view.GetClickCount=()=>initial+1;
    if(initial===1) {f.request();assert.equal(f.flush(),'9600,5400');}
    f.view.click=initial;f.request();
    assert.equal(f.flush(),'9600,5400;0,2000,1000,2500;t50,0:9000,2000,9600,2500;t800,0:0,3000,400,3200');
    f.view.click=initial+1;f.request();
    assert.equal(f.flush(),'9600,5400;9000,2000,9600,2500;0,3000,400,3200');
  }
});

test('a click can show, hide and show the same object, preserving genuine gaps', () => {
  const a=shape(2,17,0,200,100,50);
  const f=fixture([a],[build(a,3,1,.4),build(a,16,3,.3,0,-1),build(a,20,3,.3,.2)]);
  f.view.GetClickCount=()=>1;
  for(const step of [0,1,0,1]) {
    f.view.click=step;f.request();
    assert.equal(f.flush(),'9600,5400'+(step?';t0,700:0,2000,1000,2500;t900,0:0,2000,1000,2500':''));
  }
});

test('transient effects, repeats, rewinds and after-effects keep their own lifetime', () => {
  const a=shape(2,17,0,200,100,50);
  for(const [type,options,after,ms] of [[11,{},0,500],[28,{},0,500],[10,{RewindAtEnd:-1},0,500],
    [10,{AutoReverse:-1},0,1000],[10,{RepeatCount:3},2,1500],[10,{RepeatDuration:.8},2,800]]) {
    const e=build(a,type,1,.5,0,0,options);
    e.EffectInformation={AfterEffect:after};
    const f=fixture([a],[e]);
    f.view.click=1;f.request();assert.equal(f.flush(),'9600,5400;t0,'+ms+':0,2000,1000,2500');
  }
  for (const after of [1,3]) {
    const e=effect(a,1); e.EffectInformation={AfterEffect:after};
    const f=fixture([a],[e,effect(a,56)]);
    for(const step of [0,1,2,1]) {
      f.view.click=step;f.request();
      assert.equal(f.flush(),'9600,5400'+(step && (after===1 || step===1)?';0,2000,1000,2500':''));
    }
  }
});

test('colour emphasis never creates an entrance or cancels an exit', () => {
  const a=shape(1,17,0,200,100,50);
  const f=fixture([a],[effect(a,22),effect(a,56),effect(a,10,1,-1),effect(a,73)]);
  for(const i of [0,1,2,3,4,1]) {
    f.view.click=i;f.request();
    assert.equal(f.flush(),'9600,5400'+(i===1||i===2?';0,2000,1000,2500':''));
  }
});

test('group visibility clips child intervals, but not slide masters with the same id', () => {
  const a=shape(1,17,0,200,100,50);
  const group={...shape(2,6,0,100,500,280),GroupItems:collection([a])};
  const f=fixture([group],[build(group,2,1,.4),build(a,4,3,.2),build(group,22,3,.3,0,-1)]);
  f.slide.Master={Shapes:collection([shape(1,1,900,200,60,50)])};
  f.view.GetClickCount=()=>1;
  f.request();assert.equal(f.flush(),'9600,5400;9000,2000,9600,2500');
  f.view.click=1;f.request();assert.equal(f.flush(),'9600,5400;t400,900:0,2000,1000,2500;9000,2000,9600,2500');
});

function pathEffect(tag,type,path) {
  const e=build(tag,type,1,.5,.25);
  e.EffectParameters={Relative:-1};
  e.Behaviors=collection([{Type:1,MotionEffect:{Path:path}}]);
  return e;
}

test('relative paths preserve the origin, limit the sweep and settle at the new edge',()=>{
  const tag=shape(1,17,0,200,60,50), fixed=shape(2,17,200,50,40,30);
  const base='9600,5400',other=';2000,500,2400,800';
  for (const type of [0,149]) {
    const f=fixture([tag,fixed],[pathEffect(tag,type,'M 0 0 L 0.9375 0 E'),effect(fixed,54)]);
    for (const step of [0,1,2,1,0]) {
      f.view.click=step;f.request();
      assert.equal(f.flush(),base+[
        ';0,2000,600,2500',
        ';t0,250:0,2000,600,2500;t250,750:~0,2000,9600,2500;t750,0:9000,2000,9600,2500',
        ';9000,2000,9600,2500'][step]+other);
    }
  }
  const curved=fixture([tag],[pathEffect(tag,86,'M 0 0 C .1 -.1 .2 0 .1 .1 Z E')]);
  curved.view.click=1;curved.request();
  assert.equal(curved.flush(),'9600,5400;t0,250:0,2000,600,2500;t250,750:~0,1460,2520,3040;t750,0:0,2000,600,2500');
});

test('absolute and malformed paths do not claim that other content disappeared',()=>{
  const tag=shape(1,17,0,200,60,50), fixed=shape(2,17,900,200,60,50);
  for (const path of ['M 0 0 L 1 0 E','M 0 0 L NaN 0 E','M 0 0 C 1 0 E','M 0 0 L 42 0 E']) {
    const e=pathEffect(tag,149,path);
    if(path==='M 0 0 L 1 0 E')e.EffectParameters.Relative=0;
    const f=fixture([tag,fixed],[e]);f.view.click=1;f.request();
    assert.equal(f.flush(),'9600,5400;~0,2000,600,2500;9000,2000,9600,2500;~0,0,9600,5400');
  }
});

test('long timelines still count simultaneous, media and paragraph actions separately from clicks', () => {
  const list=Array.from({length:38},(_,i)=>shape(i+1,17,0,100+i,120,20));
  const f=fixture(list,list.map((s,i)=>effect(s,[2,4,16,8,5,12,3][i%7])));
  for(const click of [0,26,38,4,37]) {
    f.view.click=click;f.request();
    assert.equal(f.flush().split(';').length,click+1);
  }
  f.view.GetClickCount=()=>39; f.request();
  assert.equal(f.flush().split('~').length,39,'a conflicting click count is not a local empty page');
  const tooMany=fixture([list[0]],Array(129).fill(effect(list[0])));
  tooMany.request();assert.equal(tooMany.flush(),'unknown');
});

function paragraphs() {
  const parts=[{Start:1,Length:6,BoundLeft:0,BoundTop:100,BoundWidth:120,BoundHeight:40},
    {Start:7,Length:5,BoundLeft:900,BoundTop:200,BoundWidth:60,BoundHeight:40},
    {Start:12,Length:4,BoundLeft:100,BoundTop:300,BoundWidth:150,BoundHeight:40}];
  const range={Start:1,Length:14,BoundLeft:0,BoundTop:100,BoundWidth:960,BoundHeight:240,
    Paragraphs(i,n){return n===1?parts[i-1]:{Count:Math.min(n,parts.length)};},
    get Text(){throw Error('must not read text');}};
  const box={...shape(3,17,0,100,960,240),Fill:{Visible:0},Line:{Visible:0},
    TextFrame:{Orientation:1,HasText:-1,TextRange:range}};
  const para=(n,type=22)=>({Shape:box,EffectType:type,Exit:0,Timing:{TriggerType:1},Paragraph:n});
  return {box,parts,range,para};
}

test('WPP paragraph builds keep unanimated text and the implicit paragraph separator',()=>{
  const {box,para}=paragraphs();
  const f=fixture([box],[para(1),para(2,50),{...para(1),Exit:-1}]);
  for (const step of [0,1,2,3,2,1,0]) {
    f.view.click=step;f.request();
    const a=step===1||step===2?';0,1000,1200,1400':'';
    const b=step>=2?';9000,2000,9600,2400':'';
    assert.equal(f.flush(),'9600,5400'+a+b+';1000,3000,2500,3400');
  }
});

test('paragraph failure cannot remove neighbouring objects or the shape background',()=>{
  const stationary=shape(4,17,400,200,20,50);
  for (const edit of [v=>v.parts[1].Start++,v=>v.parts[2].Length=9,v=>v.parts[1].BoundTop=NaN,
      v=>delete v.range.Paragraphs,v=>v.box.TextFrame.Orientation=2]) {
    const v=paragraphs();edit(v);
    const f=fixture([v.box,stationary],[v.para(1)]);
    f.request();assert.equal(f.flush(),'9600,5400;~0,1000,9600,3400;4000,2000,4200,2500');
  }
  const {box,para}=paragraphs();box.Fill.Visible=-1;
  const f=fixture([box],[para(1)]);f.request();
  assert.equal(f.flush(),'9600,5400;0,1000,9600,3400');
});

test('media play, pause and stop preserve both the media and unrelated text', () => {
  const movie=shape(3,16,0,190,180,120), text=shape(4,17,900,260,60,44);
  for (const type of [83,84,85,150]) {
    const f=fixture([movie,text],[effect(movie,type,2)]);
    f.view.click=1;
    f.request();
    assert.equal(f.flush(),'9600,5400;0,1900,1800,3100;9000,2600,9600,3040');
  }
});

test('click-to-pause on a full-slide video preserves the visible movie bounds', () => {
  const movie=shape(4,16,0,0,960,544);
  for (const type of [83,84,85,150]) {
    const f=fixture([movie]);
    f.slide.TimeLine.InteractiveSequences=collection([collection([effect(movie,type,4)])]);
    f.request();
    assert.equal(f.flush(),'9600,5400;0,0,9600,5400');
  }
});

test('independent triggers affect only their targets and do not consume main clicks', () => {
  const movie=shape(4,16,850,90,150,360), text=shape(5,17,0,190,100,70);
  const f=fixture([movie,text],[effect(text)]);
  const play=effect(movie,83,4), pause=effect(movie,84,4);
  const timeline=f.slide.TimeLine;
  timeline.InteractiveSequences=collection([collection([play,pause]),collection([effect(movie,85,4)])]);
  f.request();assert.equal(f.flush(),'9600,5400;8500,900,9600,4500');
  f.view.click=1;
  f.request(2);assert.equal(f.flush(),'9600,5400;8500,900,9600,4500;0,1900,1000,2600');
  for (const [other,expected] of [
    [effect(movie,2,4),'9600,5400;~8500,900,9600,4500;0,1900,1000,2600'],
    [effect(text,84,4),'9600,5400;8500,900,9600,4500;~0,1900,1000,2600'],
    [effect(text,56,4),'9600,5400;8500,900,9600,4500;0,1900,1000,2600'],
  ]) {
    timeline.InteractiveSequences=collection([collection([play]),collection([pause,other])]);
    f.request(3);assert.equal(f.flush(),expected);
  }
  for (const other of [{EffectType:84},
    {get Shape(){throw new Error('no shape');},EffectType:84}]) {
    timeline.InteractiveSequences=collection([collection([play]),collection([pause,other])]);
    f.request(3);assert.equal(f.flush(),'unknown');
  }
  for (const group of [collection([]),collection(Array(25).fill(play))]) {
    timeline.InteractiveSequences=collection([group]);
    f.request(4);assert.equal(f.flush(),'unknown');
  }
});

test('whole-object fly-ins follow clicks in both directions without disturbing stationary text', () => {
  const body=shape(12,17,22,16,916,504);
  const notes=Array.from({length:12},(_,i)=>shape(30+i,17,i===4?16:300,270,60,36));
  const f=fixture([body,...notes],notes.map(n=>effect(n,2)));
  for (const step of [0,1,4,5,6,12,5,4,0]) {
    f.view.click=step;f.request(step+1);
    const [,fixed,...visible]=f.flush().split(';');
    assert.equal(fixed,'220,160,9380,5200');
    assert.equal(visible.length,step);
    assert.equal(visible.includes('160,2700,760,3060'),step>=5);
    assert.ok(visible.every(box=>!box.startsWith('~')));
  }
  const out=fixture([notes[4]],[effect(notes[4],2,1,-1)]);
  out.request();assert.equal(out.flush(),'9600,5400;160,2700,760,3060');
  out.view.click=1;out.request(2);assert.equal(out.flush(),'9600,5400');
});

test('stepping back before a whole-shape ascend removes only that edge label', () => {
  const body=shape(5,1,42,116,747,387);
  const left=shape(21,5,0,316,154,35), right=shape(19,5,796,241,146,35);
  // Repeated paragraph builds cannot determine visibility of the whole body.
  // They still advance the click index of each independent callout.
  const paragraph=(i,type)=>({Shape:body,Timing:{TriggerType:1},EffectType:type,Exit:0,Paragraph:i});
  const middle=shape(18,5,801,146,109,35), last=shape(20,5,796,428,109,35);
  // Use WPP's EffectType. This entrance is stored as presetID 42 in the file.
  const effects=[paragraph(1,39),effect(middle,2),paragraph(2,39),effect(right,2),
    paragraph(3,2),paragraph(4,2),effect(left,39),paragraph(5,2),effect(last,39)];
  const f=fixture([body,left,right,middle,last],effects);
  f.slide.SlideID=314;
  const doc=f.ctx.bridgeDocumentId(f.ctx.bridgeShowContext());
  let reads=0;
  f.slide.TimeLine.MainSequence.Item=i=>{ reads++; return effects[i-1]; };
  for (const [i,step] of [6,7,8,7,6,7,6].entries()) {
    f.view.click=step;
    f.request(i+1,'',doc);
    const label=step>=7?';0,3160,1540,3510':'';
    assert.equal(f.flush(),'9600,5400;~420,1160,7890,5030'+label+';7960,2410,9420,2760;8010,1460,9100,1810',
      'click '+step);
  }
  assert.equal(reads,effects.length,'cache the sequence, not its current visibility');
});

test('ascend and descend follow entrance and exit without hiding paragraph builds', () => {
  const tag=shape(7,5,0,340,150,40), note=shape(8,17,820,220,140,160);
  for (const type of [39,42]) {
    const partial={Shape:note,Timing:{TriggerType:2},EffectType:type,Exit:0,Paragraph:2};
    const f=fixture([tag,note],[effect(tag,type),partial,effect(tag,type,1,-1)]);
    f.view.GetClickCount=()=>2;
    for (const step of [0,1,2,1,0]) {
      f.view.click=step;f.request();
      const label=step===1?';0,3400,1500,3800':'';
      assert.equal(f.flush(),'9600,5400'+label+';~8200,2200,9600,3800');
    }
  }
});

test('appear, with-previous, fade-out and backstep replay from the first step', () => {
  const a=shape(2,17,0,200,100,50), b=shape(3,17,900,200,60,50);
  const f=fixture([a,b],[effect(a),effect(b,10,2),effect(a,10,1,-1)]);
  f.view.GetClickCount=()=>2;
  const both=';0,2000,1000,2500;9000,2000,9600,2500';
  for (const [step,suffix] of [[0,''],[1,both],[2,';9000,2000,9600,2500'],[1,both],[0,'']]) {
    f.view.click=step;f.request();assert.equal(f.flush(),'9600,5400'+suffix);
  }
});

test('unreadable paragraphs and unsupported effects remain local to their target', () => {
  const a=shape(2,17,0,200,100,50), b=shape(3,17,900,200,60,50);
  const paragraph={Shape:a,Timing:{TriggerType:1},EffectType:1,Exit:0,Paragraph:2};
  for(const e of [paragraph,effect(a,999),effect(a,1,4)]) {
    const f=fixture([a,b],[e]);
    f.request();
    assert.equal(f.flush(),'9600,5400;~0,2000,1000,2500;9000,2000,9600,2500');
  }
  const moving=fixture([a,b],[effect(a,90)]);
  moving.request();assert.equal(moving.flush(),'9600,5400;0,2000,1000,2500;9000,2000,9600,2500');
  moving.view.click=1;moving.request();
  assert.equal(moving.flush(),'9600,5400;~0,2000,1000,2500;9000,2000,9600,2500;~0,0,9600,5400');
});

test('master and layout decorations respect visibility, placeholder and shape-id scope', () => {
  const a=shape(2,17,0,200,100,50);
  const f=fixture([a],[effect(a)]);
  f.slide.Master={Shapes:collection([shape(2,1,0,210,70,90),shape(3,14,0,0,600,400),shape(5,1,0,0,960,540)])};
  f.slide.CustomLayout={Shapes:collection([shape(3,1,900,210,60,40)])};
  f.request();assert.equal(f.flush(),'9600,5400;9000,2100,9600,2500;0,2100,700,3000');
  f.slide.CustomLayout.DisplayMasterShapes=0;
  f.request();assert.equal(f.flush(),'9600,5400;9000,2100,9600,2500');
  f.slide.DisplayMasterShapes=0;
  f.request();assert.equal(f.flush(),'9600,5400');
});

function solid(rgb=0xffffff) {
  return {Type:1,Visible:-1,Transparency:0,ForeColor:{RGB:rgb}};
}

function insetPanel() {
  // 16:9 title layout, measured in EMUs. Its 95.34% height misses the full-bleed rule.
  return {...shape(8,1,145342/12700,159885/12700,11901317/12700,6538231/12700),
    AutoShapeType:1,Rotation:0,HasTextFrame:-1,TextFrame:{HasText:0},
    Fill:solid(),Line:{Visible:0},Shadow:{Visible:0},Glow:{Radius:0},ThreeD:{Visible:0},Reflection:{Type:0}};
}

test('an inset layout background leaves both rails clear without removing real edge content', () => {
  const title=shape(12,17,360,160,230,95);
  const f=fixture([title]);
  f.slide.Background={Fill:solid()};
  f.slide.CustomLayout={Shapes:collection([insetPanel()])};
  f.request();assert.equal(f.flush(),'9600,5400;3600,1600,5900,2550');
  f.slide.Master={Shapes:collection([shape(14,13,0,210,60,70)])};
  f.slide.CustomLayout.Shapes=collection([insetPanel(),shape(15,17,900,210,60,50)]);
  f.request(2);assert.equal(f.flush(),'9600,5400;3600,1600,5900,2550;9000,2100,9600,2600;0,2100,600,2800');
});

test('only an unadorned, empty background rectangle inherited from a layout or master can be skipped', () => {
  const expected='9600,5400;114,126,9486,5274';
  const panel=insetPanel();
  for (const change of [
    {TextFrame:{HasText:-1}}, {Line:{Visible:-1}}, {Fill:solid(0xeeeeff)},
    {Fill:{...solid(),Type:3}}, {Fill:{...solid(),Transparency:0.2}},
    {Shadow:{Visible:-1}}, {Glow:{Radius:1}}, {ThreeD:{Visible:-1}}, {Reflection:{Type:1}},
    {Type:13}, {Type:19}, {Type:1,AutoShapeType:5}, {Type:17},
    {Rotation:undefined}, {Shadow:undefined}, {Glow:undefined}, {Line:undefined},
    {Fill:{...solid(),Visible:-2}}, {Fill:solid(-1)},
    {AutoShapeType:undefined}, {TextFrame:undefined}, {Fill:{Type:1,Visible:-1}},
    {get Fill(){throw new Error('WPS property unavailable');}}
  ]) {
    const f=fixture([]);
    f.slide.Background={Fill:solid()};
    const changed=Object.defineProperties({...panel},Object.getOwnPropertyDescriptors(change));
    f.slide.CustomLayout={Shapes:collection([changed])};
    f.request();assert.equal(f.flush(),expected, Object.keys(change).join(','));
  }
  const f=fixture([panel]);
  f.slide.Background={Fill:solid()};
  f.request();assert.equal(f.flush(),expected);
  const g=fixture([]);
  g.slide.Master={Shapes:collection([panel])};
  g.request();assert.equal(g.flush(),expected);
  g.slide.Background={Fill:solid()};
  g.request(2);assert.equal(g.flush(),'9600,5400');
  g.slide.Master.Shapes=collection([{...panel,Left:0}]);
  g.request(3);assert.equal(g.flush(),'9600,5400;0,126,9371,5274');
  g.slide.Master.Shapes=collection([{...shape(30,6,0,0,960,540),GroupItems:collection([panel])}]);
  g.request(4);assert.equal(g.flush(),expected);
});

test('a shared layout respects the current slide background when using the layer cache', () => {
  const f=fixture([]);
  f.slide.Design={Index:1};
  f.slide.CustomLayout={Index:1,Shapes:collection([insetPanel()])};
  const doc=f.ctx.bridgeDocumentId(f.ctx.bridgeShowContext());
  for (const [id,fill,expected] of [[1,solid(),''],[2,solid(0x909090),';114,126,9486,5274'],
      [3,{...solid(),Type:3},';114,126,9486,5274'],[4,solid(),'']]) {
    f.slide.Background={Fill:fill};
    f.request(id,'',doc);assert.equal(f.flush(),'9600,5400'+expected);
  }
});

test('short-lived layer and animation caches never cross a new show', () => {
  const a=shape(2,17,0,200,100,50);
  const f=fixture([a],[effect(a)]);
  f.slide.Design={Index:1}; f.slide.CustomLayout={Index:2}; f.slide.SlideID=100;
  let layerReads=0, effectReads=0;
  f.slide.Master={Shapes:{Count:1,Item(){layerReads++;return shape(2,1,900,200,60,50);}}};
  f.slide.TimeLine.MainSequence.Item=()=>{effectReads++;return effect(a)};
  const doc=f.ctx.bridgeDocumentId(f.ctx.bridgeShowContext());
  for(let step=0;step<2;step++){
    f.view.click=step;f.request(1+step,'',doc);f.flush();
  }
  assert.deepEqual([layerReads,effectReads],[1,1]);
  f.ctx.bridgeResetGeometry();
  f.request(3,'',doc);f.flush();
  assert.deepEqual([layerReads,effectReads],[2,2]);
});

test('empty master prompts do not reduce the slide or wire limit', () => {
  for (const n of [128,129]) {
    const f=fixture(Array.from({length:n},(_,i)=>shape(i+1,1,10,20,2,2)));
    f.slide.Master={Shapes:collection(Array(8).fill(shape(3,14,0,0,600,400)))};
    f.request();
    assert.equal(f.flush(),n===128?'9600,5400'+';100,200,120,220'.repeat(n):'unknown');
    f.slide.Master={Shapes:collection([shape(1,1,0,40,30,40)])};
    f.request(2);
    assert.equal(f.flush(),'unknown');
  }
});

test('a repeated read reuses the master and animation until the temporary plans expire', () => {
  const a=shape(2,17,0,200,100,50), b=shape(3,17,900,200,60,50);
  const effects=[effect(a)], layers=[shape(1,1,800,200,30,30)];
  const f=fixture([a,b],effects);
  let now=0;
  f.ctx.Date={now:()=>now};
  f.slide.Design={Index:1}; f.slide.CustomLayout={Index:2}; f.slide.SlideID=100;
  f.slide.Master={Shapes:collection(layers)};
  const doc=f.ctx.bridgeDocumentId(f.ctx.bridgeShowContext());
  f.request(1,'',doc);
  assert.equal(f.flush(),'9600,5400;9000,2000,9600,2500;8000,2000,8300,2300');
  effects[0]=effect(b);layers[0].Left=10;
  now=1500;
  f.request(2,'',doc);
  assert.equal(f.flush(),'9600,5400;9000,2000,9600,2500;8000,2000,8300,2300');
  now=10000;
  assert.equal(f.requests.length,2);
  f.request(3,'',doc);
  assert.equal(f.flush(),'9600,5400;0,2000,1000,2500;100,2000,400,2300');
});

test('transparent shapes do not hide their text, shadows or visible outlines', () => {
  const empty={...shape(2,1,0,200,200,50),TextFrame:{HasText:0},
    Fill:{Visible:-1,Transparency:1},Line:{Visible:0}};
  const f=fixture([empty,{...empty,Type:5,Left:1},
    {...empty,Left:2,TextFrame:{HasText:-1}},{...empty,Left:3,Line:{Visible:-1}},
    {...empty,Left:4,Shadow:{Visible:-1}},{...empty,Left:5,Fill:{Visible:-1,Transparency:.99}}]);
  f.request();
  assert.equal(f.flush(),'9600,5400;20,2000,2020,2500;30,2000,2030,2500;40,2000,2040,2500;50,2000,2050,2500');
});

test('picture exports require a valid slot namespace and exclude transformed images', () => {
  const exports=[], token='0a'.repeat(16);
  const pic={...shape(3,13,0,200,200,50),PictureFormat:{},Line:{Visible:0},Shadow:{Visible:0},
    Export(...args){exports.push(args)}};
  const f=fixture([pic,{...pic,Left:800,Width:150,PictureFormat:{CropLeft:5}}]);
  f.request(1,'../../wrong');assert.equal(f.requests.length,0);
  f.request(2);
  assert.equal(f.flush(),'9600,5400;0,2000,2000,2500;8000,2000,9500,2500');
  f.request(3,token);
  assert.equal(f.flush(),'9600,5400;p0:0,2000,2000,2500;8000,2000,9500,2500');
  assert.deepEqual(exports,[['/dev/shm/sidera-layout-'+token+'/0.png',2,64,64,4]]);
  const fallback=fixture([{...pic,Export(){throw new Error('not supported')}}]);
  fallback.request(4,token);assert.equal(fallback.flush(),'9600,5400;0,2000,2000,2500');
});

test('slow effect reads yield and recheck the active step before continuing', () => {
  let now = 0;
  const effects = Array.from({length:24},(_,i)=>({
    get Shape(){ now++; return {Id:i+1}; }, Timing:{TriggerType:1}, EffectType:1, Exit:0
  }));
  const f = fixture([shape(1,17,4,200,25,40)],effects);
  f.ctx.Date = {now:()=>now};
  f.request();
  f.runBatch();
  assert.equal(now,8);
  f.view.click=1;
  assert.equal(f.flush(),'unknown');
  assert.equal(now,8);
});

test('the show window may briefly disappear during a transition', () => {
  const f = fixture([shape(1,17,4,200,25,40)]);
  const win = f.deck.SlideShowWindow;
  f.deck.SlideShowWindow=null;
  f.request();
  f.runBatch();
  assert.equal(f.requests.length,0);
  f.deck.SlideShowWindow=win;
  assert.equal(f.flush(),'9600,5400;40,2000,290,2400');
  f.deck.SlideShowWindow=null;
  f.request(2);
  f.runBatch();
  f.deck.SlideShowWindow=win;
  f.slide.SlideIndex=5;
  assert.equal(f.flush(),'unknown');
  assert.equal(f.reads(),1);
});

test('stale, unsupported or oversized layouts fail independently of the command channel', () => {
  for (const change of [
    f=>{ f.slide.SlideIndex=5; }, f=>{ f.view.click=1; }, f=>{ f.view.CurrentShowPosition=3; },
    f=>{ f.deck.SlideShowWindow=null; }, f=>{ f.deck.PageSetup.SlideWidth=NaN; },
  ]) {
    const f=fixture([]);
    f.request();change(f);
    assert.equal(f.flush(),'unknown');
    assert.equal(f.requests.length,1);
  }
  for (const shapes of [[shape(1,13,0,0,960,540)], Array(129).fill(shape(1,13,0,0,16,16))]) {
    const f=fixture(shapes);
    f.request();
    assert.equal(f.flush(),'unknown');
  }
});

test('recheck the actual view after reading and supersede queued scans', () => {
  const item=shape(1,13,0,0,10,10);
  const f=fixture([item]);
  Object.defineProperty(item,'Left',{get(){ f.slide.SlideIndex=6;return 0; }});
  f.request(1);f.request(2);
  assert.equal(f.flush(),'unknown');
  assert.equal(f.reads(),1);
  assert.equal(f.requests.length,1);
  assert.equal(f.requests[0].searchParams.get('id'),'2');
});
