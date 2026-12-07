/* i18n 回归：语义 key、资源文件分离、静态 HTML、占位符和未翻译字面量。 */
'use strict';
const assert = require('assert');
const fs = require('fs');
const path = require('path');
const vm = require('vm');

let passed = 0;
async function test(name, fn) { await fn(); passed++; console.log('  ok - ' + name); }

const appSrc = require('./app-source');
const i18nSrc = fs.readFileSync(path.join(__dirname, '..', '..', 'frontend', 'i18n.js'), 'utf8');
const html = fs.readFileSync(path.join(__dirname, '..', '..', 'frontend', 'index.html'), 'utf8');
const zh = JSON.parse(fs.readFileSync(path.join(__dirname, '..', '..', 'frontend', 'locales', 'zh-CN.json'), 'utf8'));
const en = JSON.parse(fs.readFileSync(path.join(__dirname, '..', '..', 'frontend', 'locales', 'en-US.json'), 'utf8'));
const keys = Object.keys(zh);

function makeI18N() {
  const sandbox = {
    window: {},
    document: { documentElement: {}, querySelectorAll: () => [] },
    fetch: async (url) => ({
      ok: true,
      json: async () => (url.includes('zh-CN') ? zh : en),
    }),
  };
  vm.createContext(sandbox);
  vm.runInContext(i18nSrc, sandbox);
  return sandbox.window.I18N;
}

(async () => {
  console.log('i18n 回归测试');

  await test('首页标签在英文/简中下分别显示 Home / 主页', async () => {
    const I18N = makeI18N();
    I18N.use('en-US', en);
    assert.strictEqual(I18N.t('nav.home'), 'Home');
    I18N.use('zh-CN', zh);
    assert.strictEqual(I18N.t('nav.home'), '主页');
  });

  await test('setLang 按语言从 locales 加载资源', async () => {
    const I18N = makeI18N();
    await I18N.setLang('en-US');
    assert.strictEqual(I18N.t('nav.home'), 'Home');
    await I18N.setLang('zh-CN');
    assert.strictEqual(I18N.t('nav.home'), '主页');
  });

  await test('首页标签保存语义 titleKey，不在初始化时固化翻译', async () => {
    assert(/titleKey:\s*'nav\.home'/.test(appSrc), '首页标签应保存 titleKey');
    assert(/I18N\.t\(t\.titleKey \|\| 'nav\.home'\)/.test(appSrc), 'renderTabs 未按当前语言翻译首页');
    assert(!/title:\s*I18N\.t\('nav\.home'\)/.test(appSrc), 'S.tabs 仍在初始化时翻译');
  });

  await test('renderTabs 输出的会话栏文本随语言切换（DOM 记录器）', async () => {
    const I18N = makeI18N();
    const start = appSrc.indexOf('function renderTabs');
    const end = appSrc.indexOf('function renderToolrow', start);
    const node = { innerHTML: '' };
    const sandbox = {
      I18N,
      S: { tabs: [{ id: 'home', kind: 'home', titleKey: 'nav.home' }], active: 0 },
      linkById: () => null,
      esc: (s) => String(s ?? ''),
      $: (id) => (id === 'tabbar' ? node : {}),
    };
    vm.createContext(sandbox);
    vm.runInContext(`${appSrc.slice(start, end)}\nthis.__renderTabs = renderTabs;`, sandbox);
    I18N.use('zh-CN', zh);
    sandbox.__renderTabs();
    assert(node.innerHTML.includes('主页'), '简中会话栏应显示“主页”');
    assert(!node.innerHTML.includes('Home'), '简中会话栏不应残留 Home');
    I18N.use('en-US', en);
    sandbox.__renderTabs();
    assert(node.innerHTML.includes('Home'), '英文会话栏应显示 Home');
  });

  await test('key 为语义命名且不含中文', async () => {
    const bad = keys.filter((k) => !/^[a-z][a-z0-9_]*(\.[a-z0-9_]+)+$/.test(k));
    assert.deepStrictEqual(bad, [], `存在非语义/含非法字符的 key: ${JSON.stringify(bad)}`);
    assert.strictEqual(keys.length, new Set(keys).size, '存在重复 key');
    assert(keys.length > 150, `key 数量异常: ${keys.length}`);
  });

  await test('翻译资源分离且两份 key 完全一致', async () => {
    assert(!/const EN\s*=/.test(i18nSrc), 'i18n.js 仍内嵌英文字典');
    assert(!/const ZH\s*=/.test(i18nSrc), 'i18n.js 仍内嵌中文字典');
    assert(!/\.split\('\|'\)/.test(i18nSrc), 'i18n.js 仍保留旧的中文 key 变体逻辑');
    assert.deepStrictEqual(Object.keys(en).sort(), keys.slice().sort(), '中英文 key 不一致');
  });

  await test('英文字典的值不能含中文', async () => {
    const bad = Object.entries(en).filter(([, value]) => /[\u4e00-\u9fff]/.test(value));
    assert.deepStrictEqual(bad, [], `英文界面仍会显示中文: ${JSON.stringify(bad)}`);
  });

  await test('运行时脚本不包含硬编码中文 UI 字面量', async () => {
    const withoutComments = appSrc
      .replace(/\/\*[\s\S]*?\*\//g, '')
      .replace(/\/\/[^\n]*/g, '');
    assert(!/[\u4e00-\u9fff]/.test(withoutComments), '运行时脚本仍有中文 UI 字面量');
  });

  await test('index.html 不保留中文文本兜底', async () => {
    const cleaned = html.replace(/<!--[\s\S]*?-->/g, '');
    const visible = [...cleaned.matchAll(/>([^<>]*[\u4e00-\u9fff][^<>]*)</g)].map((m) => m[1].trim());
    assert.deepStrictEqual(visible, [], `静态 HTML 仍有中文文本节点: ${JSON.stringify(visible)}`);
  });

  await test('所有 data-i18n 静态 key 都有中英文', async () => {
    const staticKeys = [...html.matchAll(/data-i18n(?:-placeholder|-title)?="([^"]+)"/g)].map((m) => m[1]);
    const missing = [...new Set(staticKeys)].filter((k) => !(k in zh) || !(k in en));
    assert.deepStrictEqual(missing, [], `静态 HTML 缺少翻译: ${JSON.stringify(missing)}`);
  });

  await test('所有词典 key 都在前端源码中被引用', async () => {
    const source = appSrc + html;
    const unused = keys.filter((k) => !source.includes(`'${k}'`) && !source.includes(`"${k}"`));
    assert.deepStrictEqual(unused, [], `存在未使用的 key: ${JSON.stringify(unused)}`);
  });

  await test('占位符在中英文资源中保持一致', async () => {
    const placeholders = (s) => [...s.matchAll(/\{([a-zA-Z0-9_]+)\}/g)].map((m) => m[1]).sort();
    const bad = keys.filter((k) => JSON.stringify(placeholders(zh[k])) !== JSON.stringify(placeholders(en[k])));
    assert.deepStrictEqual(bad, [], `占位符不一致: ${JSON.stringify(bad)}`);
  });

  await test('插值和缺失 key 回退到 key 本身', async () => {
    const I18N = makeI18N();
    I18N.use('zh-CN', zh);
    assert(I18N.t('folder.empty_hint', { name: '项目' }).includes('项目'), '命名占位符未替换');
    assert.strictEqual(I18N.t('missing.key'), 'missing.key');
  });

  await test('左下角纯装饰锁已删除', async () => {
    assert(!appSrc.includes('rail-lock'), '运行时脚本仍渲染 rail-lock');
    const css = fs.readFileSync(path.join(__dirname, '..', '..', 'frontend', 'styles.css'), 'utf8');
    assert(!css.includes('.rail-lock'), 'styles.css 仍保留 rail-lock 样式');
  });

  console.log(`\n通过：${passed} 项`);
})().catch((e) => { console.error(e); process.exit(1); });
