/* 轻量 i18n：翻译资源与代码分离，运行时按语言加载 locales/<lang>.json。
 * key 使用语义命名（如 nav.home、term.connect_failed），不再以源文充当 key。
 * 缺失 key 回退到 key 本身；缺失语言回退 en-US。 */
(function () {
  'use strict';

  const SUPPORTED = ['zh-CN', 'en-US'];
  const DEFAULT_LANG = 'en-US';
  let lang = DEFAULT_LANG;
  let dict = {};

  const normalize = (value) => (value === 'zh-CN' ? 'zh-CN' : 'en-US');

  function t(key, vars) {
    const full = String(key);
    let out = dict[full] != null ? dict[full] : full;
    if (vars) {
      for (const k of Object.keys(vars)) {
        out = out.split('{' + k + '}').join(String(vars[k]));
      }
    }
    return out;
  }

  function applyStatic(root) {
    const scope = root || document;
    scope.querySelectorAll('[data-i18n]').forEach((el) => { el.textContent = t(el.dataset.i18n); });
    scope.querySelectorAll('[data-i18n-placeholder]').forEach((el) => { el.placeholder = t(el.dataset.i18nPlaceholder); });
    scope.querySelectorAll('[data-i18n-title]').forEach((el) => { el.title = t(el.dataset.i18nTitle); });
  }

  function setDictionary(next, data) {
    lang = normalize(next);
    dict = data && typeof data === 'object' ? data : {};
    document.documentElement.lang = lang;
    applyStatic();
  }

  async function load(next) {
    const code = normalize(next);
    try {
      const res = await fetch(`locales/${code}.json`, { cache: 'no-store' });
      if (!res.ok) throw new Error(`locale ${code}: ${res.status}`);
      setDictionary(code, await res.json());
    } catch (e) {
      if (code !== DEFAULT_LANG) return load(DEFAULT_LANG);
      // 资源加载失败时保留 key 作为最后兜底，至少不白屏。
      setDictionary(code, {});
    }
  }

  async function setLang(next) {
    const code = normalize(next);
    if (code === lang && Object.keys(dict).length) {
      document.documentElement.lang = lang;
      applyStatic();
      return;
    }
    return load(code);
  }

  /** 测试/嵌入场景直接注入字典，避免依赖网络。 */
  function use(next, data) {
    setDictionary(next, data);
  }

  window.I18N = {
    t,
    load,
    setLang,
    use,
    applyStatic,
    getLang: () => lang,
    available: SUPPORTED
  };
})();
