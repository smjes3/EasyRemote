/* 终端外观/启动方式的纯函数，方便在 Node 里单测。
 * 运行：node frontend/settings.test.js */
(function () {
  const CURSOR_STYLES = ['block', 'underline', 'bar'];

  // 光标：0 使用默认（下划线） 1 方块 2 下划线 3 竖线
  function cursorStyle(cursor) {
    const n = Number(cursor) || 2;
    return CURSOR_STYLES[n - 1] || 'underline';
  }

  // 字号：与详情页输入框的 min/max 保持一致，越界回退 13
  function fontSize(size) {
    const n = Number(size);
    return Number.isFinite(n) && n >= 9 && n <= 32 ? n : 13;
  }

  // 字体名：去掉可能破坏 CSS 的引号/反斜杠，空值回退 Consolas
  function fontFamily(name) {
    const n = String(name || '').replace(/["\\]/g, '').trim();
    return n ? `"${n}", Consolas, "Courier New", monospace` : 'Consolas, "Courier New", monospace';
  }

  // 打开方式：0 默认 1 选项卡 2 后台选项卡 3 独立窗口
  function openModeTarget(mode) {
    const n = Number(mode) || 0;
    return n === 3 ? 'win' : n === 2 ? 'bg' : 'tab';
  }

  const api = { cursorStyle, fontSize, fontFamily, openModeTarget, CURSOR_STYLES };
  if (typeof module !== 'undefined' && module.exports) module.exports = api;
  if (typeof window !== 'undefined') window.TermSettings = api;
})();
