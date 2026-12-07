/* width.js 的单元测试：验证 East Asian Ambiguous 宽度补丁。
 * 运行：node frontend/width.test.js */
'use strict';
const assert = require('assert');
const path = require('path');
const Width = require(path.join(__dirname, '..', '..', 'frontend', 'width.js'));

let n = 0;
function test(name, fn) { fn(); n++; console.log('  ok - ' + name); }
const widthOf = (prop) => (prop >> 1) & 3;

console.log('width.js 单元测试');

test('Ambiguous 表命中常见字符，不误伤中文/ASCII', () => {
  assert.strictEqual(Width.isAmbiguous(0x00A1), true); // ¡
  assert.strictEqual(Width.isAmbiguous(0x03B1), true); // α
  assert.strictEqual(Width.isAmbiguous(0x0410), true); // А
  assert.strictEqual(Width.isAmbiguous(0x2500), true); // ─
  assert.strictEqual(Width.isAmbiguous(0x4E2D), false); // 中（Wide）
  assert.strictEqual(Width.isAmbiguous(0x41), false); // A
});

test('开启后把单宽 Ambiguous 改成双宽，关闭后恢复', () => {
  const svc = {
    charProperties(cp) { return (cp << 3) | (1 << 1); },
    wcwidth() { return 1; },
  };
  const term = { _core: { unicodeService: svc } };
  assert.strictEqual(Width.apply(term, true), true);
  assert.strictEqual(widthOf(svc.charProperties(0x03B1, 0)), 2);
  assert.strictEqual(widthOf(svc.charProperties(0x4E2D, 0)), 1);
  assert.strictEqual(svc.wcwidth(0x03B1), 2);
  assert.strictEqual(svc.wcwidth(0x4E2D), 1);

  Width.apply(term, false);
  assert.strictEqual(widthOf(svc.charProperties(0x03B1, 0)), 1);
  assert.strictEqual(svc.wcwidth(0x03B1), 1);
});

test('只改宽度位为 1 的字符，组合字符保持零宽', () => {
  const svc = {
    charProperties(cp) { return (cp << 3) | (cp === 0x0301 ? 0 : 1 << 1); },
  };
  const term = { _core: { unicodeService: svc } };
  Width.apply(term, true);
  assert.strictEqual(widthOf(svc.charProperties(0x0301, 0)), 0);
  assert.strictEqual(widthOf(svc.charProperties(0x03B1, 0)), 2);
});

test('没有 xterm 内部服务时安全返回 false', () => {
  assert.strictEqual(Width.apply({}, true), false);
  assert.strictEqual(Width.apply(null, true), false);
});

console.log(`\n通过：${n} 项`);
