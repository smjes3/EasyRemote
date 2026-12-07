/* 鼠标动作模式映射：PuTTY 的混合 / xterm / Windows 三种行为。 */
(function () {
  function actionMode(v) {
    if (v === 2) return 'xterm';
    if (v === 3) return 'windows';
    return 'mixed';
  }

  function rightButton(mode) {
    if (mode === 'xterm') return 'extend';
    if (mode === 'windows') return 'menu';
    return 'paste';
  }

  function middleButton(mode) {
    return mode === 'xterm' ? 'paste' : 'extend';
  }

  const api = { actionMode, rightButton, middleButton };
  if (typeof module !== 'undefined' && module.exports) module.exports = api;
  if (typeof window !== 'undefined') window.TermMouse = api;
})();
