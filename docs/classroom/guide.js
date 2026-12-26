'use strict';
const $ = (s, root = document) => root.querySelector(s);
const $$ = (s, root = document) => [...root.querySelectorAll(s)];
const el = (tag, text, cls) => {
  const e = document.createElement(tag);
  if (text != null) e.textContent = text;
  if (cls) e.className = cls;
  return e;
};
const pages = $$('article');
const roles = $$('section[data-role]');
const roleFor = p => p.closest('section');
const title = p => p.dataset.short;
const number = i => String(i).padStart(2, '0');
const link = (p, text, cls) => {
  const a = el('a', text, cls);
  a.href = '#' + p.id;
  return a;
};
let current;
function makeContents() {
  const nav = $('#nav'), select = $('#jump');
  nav.append(link(pages[0], '使用索引', 'index-link'));
  select.add(new Option('使用索引', 'index'));
  const printList = $('#print-options');
  function printChoice(label, key) {
    const b = el('button', label);
    b.onclick = () => {
      $('#print-menu').close();
      document.body.dataset.print = key;
      window.print();
    };
    printList.append(b);
  }
  printChoice('当前页', 'one');
  printChoice('全册 · 含索引', 'all');
  for (const role of roles) {
    const name = role.dataset.name, group = $$('article', role);
    const set = el('div', null, 'group');
    const block = el('div', null, 'book');
    block.dataset.role = set.dataset.role = role.dataset.role;
    set.append(link(group[0], name, 'role-label'));
    const intro = link(group[0]);
    intro.append(el('b', name), el('span', role.dataset.desc));
    block.append(intro);
    const list = el('div');
    group.forEach((p, i) => {
      const a = link(p, title(p), 'chapter');
      a.prepend(el('span', number(i + 1)));
      set.append(a);
      select.add(new Option(name + '　' + title(p), p.id));
      const idx = pages.indexOf(p);
      const row = link(p);
      row.append(el('span', title(p)), el('b', number(idx + 1), 'printed'));
      list.append(row);
      const head = el('header', null, 'running');
      head.append(el('span', '星罗教室手册', 'printed'),el('strong', name),el('span', title(p)));
      const count = el('b', number(i+1) + ' / ' + number(group.length));
      head.append(count);
      p.prepend(head);
      const foot = el('footer', null, 'printed');
      foot.append(el('span', 'Sidera 3.3  /  Linux'),el('span', name + '　·　' + title(p)), el('b', number(i+1), 'leaf'), el('b', number(idx+1), 'folio'));
      p.append(foot);
    });
    nav.append(set);
    block.append(list);
    $('#directory').append(block);
    printChoice(name + '分册', role.dataset.role);
  }
  select.onchange = () => location.hash = select.value;
  $('#print').onclick = () => $('#print-menu').showModal();
}
function showPage() {
  const id = location.hash.slice(1);
  current = pages.find(p => p.id === id) || $('#index');
  const role = roleFor(current);
  document.body.dataset.print = role ? role.dataset.role : 'all';
  document.body.dataset.role = role ? role.dataset.role : 'teacher';
  pages.forEach(p => p.classList.toggle('current', p === current));
  $$('#nav a').forEach(a => {
    a.removeAttribute('aria-current');
    if (a.hash === '#' + current.id && !a.matches('.role-label')) a.setAttribute('aria-current', 'page');
  });
  $('#jump').value = current.id;
  const turn = $('#turn');
  turn.replaceChildren();
  const i = pages.indexOf(current);
  const prev = pages[i-1], next = pages[i+1];
  if (prev) turn.append(link(prev, '←　' + title(prev)));
  if (next) turn.append(link(next, (role !== roleFor(next) ? roleFor(next).dataset.name + '　·　' : '') + title(next) + '　→', 'next'));
  else turn.append(link(pages[0], '回到使用索引　↑', 'next'));
  closeSearch();
  document.title = (role ? role.dataset.name + ' · ' + title(current) + ' | ' : '') + '星罗教室手册';
  $('#reading').focus({preventScroll:true});
  window.scrollTo(0,0);
}
function closeSearch() { $('#results').hidden = true; $('#query').value = ''; }
function searchSetup() {
  const clean = s => s.toLowerCase().replace(/[\s「」？，。？！〝〞、]/gu, '');
  const index = pages.map(p => {
    const lines = $$('h1,h2,h3,p,li,label,tr,dd,figcaption,pre',p).map(e => e.textContent.trim());
    return {p,lines,body:clean(lines.join(' ') + p.dataset.keys + title(p))};
  });
  const query = $('#query'), results = $('#results');
  query.oninput = () => {
    results.replaceChildren();
    const keys = query.value.trim().split(/\s+/).map(clean).filter(Boolean);
    results.hidden = !keys.length;
    if (results.hidden) return;
    const hits = index.filter(x => keys.every(k => x.body.includes(k)))
      .sort((a,b) => Number(clean(b.p.dataset.keys).includes(keys[0])) - Number(clean(a.p.dataset.keys).includes(keys[0])));
    for (const {p,lines} of hits) {
      const a = link(p);
      const name = roleFor(p)?.dataset.name || '全册';
      const line = lines.find(l => clean(l).includes(keys[0])) || $('h1',p).textContent;
      a.append(el('b', name + '　/　' + title(p)), el('span', line));
      a.onclick = e => {
        e.preventDefault();
        if (location.hash !== a.hash) history.pushState(null, '', a.hash);
        showPage();
        const match = $$('h1,h2,h3,p,li,label,tr,dd,figcaption,pre',p).find(t => clean(t.textContent).includes(keys[0]));
        if (!match) return;
        const issue = match.closest('.faults > div');
        if (issue) openIssue(issue,true);
        match.scrollIntoView({block:'center'});
        match.classList.add('found');
        setTimeout(() => match.classList.remove('found'), 2400);
      };
      results.append(a);
    }
    if (!hits.length) results.append(el('p','没找到。换个短词试试，如“截图”“联动”或“黑屏”。'));
  };
  $('#search').onkeydown = e => {
    const items = $$('a',results);
    if (e.key === 'Escape') {closeSearch();query.focus();}
    if (e.key === 'Enter' && e.target === query) items[0]?.click();
    if (/^Arrow(Up|Down)$/.test(e.key)) {
      e.preventDefault();
      (items[items.indexOf(e.target)+(e.key==='ArrowDown'?1:-1)]||query).focus();
    }
  };
  document.addEventListener('click', e => { if (!$('#search').contains(e.target)) closeSearch(); });
}
function openIssue(box,yes) {
  box.classList.toggle('open',yes);
  $('button',box).setAttribute('aria-expanded',String(yes));
  $('#expand').textContent = $('#faults > div:not(.open)') ? '全部展开' : '全部收起';
}
function examples() {
  const issues = $$('#faults > div');
  issues.forEach((box, i) => {
    const h = $('h3',box), b = el('button', h.textContent);
    $('p',box).id = 'answer-' + i;
    b.setAttribute('aria-controls','answer-' + i);
    h.replaceChildren(b);
    b.onclick = () => openIssue(box,!box.classList.contains('open'));
    openIssue(box,i === 0);
  });
  $('#expand').onclick = () => {
    const yes = !!$('#faults > div:not(.open)');
    issues.forEach(box => openIssue(box,yes));
  };
  const zoom = $('#zoom');
  $$('figure img').forEach(img => {
    img.tabIndex = 0;
    img.setAttribute('role','button');
    img.setAttribute('aria-label','放大图片，' + img.alt);
    img.onclick = () => {
      const z = $('img',zoom);
      z.src = img.src; z.alt = img.alt;
      z.classList.remove('original');
      $('p',zoom).textContent = img.alt + '。点图可在原图和适应窗口之间切换。';
      zoom.showModal();
      $('div',zoom).scrollTo(0,0);
    };
    img.onkeydown = e => {if(['Enter',' '].includes(e.key)){e.preventDefault();img.click();}};
  });
  $('#zoom img').onclick = e => e.target.classList.toggle('original');
  $$('dialog').forEach(d => d.onclick = e => {if(e.target === d)d.close();});
  for (const list of $$('.checks')) {
    const inputs = $$('input',list);
    const count = $('span',list.previousElementSibling);
    const reset = el('button','重新检查','textbtn screen');
    list.previousElementSibling.append(reset);
    const refresh = () => {
      count.textContent = inputs.filter(c=>c.checked).length + ' / ' + inputs.length;
      reset.disabled = inputs.every(c=>!c.checked);
    };
    list.onchange = refresh;
    reset.onclick = () => {inputs.forEach(i => i.checked=false);refresh();};
    refresh();
  }
  const pkg = () => {
    const arch = $('#arch').value, deb = arch === 'x86_64' ? 'amd64' : 'arm64';
    const file = ['sidera_3.3-Electro-stable.2_'+deb+'.deb','sidera-3.3-Electro.stable.2.'+arch+'.rpm','sidera-3.3_electro_stable.2-1-'+arch+'.pkg.tar.zst'][$('#os').selectedIndex];
    $('#package').textContent = 'stable.2 示例　' + file;
  };
  $('#os').onchange = $('#arch').onchange = pkg;
  pkg();
  const form = $('#ticket'), out = $('#ticketout'), area = $('textarea',out);
  form.onsubmit = e => {
    e.preventDefault();
    const fields = $$('input',form);
    if (fields.every(i=>!i.value.trim())) {fields[0].focus();fields[0].setCustomValidity('请至少填写一项。');fields[0].reportValidity();return;}
    area.value = ['星罗教室报修',...fields.map(i=>i.parentElement.firstChild.textContent+'　'+(i.value.trim() || '未记录'))].join('\n');
    out.hidden = false;
    $('span',out).textContent = '';
    area.focus();
  };
  form.onreset = form.oninput = () => {out.hidden = true; area.value='';$('input',form).setCustomValidity('');};
  $('#copy-ticket').onclick = async () => {
    area.select();
    try {
      await navigator.clipboard.writeText(area.value);
      $('span',out).textContent='已复制';
    } catch { $('span',out).textContent='文字已选中，可按 Ctrl+C 复制或长按拷贝。'; }
  };
}

// Strokes use relative coordinates so the practice area can follow the window.
function practice() {
  const pad = $('#ink'), ctx = pad.getContext('2d'), note = $('#pad-note');
  let strokes = [], backup = [], firstUndo = 0, active = null, tool = 'pen', w = 0, h = 0;
  const setTool = name => {
    tool = name;
    for (const b of $$('[data-tool]')) b.setAttribute('aria-pressed',String(b.dataset.tool===tool));
    pad.style.cursor = tool === 'erase' ? 'cell' : 'crosshair';
  };
  const draw = s => {
    ctx.globalCompositeOperation = s.tool === 'erase' ? 'destination-out' : 'source-over';
    ctx.lineWidth = s.tool === 'erase' ? 25 : 3;
    ctx.strokeStyle = '#bc4130';
    ctx.lineCap = ctx.lineJoin = 'round';
    ctx.beginPath();
    const [x,y] = s.points[0];
    ctx.moveTo(x*w-.02,y*h);
    for (const [u,v] of s.points) ctx.lineTo(u*w,v*h);
    ctx.stroke();
  };
  function update(text) {
    ctx.clearRect(0,0,w,h);
    strokes.forEach(draw);
    if (active) draw(active);
    if (text) note.textContent=text;
    $('#clear').disabled = strokes.length === 0;
    firstUndo = Math.max(firstUndo, strokes.length - 12);
    $('#undo').disabled = strokes.length <= firstUndo;
    $('#recover').hidden = backup.length === 0;
    $('#clear').hidden = backup.length > 0;
  }
  const resize = () => {
    if (!pad.clientWidth) return;
    w=pad.clientWidth; h=pad.clientHeight;
    const d = Math.min(devicePixelRatio||1,3);
    pad.width = w*d;pad.height = h*d;
    ctx.setTransform(d,0,0,d,0,0);
    update();
  };
  new ResizeObserver(resize).observe(pad);
  const point = e => {
    const r=pad.getBoundingClientRect();
    return [(e.clientX-r.left)/w,(e.clientY-r.top)/h];
  };
  pad.onpointerdown = e => {
    if (active || e.button !== 0 || (tool==='erase' && !strokes.length)) return;
    pad.setPointerCapture(e.pointerId);
    active = {id:e.pointerId,tool,points:[point(e)]};
    draw(active);
  };
  pad.onpointermove = e => {
    if (e.pointerId !== active?.id) return;
    const last = active.points[active.points.length-1], next = point(e);
    active.points.push(next);
    draw({tool:active.tool,points:[last,next]});
  };
  pad.onpointerup = e => {
    if (e.pointerId !== active?.id) return;
    strokes.push(active); active=null;backup=[];
    update('点「撤销」退回一步。试试「清空」后先不写，直接点「恢复」。');
  };
  pad.onpointercancel = pad.onlostpointercapture = e => {
    if (e.pointerId === active?.id) {active=null;update();}
  };
  for (const b of $$('[data-tool]')) b.onclick = () => setTool(b.dataset.tool);
  $('#clear').onclick = () => {
    backup=strokes;strokes=[];firstUndo=0;
    update('这一页刚清空。现在可以点「恢复」，重新写字后就不能恢复这次清空了。');
  };
  $('#recover').onclick = () => {
    strokes=backup;backup=[];setTool('pen');
    update('圈回来了。实际使用时，清空后要在原来的模式和页码恢复。');
  };
  $('#undo').onclick = () => {strokes.pop();update('已撤销最后一次操作。');};
  $('#demo').onclick = () => {
    const box = $('.paper > div');
    const nodes = [...box.childNodes].filter(n=>n.nodeType===3);
    const r=pad.getBoundingClientRect();
    for(const n of nodes) {
      const match = /[35] 米/.exec(n.textContent);
      if (!match) continue;
      const range=document.createRange();
      range.setStart(n,match.index);range.setEnd(n,match.index+3);
      const word=range.getBoundingClientRect(), points=[];
      for (let i=0;i<=66;i++) {
        const a=i/10;
        points.push([(word.left-r.left+word.width/2+(word.width/2+8)*Math.cos(a))/w,
                     (word.top-r.top+word.height/2+(word.height/2+3)*Math.sin(a))/h]);
      }
      strokes.push({tool:'pen',points});
    }
    backup=[];setTool('pen');update('两个圈各是一笔。试试只撤销最后一个圈。');
  };
  update();
}
function printFields(){
  for(const f of $$('#ticket input,.remarks textarea,.record input')) {
    const v = el('span',null,'printed value');
    f.after(v);
    const sync = () => {v.textContent = f.value;};
    f.addEventListener('input',sync);
    window.addEventListener('beforeprint',sync);
    f.form?.addEventListener('reset',()=>v.textContent='');
  }
}
makeContents();
searchSetup();
examples();
practice();
printFields();
document.body.classList.add('ready');
window.addEventListener('hashchange',showPage);
window.addEventListener('afterprint',()=>document.body.dataset.print=roleFor(current)?.dataset.role||'all');
showPage();
