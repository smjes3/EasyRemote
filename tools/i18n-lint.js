#!/usr/bin/env node
/* CI i18n 门禁：key 对齐、语义命名、占位符、未使用 key、硬编码中文。 */
'use strict';
const fs = require('fs');
const path = require('path');

const ROOT = path.resolve(__dirname, '..');
const FRONTEND = path.join(ROOT, 'frontend');
const BACKEND = path.join(ROOT, 'src-tauri');
const KEY_RE = /^[a-z][a-z0-9_]*(\.[a-z0-9_]+)+$/;
const CJK_RE = /[\u4e00-\u9fff]/;
const PLACEHOLDER_RE = /\{([a-zA-Z0-9_]+)\}/g;
const errors = [];

function fail(message) { errors.push(message); }
function read(file) { return fs.readFileSync(path.join(ROOT, file), 'utf8').replace(/^\uFEFF/, ''); }
function json(file) { return JSON.parse(read(file)); }
function placeholders(value) {
  return [...String(value).matchAll(PLACEHOLDER_RE)].map((m) => m[1]).sort();
}
function stripComments(source) {
  return source.replace(/\/\*[\s\S]*?\*\//g, '').replace(/\/\/[^\n]*/g, '');
}
function checkDictionary(label, zhFile, enFile) {
  const zh = json(zhFile);
  const en = json(enFile);
  const zhKeys = Object.keys(zh);
  const enKeys = Object.keys(en);
  if (zhKeys.length === 0) fail(`${label}: 中文资源为空`);
  if (JSON.stringify(zhKeys.slice().sort()) !== JSON.stringify(enKeys.slice().sort())) {
    const missingEn = zhKeys.filter((k) => !(k in en));
    const missingZh = enKeys.filter((k) => !(k in zh));
    fail(`${label}: key 不一致，en 缺 ${JSON.stringify(missingEn)}，zh 缺 ${JSON.stringify(missingZh)}`);
  }
  for (const key of zhKeys) {
    if (!KEY_RE.test(key)) fail(`${label}: key 不是语义命名: ${key}`);
    if (!(key in en)) continue;
    if (CJK_RE.test(en[key])) fail(`${label}: 英文值含中文: ${key} = ${JSON.stringify(en[key])}`);
    if (JSON.stringify(placeholders(zh[key])) !== JSON.stringify(placeholders(en[key]))) {
      fail(`${label}: 占位符不一致: ${key} (${JSON.stringify(placeholders(zh[key]))} != ${JSON.stringify(placeholders(en[key]))})`);
    }
  }
  return { zh, en };
}

const FRONTEND_UI_FILES = [
  'frontend/js/core.js',
  'frontend/js/ui.js',
  'frontend/js/render.js',
  'frontend/js/actions.js',
  'frontend/js/shell.js',
  'frontend/js/drag.js',
  'frontend/js/boot.js',
];

function checkFrontend(front) {
  const app = FRONTEND_UI_FILES.map(read).join('\n');
  const html = read('frontend/index.html');
  const source = app + html;
  const keys = Object.keys(front.zh);
  const unused = keys.filter((k) => !source.includes(`'${k}'`) && !source.includes(`"${k}"`));
  if (unused.length) fail(`前端: 存在未使用 key: ${JSON.stringify(unused)}`);

  const literalKeys = [...app.matchAll(/I18N\.t\('([^']+)'\)/g)].map((m) => m[1]);
  const missing = [...new Set(literalKeys)].filter((k) => !(k in front.zh));
  if (missing.length) fail(`前端: I18N.t 调用了不存在的 key: ${JSON.stringify(missing)}`);

  const staticKeys = [...html.matchAll(/data-i18n(?:-placeholder|-title)?="([^"]+)"/g)].map((m) => m[1]);
  const missingStatic = [...new Set(staticKeys)].filter((k) => !(k in front.zh));
  if (missingStatic.length) fail(`前端: HTML 引用了不存在的 key: ${JSON.stringify(missingStatic)}`);

  const noComments = stripComments(app);
  if (CJK_RE.test(noComments)) fail('前端: 运行时脚本仍存在硬编码中文 UI 字面量');
  if (/I18N\.t\('[^']*[\u4e00-\u9fff][^']*'\)/.test(app)) fail('前端: I18N.t 仍以中文源文作为 key');

  const cleanedHtml = html.replace(/<!--[\s\S]*?-->/g, '');
  const visibleCjk = [...cleanedHtml.matchAll(/>([^<>]*[\u4e00-\u9fff][^<>]*)</g)]
    .map((m) => m[1].trim()).filter(Boolean);
  if (visibleCjk.length) fail(`前端: HTML 仍有中文文本节点: ${JSON.stringify(visibleCjk)}`);

  const i18n = read('frontend/i18n.js');
  if (/const\s+(ZH|EN)\s*=/.test(i18n)) fail('前端: i18n.js 仍内嵌字典');
  if (/\.split\('\|'\)/.test(i18n)) fail('前端: i18n.js 仍保留 | 变体逻辑');
}

function backendRustFiles(dir) {
  return fs.readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) return backendRustFiles(full);
    return entry.isFile() && entry.name.endsWith('.rs') ? [full] : [];
  });
}

function checkBackend(dict) {
  const rust = backendRustFiles(path.join(BACKEND, 'src'))
    .map((file) => fs.readFileSync(file, 'utf8'))
    .join('\n');
  const used = new Set();
  for (const m of rust.matchAll(/(?:tr!|text)\(\s*"([a-z][a-z0-9_.]+)"/g)) used.add(m[1]);
  const missing = [...used].filter((k) => !(k in dict.zh));
  if (missing.length) fail(`后端: 代码引用了不存在的 key: ${JSON.stringify(missing)}`);
  if (used.size < 10) fail(`后端: 只解析到 ${used.size} 个翻译 key，正则可能失效`);
}

const frontend = checkDictionary('前端', 'frontend/locales/zh-CN.json', 'frontend/locales/en-US.json');
const backend = checkDictionary('后端', 'src-tauri/locales/zh-CN.json', 'src-tauri/locales/en-US.json');
checkFrontend(frontend);
checkBackend(backend);

if (errors.length) {
  console.error('i18n lint 失败：');
  for (const error of errors) console.error('  - ' + error);
  process.exit(1);
}
console.log(`i18n lint 通过：前端 ${Object.keys(frontend.zh).length} 个 key，后端 ${Object.keys(backend.zh).length} 个 key，占位符/引用/硬编码检查均通过。`);
