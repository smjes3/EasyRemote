/* 密码显示控件测试：确认详情页/解锁页使用同一套眼睛按钮。 */
'use strict';
const assert = require('assert');
const fs = require('fs');
const path = require('path');
const vm = require('vm');

const ROOT = path.join(__dirname, '..', '..');
const read = (file) => fs.readFileSync(path.join(ROOT, file), 'utf8');
const renderSrc = read('frontend/js/render.js');
const start = renderSrc.indexOf('const PASSWORD_EYE_ICONS');
const end = renderSrc.indexOf('const RDP_PERF', start);
assert(start > 0 && end > start, '无法从 render.js 提取密码眼睛组件');

const ctx = {
  I18N: { t: (key) => (key === 'action.hide_password' ? 'Hide password' : 'Show password') },
  esc: (value) => String(value),
};
vm.createContext(ctx);
vm.runInContext(`${renderSrc.slice(start, end)}\nthis.eye = passwordEyeButton;`, ctx);

let passed = 0;
function test(name, fn) { fn(); passed++; console.log('  ok - ' + name); }

console.log('密码显示控件测试');

test('默认状态只显示眼睛图标，不带“显示”文字按钮', () => {
  const html = ctx.eye(false);
  assert(html.includes('class="pw-eye"'));
  assert(html.includes('data-act="toggle-pw"'));
  assert(html.includes('aria-label="Show password"'));
  assert(html.includes('aria-pressed="false"'));
  assert(html.includes('eye-open'));
  assert(html.includes('eye-off'));
  assert(!html.includes('>显示<'));
});

test('明文状态切换为 hidden 图标并更新无障碍标签', () => {
  const html = ctx.eye(true);
  assert(html.includes('class="pw-eye revealed"'));
  assert(html.includes('aria-label="Hide password"'));
  assert(html.includes('aria-pressed="true"'));
});

test('解锁页和详情页共用眼睛按钮，原生密码按钮被隐藏', () => {
  const html = read('frontend/index.html');
  const css = read('frontend/styles.css');
  assert(html.includes('id="login-pw-eye"'));
  assert(html.includes('class="pw-eye"'));
  assert(renderSrc.includes('passwordEyeButton(showPw)'));
  assert(css.includes('::-ms-reveal'));
  assert(css.includes('.pwfield .pw-eye'));
});

test('旧的“显示/隐藏”文本 key 已移除', () => {
  const zh = JSON.parse(read('frontend/locales/zh-CN.json'));
  const en = JSON.parse(read('frontend/locales/en-US.json'));
  assert(!('action.show' in zh));
  assert(!('action.hide' in zh));
  assert(!('action.show' in en));
  assert(!('action.hide' in en));
});
