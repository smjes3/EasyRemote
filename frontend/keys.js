/* SSH/Telnet 按键序列翻译：按 PuTTY 设置改写 xterm 默认序列。 */
(function () {
  const XTERM_FKEYS = {
    1: '\x1bOP', 2: '\x1bOQ', 3: '\x1bOR', 4: '\x1bOS',
    5: '\x1b[15~', 6: '\x1b[17~', 7: '\x1b[18~', 8: '\x1b[19~',
    9: '\x1b[20~', 10: '\x1b[21~', 11: '\x1b[23~', 12: '\x1b[24~',
  };

  // PuTTY 的功能键模式只改一部分键，未列出的沿用 xterm 默认。
  // 1=ESC[n~  2=Linux  3=Xterm R6  4=VT400  5=VT100+  6=SCO
  const FKEY_MODES = {
    1: {
      1: '\x1b[11~', 2: '\x1b[12~', 3: '\x1b[13~', 4: '\x1b[14~',
    },
    2: {
      1: '\x1b[[A', 2: '\x1b[[B', 3: '\x1b[[C', 4: '\x1b[[D', 5: '\x1b[[E',
    },
    6: {
      1: '\x1b[M', 2: '\x1b[N', 3: '\x1b[O', 4: '\x1b[P',
      5: '\x1b[Q', 6: '\x1b[R', 7: '\x1b[S', 8: '\x1b[T',
      9: '\x1b[U', 10: '\x1b[V', 11: '\x1b[W', 12: '\x1b[X',
    },
  };

  const FKEY_INDEX = {};
  for (const [idx, seq] of Object.entries(XTERM_FKEYS)) FKEY_INDEX[seq] = Number(idx);

  const HOME_KEYS = ['\x1b[H', '\x1bOH', '\x1b[1~', '\x1b[7~'];
  const END_KEYS = ['\x1b[F', '\x1bOF', '\x1b[4~', '\x1b[8~'];

  // 标准俄文 ЙЦУКЕН 布局（US 物理键位 → Cyrillic）。
  const CYR_LOWER = {
    q: 'й', w: 'ц', e: 'у', r: 'к', t: 'е', y: 'н', u: 'г', i: 'ш', o: 'щ', p: 'з',
    '[': 'х', ']': 'ъ',
    a: 'ф', s: 'ы', d: 'в', f: 'а', g: 'п', h: 'р', j: 'о', k: 'л', l: 'д',
    ';': 'ж', "'": 'э',
    z: 'я', x: 'ч', c: 'с', v: 'м', b: 'и', n: 'т', m: 'ь',
    ',': 'б', '.': 'ю', '/': '.', '`': 'ё',
  };
  const CYR_SHIFT = {};
  for (const [k, v] of Object.entries(CYR_LOWER)) {
    if (/^[a-z]$/.test(k)) CYR_SHIFT[k.toUpperCase()] = v.toUpperCase();
  }
  Object.assign(CYR_SHIFT, {
    '<': 'Б', '>': 'Ю', '?': ',', ':': 'Ж', '"': 'Э',
    '{': 'Х', '}': 'Ъ', '~': 'Ё',
  });

  function cyrChar(ch) {
    if (CYR_LOWER[ch]) return CYR_LOWER[ch];
    if (CYR_SHIFT[ch]) return CYR_SHIFT[ch];
    return null;
  }

  function toCyrillic(text) {
    let out = '';
    for (const ch of text) out += cyrChar(ch) || ch;
    return out;
  }

  function translate(data, opts, ctx) {
    const o = opts || {};
    const c = ctx || {};
    const backspace = Number(o.backspace) || 0;
    const homeEnd = Number(o.home_end) || 0;
    const functionKeys = Number(o.function_keys) || 0;

    // CapsLock 切西里尔：只处理单个可打印字符，Ctrl/Alt 组合与粘贴不碰。
    if (c.capsLockCyr && c.capsOn && data.length === 1) {
      const cyr = cyrChar(data);
      if (cyr) return cyr;
    }

    // 回退键：1=Backspace(^H) 2=Delete(^?)
    if (data === '\x7f' && backspace === 1) return '\x08';
    if (data === '\x08' && backspace === 2) return '\x7f';

    // Home / End：0=默认（保持 xterm 原样） 1=标准（CSI 1~/4~） 2=rxvt（CSI 7~/8~）
    if (HOME_KEYS.includes(data)) {
      if (homeEnd === 0) return data;
      return homeEnd === 2 ? '\x1b[7~' : '\x1b[1~';
    }
    if (END_KEYS.includes(data)) {
      if (homeEnd === 0) return data;
      return homeEnd === 2 ? '\x1b[8~' : '\x1b[4~';
    }

    // 功能键：只翻译 xterm 默认序列，避免误伤普通输入
    const idx = FKEY_INDEX[data];
    if (idx) {
      const table = FKEY_MODES[functionKeys];
      return (table && table[idx]) || data;
    }
    return data;
  }

  const api = { translate, toCyrillic, XTERM_FKEYS };
  if (typeof module !== 'undefined' && module.exports) module.exports = api;
  if (typeof window !== 'undefined') window.TermKeys = api;
})();
