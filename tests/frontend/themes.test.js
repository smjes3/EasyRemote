/* themes.js 的单元测试：配色方案数量、键名与回退行为。
 * 运行：node frontend/themes.test.js */
'use strict';
const assert = require('assert');
const path = require('path');

global.window = {};
require(path.join(__dirname, '..', '..', 'frontend', 'themes.js'));
const THEMES = global.window.THEMES;

let n = 0;
function test(name, fn) { fn(); n++; console.log('  ok - ' + name); }

console.log('themes.js 单元测试');

test('内置 207 套配色：默认配色在前，旧版方案完整保留', () => {
  const names = THEMES.names();
  assert.strictEqual(names.length, 207);
  assert.strictEqual(names[0], '默认配色');
  assert.ok(names.includes('3024 Day'));
  assert.ok(names.includes('Dracula'));
  assert.ok(names.includes('Zenburn'));
  assert.strictEqual(new Set(names).size, names.length, '方案名不能重复');
});

test('每套配色都有前景/背景/光标与 16 个 ANSI 颜色', () => {
  const keys = ['black', 'red', 'green', 'yellow', 'blue', 'magenta', 'cyan', 'white',
    'blackBright', 'redBright', 'greenBright', 'yellowBright',
    'blueBright', 'magentaBright', 'cyanBright', 'whiteBright'];
  for (const name of THEMES.names()) {
    const th = THEMES.get(name);
    for (const k of ['foreground', 'background', 'cursor', ...keys]) {
      assert.match(th[k], /^#[0-9a-f]{6}$/i, `${name}.${k} 不是合法颜色：${th[k]}`);
    }
  }
});

test('按名称取到正确背景色', () => {
  assert.strictEqual(THEMES.get('Dracula').background, '#1e1f29');
  assert.strictEqual(THEMES.get('Solarized Light').background, '#fcf4dc');
  assert.strictEqual(THEMES.get('Monokai').foreground, '#f8f8f2');
  assert.strictEqual(THEMES.get('3024 Day').background, '#f7f7f7');
});

test('未知方案回退到默认配色', () => {
  assert.strictEqual(THEMES.get('不存在的方案').background, '#0c0c0c');
  assert.strictEqual(THEMES.get('').background, '#0c0c0c');
});

console.log(`\n通过：${n} 项`);
