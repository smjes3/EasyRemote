/* 指针拖拽集成测试：用最小 DOM stub 跑 pointerdown → pointermove → pointerup。 */
'use strict';
const assert = require('assert');
const fs = require('fs');
const path = require('path');
const vm = require('vm');
const Logic = require(path.join(__dirname, '..', '..', 'frontend', 'logic.js'));

const appSrc = require('./app-source');
const start = appSrc.indexOf('let drag = null;');
const endMarker = "window.addEventListener('blur', () => { clearDragState(); drag = null; });";
const end = appSrc.indexOf(endMarker, start) + endMarker.length;
assert(start > 0 && end > start, '无法从运行时脚本提取拖拽事件段');
const dragSrc = appSrc.slice(start, end);

let passed = 0;
function test(name, fn) { fn(); passed++; console.log('  ok - ' + name); }

function fakeClassList(initial = []) {
  const set = new Set(initial);
  return {
    set,
    add: (...names) => names.forEach((n) => set.add(n)),
    remove: (...names) => names.forEach((n) => set.delete(n)),
    contains: (n) => set.has(n),
  };
}

function makeHarness(data, nodeSpecs) {
  const handlers = {};
  const specs = nodeSpecs || [
    ['d1', 10, 50, true],
    ['d2', 50, 90, true],
    ['l1', 90, 130, false],
    ['l2', 130, 170, false],
  ];
  const nodes = specs.map(([id, top, bottom, isDir]) => mkNode(id, top, bottom, isDir));
  function mkNode(id, top, bottom, isDir) {
    return {
      dataset: { id },
      classList: fakeClassList([isDir ? 'grp-h' : 's-item', 'node']),
      getBoundingClientRect: () => ({ top, bottom, height: bottom - top }),
    };
  }
  const list = {
    scrollTop: 0,
    getBoundingClientRect: () => ({ top: 0, bottom: 200 }),
  };
  const detail = {
    classList: fakeClassList(['split-detail']),
    getBoundingClientRect: () => ({ left: 300, right: 700, top: 0, bottom: 400 }),
  };
  const byId = { 'tree-list': list };
  const body = { classList: fakeClassList(), appendChild: (el) => { if (el.id) byId[el.id] = el; } };
  const created = [];

  const document = {
    addEventListener: (type, fn) => { handlers[type] = fn; },
    querySelectorAll: (sel) => {
      if (sel.includes('#tree-list .node')) return nodes;
      return [];
    },
    querySelector: (sel) => (sel === '.split-detail' ? detail : null),
    createElement: () => {
      const el = {
        id: '', style: {}, textContent: '', classList: fakeClassList(),
        remove() { if (el.id) delete byId[el.id]; },
      };
      created.push(el);
      return el;
    },
    body,
  };
  const S = { data, prefs: { expanded: [] }, expanded: new Set(), selected: null };
  const calls = { render: 0, dirty: 0 };
  const ctx = {
    document,
    window: { Logic, addEventListener: () => {} },
    S,
    Logic,
    linkById: (id) => S.data.links.find((l) => l.id === id),
    dirById: (id) => S.data.dirs.find((d) => d.id === id),
    $: (id) => byId[id] || null,
    markDirty: () => { calls.dirty++; },
    render: () => { calls.render++; },
    setTimeout: () => 0,
    console,
  };
  vm.createContext(ctx);
  vm.runInContext(dragSrc, ctx);
  return {
    ctx, handlers, nodes, S, calls, document, detail,
    getGhost: () => byId['drag-ghost'] || null,
    getDropLine: () => byId['drop-line'] || null,
    created,
  };
}

function data() {
  return {
    dirs: [
      { id: 'd1', parent_id: null, name: 'A', sort_order: 0 },
      { id: 'd2', parent_id: null, name: 'B', sort_order: 1 },
    ],
    links: [
      { id: 'l1', parent_id: null, name: 'X', sort_order: 2 },
      { id: 'l2', parent_id: null, name: 'Y', sort_order: 3 },
    ],
  };
}
const order = (d) => Logic.sortedSiblings(d, null).map((n) => n.id).join(',');

function drag(h, srcId, targetY, targetX = 100) {
  const src = h.nodes.find((n) => n.dataset.id === srcId);
  const target = { closest: (sel) => (sel.includes('.node') ? src : null) };
  h.handlers.pointerdown({ button: 0, pointerId: 1, clientX: 100, clientY: 100, target });
  h.handlers.pointermove({ pointerId: 1, clientX: targetX, clientY: targetY, cancelable: true, preventDefault() {} });
  h.handlers.pointerup({ pointerId: 1, clientX: targetX, clientY: targetY });
}

console.log('前端指针拖拽集成测试');

test('拖到目录上半部 → 同级 before，数据顺序与保存均生效', () => {
  const h = makeHarness(data());
  drag(h, 'l1', 55); // d2 区间 50~90，ratio=0.125 → before
  assert.strictEqual(order(h.S.data), 'd1,l1,d2,l2');
  assert.strictEqual(h.calls.dirty, 1);
  assert.strictEqual(h.calls.render, 1);
  assert.strictEqual(h.getGhost(), null, '松手后拖拽幽灵应移除');
  assert.strictEqual(vm.runInContext('suppressClick', h.ctx), true, '拖拽后应抑制误触点击');
});

test('拖到目录中部 → inside，自动展开目标目录', () => {
  const h = makeHarness(data());
  drag(h, 'l2', 30); // d1 区间 10~50，ratio=0.5 → inside
  assert.strictEqual(order(h.S.data), 'd1,d2,l1');
  assert.strictEqual(h.S.data.links.find((l) => l.id === 'l2').parent_id, 'd1');
  assert.strictEqual(h.S.expanded.has('d1'), true);
});

test('拖到列表顶部 → before 首个节点', () => {
  const h = makeHarness(data());
  drag(h, 'l2', 0);
  assert.strictEqual(order(h.S.data), 'l2,d1,d2,l1');
});

test('短距离按下不触发拖拽，不改动数据', () => {
  const h = makeHarness(data());
  const src = h.nodes.find((n) => n.dataset.id === 'l1');
  h.handlers.pointerdown({ button: 0, pointerId: 1, clientX: 100, clientY: 100, target: { closest: () => src } });
  h.handlers.pointerup({ pointerId: 1, clientX: 101, clientY: 100 });
  assert.strictEqual(order(h.S.data), 'd1,d2,l1,l2');
  assert.strictEqual(h.calls.render, 0);
});

test('成环检测：候选列表排除源目录的后代', () => {
  const d = data();
  d.dirs.push({ id: 'd3', parent_id: 'd1', name: 'C', sort_order: 0 });
  const h = makeHarness(d, [
    ['d1', 10, 50, true],
    ['d3', 50, 90, true],
    ['d2', 90, 130, true],
    ['l1', 130, 170, false],
  ]);
  const src = h.nodes[0]; // d1
  h.handlers.pointerdown({ button: 0, pointerId: 1, clientX: 1, clientY: 1, target: { closest: (sel) => (sel.includes('.node') ? src : null) } });
  const cands = vm.runInContext('dragCandidates()', h.ctx);
  assert.strictEqual(cands.some((c) => c.id === 'd3'), false, 'd3 是 d1 的后代，必须排除');
  assert.strictEqual(cands.some((c) => c.id === 'd2'), true);
  h.handlers.pointermove({ pointerId: 1, clientX: 1, clientY: 70, cancelable: true, preventDefault() {} });
  const hint = vm.runInContext('drag.hint', h.ctx);
  assert.notStrictEqual(hint.targetId, 'd3', '落点不应命中被排除的后代目录');
});

test('进入拖动后原地松手 → 取消，不会掉到最下方', () => {
  const h = makeHarness(data());
  const src = h.nodes.find((n) => n.dataset.id === 'l1'); // 90~130
  const target = { closest: (sel) => (sel.includes('.node') ? src : null) };
  h.handlers.pointerdown({ button: 0, pointerId: 1, clientX: 100, clientY: 100, target });
  h.handlers.pointermove({ pointerId: 1, clientX: 100, clientY: 106, cancelable: true, preventDefault() {} });
  h.handlers.pointerup({ pointerId: 1, clientX: 100, clientY: 106 }); // 仍在 l1 自身范围内
  assert.strictEqual(order(h.S.data), 'd1,d2,l1,l2');
  assert.strictEqual(h.calls.render, 0, '取消时不应重绘');
});

test('拖到节点之间的空隙松手 → 落到下一节点之前，不掉到末尾', () => {
  const h = makeHarness(data(), [
    ['d1', 10, 50, true],
    ['d2', 90, 130, true],
    ['l1', 130, 170, false],
    ['l2', 170, 210, false],
  ]);
  drag(h, 'l2', 70); // 70 是 d1/d2 之间的空隙
  assert.strictEqual(order(h.S.data), 'd1,l2,d2,l1');
});

test('pointerup 按松手坐标重算落点，不沿用最后一次移动', () => {
  const h = makeHarness(data());
  const src = h.nodes.find((n) => n.dataset.id === 'l1');
  const target = { closest: (sel) => (sel.includes('.node') ? src : null) };
  h.handlers.pointerdown({ button: 0, pointerId: 1, clientX: 100, clientY: 100, target });
  h.handlers.pointermove({ pointerId: 1, clientX: 100, clientY: 55, cancelable: true, preventDefault() {} });
  assert.deepStrictEqual(vm.runInContext('drag.hint', h.ctx), { targetId: 'd2', position: 'before' });
  h.handlers.pointerup({ pointerId: 1, clientX: 100, clientY: 150 }); // 松手位置改到 l2 下半
  assert.strictEqual(order(h.S.data), 'd1,d2,l2,l1');
});

test('插入线全局唯一：多次移动只创建一条，且不给节点加双蓝线', () => {
  const h = makeHarness(data());
  const src = h.nodes.find((n) => n.dataset.id === 'l1');
  const target = { closest: (sel) => (sel.includes('.node') ? src : null) };
  h.handlers.pointerdown({ button: 0, pointerId: 1, clientX: 100, clientY: 100, target });
  for (const y of [55, 70, 100, 150]) {
    h.handlers.pointermove({ pointerId: 1, clientX: 100, clientY: y, cancelable: true, preventDefault() {} });
  }
  const lines = h.created.filter((el) => el.id === 'drop-line');
  assert.strictEqual(lines.length, 1, '多次 pointermove 不应创建多条插入线');
  assert.strictEqual(lines[0].className, 'drop-line', '插入线必须带 .drop-line class 才能命中样式');
  assert.strictEqual(h.getDropLine(), lines[0]);
  assert.strictEqual(
    h.nodes.some((n) => n.classList.contains('drop-before') || n.classList.contains('drop-after')),
    false,
    '不应再给相邻节点各画一条蓝线'
  );
});

test('拖到选中目录的右侧详情页 → inside，并高亮详情页', () => {
  const h = makeHarness(data());
  h.S.selected = 'd1';
  const src = h.nodes.find((n) => n.dataset.id === 'l2');
  const target = { closest: (sel) => (sel.includes('.node') ? src : null) };
  h.handlers.pointerdown({ button: 0, pointerId: 1, clientX: 100, clientY: 150, target });
  h.handlers.pointermove({ pointerId: 1, clientX: 500, clientY: 150, cancelable: true, preventDefault() {} });
  assert.strictEqual(JSON.stringify(vm.runInContext('drag.hint', h.ctx)),
    JSON.stringify({ targetId: 'd1', position: 'inside', viaDetail: true }));
  assert.strictEqual(h.detail.classList.contains('drop-into'), true, '详情页应有可收纳高亮');
  // 源行纵坐标仍覆盖 150，但横向在详情页，不能误判为“原地松手取消”
  h.handlers.pointerup({ pointerId: 1, clientX: 500, clientY: 150 });
  assert.strictEqual(h.S.data.links.find((l) => l.id === 'l2').parent_id, 'd1');
  assert.strictEqual(h.S.expanded.has('d1'), true);
  assert.strictEqual(h.detail.classList.contains('drop-into'), false, '松手后高亮应清除');
});

test('详情页落点只在选中项是目录时生效', () => {
  const h = makeHarness(data());
  h.S.selected = 'l1'; // 选中的是连接，不是目录
  const src = h.nodes.find((n) => n.dataset.id === 'l2');
  const target = { closest: (sel) => (sel.includes('.node') ? src : null) };
  h.handlers.pointerdown({ button: 0, pointerId: 1, clientX: 100, clientY: 150, target });
  h.handlers.pointermove({ pointerId: 1, clientX: 500, clientY: 150, cancelable: true, preventDefault() {} });
  assert.strictEqual(vm.runInContext('drag.hint', h.ctx), null, '连接详情页不应成为收纳落点');
});

console.log(`\n${passed} 项通过`);
