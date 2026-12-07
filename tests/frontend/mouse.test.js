/* mouse.js 的单元测试：鼠标动作到三键行为的映射。
 * 运行：node frontend/mouse.test.js */
'use strict';
const assert = require('assert');
const path = require('path');
const Mouse = require(path.join(__dirname, '..', '..', 'frontend', 'mouse.js'));

let n = 0;
function test(name, fn) { fn(); n++; console.log('  ok - ' + name); }

console.log('mouse.js 单元测试');

test('默认/混合：中键扩展，右键粘贴', () => {
  assert.strictEqual(Mouse.actionMode(0), 'mixed');
  assert.strictEqual(Mouse.rightButton('mixed'), 'paste');
  assert.strictEqual(Mouse.middleButton('mixed'), 'extend');
});

test('xterm：右键扩展，中键粘贴', () => {
  assert.strictEqual(Mouse.actionMode(2), 'xterm');
  assert.strictEqual(Mouse.rightButton('xterm'), 'extend');
  assert.strictEqual(Mouse.middleButton('xterm'), 'paste');
});

test('Windows：中键扩展，右键菜单', () => {
  assert.strictEqual(Mouse.actionMode(3), 'windows');
  assert.strictEqual(Mouse.rightButton('windows'), 'menu');
  assert.strictEqual(Mouse.middleButton('windows'), 'extend');
});

console.log(`\n通过：${n} 项`);
