/* keys.js 的单元测试：验证 SSH/Telnet 的按键序列翻译。
 * 运行：node frontend/keys.test.js */
'use strict';
const assert = require('assert');
const path = require('path');
const Keys = require(path.join(__dirname, '..', '..', 'frontend', 'keys.js'));

let n = 0;
function test(name, fn) { fn(); n++; console.log('  ok - ' + name); }

console.log('keys.js 单元测试');

test('默认设置不改写任何序列', () => {
  const opts = { backspace: 0, home_end: 0, function_keys: 0 };
  for (const s of ['\x7f', '\x08', '\x1b[H', '\x1b[F', '\x1bOP', '\x1b[15~']) {
    assert.strictEqual(Keys.translate(s, opts), s);
  }
});

test('回退键：Control-H / Control-?', () => {
  assert.strictEqual(Keys.translate('\x7f', { backspace: 1 }), '\x08');
  assert.strictEqual(Keys.translate('\x08', { backspace: 1 }), '\x08');
  assert.strictEqual(Keys.translate('\x7f', { backspace: 2 }), '\x7f');
  assert.strictEqual(Keys.translate('\x08', { backspace: 2 }), '\x7f');
});

test('Home / End：标准与 rxvt 两种序列', () => {
  for (const home of ['\x1b[H', '\x1bOH', '\x1b[1~', '\x1b[7~']) {
    assert.strictEqual(Keys.translate(home, { home_end: 1 }), '\x1b[1~', home);
    assert.strictEqual(Keys.translate(home, { home_end: 2 }), '\x1b[7~', home);
  }
  for (const end of ['\x1b[F', '\x1bOF', '\x1b[4~', '\x1b[8~']) {
    assert.strictEqual(Keys.translate(end, { home_end: 1 }), '\x1b[4~', end);
    assert.strictEqual(Keys.translate(end, { home_end: 2 }), '\x1b[8~', end);
  }
});

test('功能键 ESC[n~：F1-F4 改为 11~14~，F5 起沿用 xterm', () => {
  const o = { function_keys: 1 };
  assert.strictEqual(Keys.translate('\x1bOP', o), '\x1b[11~');
  assert.strictEqual(Keys.translate('\x1bOS', o), '\x1b[14~');
  assert.strictEqual(Keys.translate('\x1b[15~', o), '\x1b[15~');
  assert.strictEqual(Keys.translate('\x1b[24~', o), '\x1b[24~');
});

test('功能键 Linux：F1-F5 改为 [[A..[[E', () => {
  const o = { function_keys: 2 };
  assert.strictEqual(Keys.translate('\x1bOP', o), '\x1b[[A');
  assert.strictEqual(Keys.translate('\x1b[15~', o), '\x1b[[E');
  assert.strictEqual(Keys.translate('\x1b[17~', o), '\x1b[17~');
});

test('功能键 SCO：F1-F12 改为 [M..[X', () => {
  const o = { function_keys: 6 };
  assert.strictEqual(Keys.translate('\x1bOP', o), '\x1b[M');
  assert.strictEqual(Keys.translate('\x1b[15~', o), '\x1b[Q');
  assert.strictEqual(Keys.translate('\x1b[24~', o), '\x1b[X');
});

test('Xterm R6 / VT400 / VT100+ 保持 xterm 默认', () => {
  for (const functionKeys of [3, 4, 5]) {
    const o = { function_keys: functionKeys };
    assert.strictEqual(Keys.translate('\x1bOP', o), '\x1bOP');
    assert.strictEqual(Keys.translate('\x1b[15~', o), '\x1b[15~');
  }
});

test('普通输入与未知序列原样返回', () => {
  const o = { backspace: 1, home_end: 2, function_keys: 6 };
  for (const s of ['a', '中', '\r', '\x1b[A', '\x03', '']) {
    assert.strictEqual(Keys.translate(s, o), s);
  }
});

test('CapsLock 切西里尔：字母与标点按 ЙЦУКЕН 映射', () => {
  const ctx = { capsLockCyr: true, capsOn: true };
  assert.strictEqual(Keys.translate('q', {}, ctx), 'й');
  assert.strictEqual(Keys.translate('Q', {}, ctx), 'Й');
  assert.strictEqual(Keys.translate(',', {}, ctx), 'б');
  assert.strictEqual(Keys.translate('[', {}, ctx), 'х');
  assert.strictEqual(Keys.translate('<', {}, ctx), 'Б');
  assert.strictEqual(Keys.translate('?', {}, ctx), ',');
  assert.strictEqual(Keys.toCyrillic('hello'), 'руддщ');
});

test('CapsLock 切西里尔：关闭时不映射，组合键/粘贴不碰', () => {
  const on = { capsLockCyr: true, capsOn: true };
  assert.strictEqual(Keys.translate('q', {}, { capsLockCyr: true, capsOn: false }), 'q');
  assert.strictEqual(Keys.translate('q', {}, { capsLockCyr: false, capsOn: true }), 'q');
  assert.strictEqual(Keys.translate('\x1b[A', {}, on), '\x1b[A');
  assert.strictEqual(Keys.translate('abc', {}, on), 'abc');
  assert.strictEqual(Keys.translate('\r', {}, on), '\r');
});

test('缺少设置对象时不抛异常', () => {
  assert.strictEqual(Keys.translate('\x1bOP'), '\x1bOP');
  assert.strictEqual(Keys.translate('\x7f', {}), '\x7f');
});

console.log(`\n通过：${n} 项`);
