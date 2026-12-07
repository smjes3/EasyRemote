/* 汇总运行时前端脚本，供测试按页面加载顺序做静态检查和切片。 */
'use strict';
const fs = require('fs');
const path = require('path');

const ORDER = [
  'core.js',
  'ui.js',
  'render.js',
  'actions.js',
  'shell.js',
  'drag.js',
  'boot.js',
];

module.exports = ORDER
  .map((name) => fs.readFileSync(path.join(__dirname, '..', '..', 'frontend', 'js', name), 'utf8'))
  .join('\n');
