/* 树剪贴板纯逻辑测试：从运行时脚本提取复制/剪切/粘贴相关函数，用内存数据跑。 */
'use strict';
const assert = require('assert');
const fs = require('fs');
const path = require('path');
const vm = require('vm');
const Logic = require(path.join(__dirname, '..', '..', 'frontend', 'logic.js'));

const appSrc = require('./app-source');
const start = appSrc.indexOf('function deleteItem');
const end = appSrc.indexOf('async function renameNode', start);
assert(start > 0 && end > start, '无法从运行时脚本提取剪贴板函数段');
const clipboardSrc = appSrc.slice(start, end);

let passed = 0;
function test(name, fn) { fn(); passed++; console.log('  ok - ' + name); }

function makeHarness(data) {
  let seq = 0;
  const S = { data, selected: null, clipboard: null, expanded: new Set(), tabs: [], active: 0 };
  const byId = (id) => S.data.links.find((l) => l.id === id) || S.data.dirs.find((d) => d.id === id);
  const ctx = {
    S,
    Logic,
    I18N: { t: (s) => s },
    uid: () => `new-${++seq}`,
    dirById: (id) => S.data.dirs.find((d) => d.id === id),
    linkById: (id) => S.data.links.find((l) => l.id === id),
    toast: () => {},
    markDirty: () => {},
    render: () => {},
    closeTerminal: () => {},
    byId,
  };
  vm.createContext(ctx);
  vm.runInContext(clipboardSrc, ctx);
  return { ctx, S };
}

function sample() {
  return {
    dirs: [
      { id: 'd1', parent_id: null, name: 'A', sort_order: 0 },
      { id: 'd2', parent_id: 'd1', name: 'B', sort_order: 0 },
    ],
    links: [
      { id: 'l1', parent_id: 'd1', name: 'child', sort_order: 1, server: '10.0.0.1', putty: { charset: 'GBK' } },
    ],
  };
}

console.log('剪贴板 / 子树复制测试');

test('复制目录：生成新 id、保留子节点与设置', () => {
  const { ctx, S } = makeHarness(sample());
  const newId = ctx.cloneSubtree('d1', null);
  assert.ok(newId && newId !== 'd1');
  const copied = S.data.dirs.find((d) => d.id === newId);
  assert.strictEqual(copied.name, 'A');
  assert.strictEqual(copied.parent_id, null);
  const child = S.data.links.find((l) => l.parent_id === newId);
  assert.ok(child);
  assert.notStrictEqual(child.id, 'l1');
  assert.strictEqual(child.server, '10.0.0.1');
  assert.strictEqual(child.putty.charset, 'GBK');
});

test('祖先关系检测：目标在源目录内部时应拒绝粘贴', () => {
  const { ctx, S } = makeHarness(sample());
  assert.strictEqual(ctx.isDescendant('d1', 'd2'), true);
  assert.strictEqual(ctx.isDescendant('d2', 'd1'), false);
  S.selected = 'd2';
  S.clipboard = { id: 'd1', cut: false };
  ctx.pasteItem('d2');
  assert.strictEqual(S.data.dirs.length, 2, '不应把目录粘进自己的子目录');
});

test('复制连接：粘到目录内部，原连接保留', () => {
  const { ctx, S } = makeHarness(sample());
  S.clipboard = { id: 'l1', cut: false };
  S.selected = 'd2';
  ctx.pasteItem('d2');
  assert.strictEqual(S.data.links.length, 2);
  assert.ok(S.data.links.some((l) => l.id === 'l1'));
  const copy = S.data.links.find((l) => l.id !== 'l1');
  assert.strictEqual(copy.parent_id, 'd2');
  assert.strictEqual(copy.name, 'child');
  assert.strictEqual(S.selected, copy.id);
});

test('剪切连接：粘贴后原连接删除，只留新副本', () => {
  const { ctx, S } = makeHarness(sample());
  S.clipboard = { id: 'l1', cut: true };
  S.selected = 'd2';
  ctx.pasteItem('d2');
  assert.strictEqual(S.data.links.length, 1);
  assert.ok(!S.data.links.some((l) => l.id === 'l1'));
  const copy = S.data.links[0];
  assert.strictEqual(copy.parent_id, 'd2');
  assert.strictEqual(copy.name, 'child');
  assert.strictEqual(S.clipboard, null);
});

test('删除目录：级联删除子目录和连接，不误删其他根节点', () => {
  const data = sample();
  data.dirs.push({ id: 'd3', parent_id: null, name: 'Keep', sort_order: 1 });
  data.links.push({ id: 'l2', parent_id: 'd3', name: 'keep-child', sort_order: 1 });
  const { ctx, S } = makeHarness(data);
  ctx.deleteItem('d1');
  assert.deepStrictEqual(S.data.dirs.map((d) => d.id), ['d3']);
  assert.deepStrictEqual(S.data.links.map((l) => l.id), ['l2']);
});

console.log(`\n通过：${passed} 项`);
