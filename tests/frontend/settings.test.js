/* settings.js 的单元测试：光标、字号、字体、打开方式。 */
'use strict';
const assert = require('assert');
const path = require('path');
const S = require(path.join(__dirname, '..', '..', 'frontend', 'settings.js'));

let n = 0;
function test(name, fn) { fn(); n++; console.log('  ok - ' + name); }

console.log('settings.js 单元测试');

test('光标：0/1/2/3 分别映射到下划线/方块/下划线/竖线', () => {
  assert.strictEqual(S.cursorStyle(0), 'underline');
  assert.strictEqual(S.cursorStyle(1), 'block');
  assert.strictEqual(S.cursorStyle(2), 'underline');
  assert.strictEqual(S.cursorStyle(3), 'bar');
  assert.strictEqual(S.cursorStyle(undefined), 'underline');
  assert.strictEqual(S.cursorStyle(9), 'underline');
});

test('字号：9-32 原样保留，0/空/越界回退 13', () => {
  assert.strictEqual(S.fontSize(13), 13);
  assert.strictEqual(S.fontSize('18'), 18);
  assert.strictEqual(S.fontSize(9), 9);
  assert.strictEqual(S.fontSize(32), 32);
  assert.strictEqual(S.fontSize(0), 13);
  assert.strictEqual(S.fontSize(''), 13);
  assert.strictEqual(S.fontSize(100), 13);
});

test('字体名：空值回退 Consolas，引号/反斜杠被清理', () => {
  assert.strictEqual(S.fontFamily(''), 'Consolas, "Courier New", monospace');
  assert.strictEqual(S.fontFamily(undefined), 'Consolas, "Courier New", monospace');
  assert.strictEqual(S.fontFamily('Cascadia Mono'), '"Cascadia Mono", Consolas, "Courier New", monospace');
  assert.strictEqual(S.fontFamily('Bad"Font\\Name'), '"BadFontName", Consolas, "Courier New", monospace');
});

test('打开方式：0/1 选项卡，2 后台选项卡，3 独立窗口', () => {
  assert.strictEqual(S.openModeTarget(0), 'tab');
  assert.strictEqual(S.openModeTarget(1), 'tab');
  assert.strictEqual(S.openModeTarget(2), 'bg');
  assert.strictEqual(S.openModeTarget(3), 'win');
  assert.strictEqual(S.openModeTarget(undefined), 'tab');
});

console.log(`\n通过：${n} 项`);
