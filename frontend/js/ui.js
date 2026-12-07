/* 通用 UI：应用内对话框、密码可见性、脏数据标记与保存。 */
/* ---------- 基础操作 ---------- */
function toast(title, message = '') {
  const el = $('toast');
  el.innerHTML = `<b>${esc(title)}</b>${esc(message)}`;
  el.classList.remove('hidden');
  clearTimeout(toast._t);
  toast._t = setTimeout(() => el.classList.add('hidden'), 4200);
}

/* 应用内对话框：替代 confirm()/prompt()。原生弹窗在 WebView2 里标题会显示
 * "tauri.localhost 显示"，既不美观也带网址感；这里用自绘 modal，标题可控。 */
function showDialog({ title, message = '', input = false, value = '', okText, danger = false, password = false, confirmPassword = false }) {
  return new Promise((resolve) => {
    $('dlg-title').textContent = title || '';
    $('dlg-msg').textContent = message;
    $('dlg-msg').classList.toggle('hidden', !message);
    const field = $('dlg-input');
    const pw = $('dlg-pw');
    const pw2 = $('dlg-pw2');
    const pwWrap = $('dlg-pw-wrap');
    const pw2Wrap = $('dlg-pw2-wrap');
    const pwMsg = $('dlg-pw-msg');
    const pw2Msg = $('dlg-pw2-msg');
    field.classList.toggle('hidden', !input || password);
    field.value = value || '';
    pwWrap.classList.toggle('hidden', !password);
    pw2Wrap.classList.toggle('hidden', !(password && confirmPassword));
    const ok = $('dlg-ok');
    ok.textContent = okText || I18N.t('common.ok');
    ok.classList.toggle('danger-btn', danger);
    $('dlg').classList.remove('hidden');
    if (password) {
      pw.value = '';
      pw2.value = '';
      pw.type = 'password';
      pw2.type = 'password';
      pw.placeholder = I18N.t('field.password');
      pw2.placeholder = I18N.t('dialog.confirm_password');
      bindPasswordEye($('dlg-pw-eye1'), pw);
      bindPasswordEye($('dlg-pw-eye2'), pw2);
      pw.focus();
    } else if (input) {
      field.focus();
      field.select();
    } else {
      $('dlg-ok').focus();
    }

    /** 字段下方的红字/绿字位置始终保留，避免错误出现时对话框跳动。 */
    const setFieldMsg = (el, text, kind) => {
      if (!el) return;
      el.textContent = text || '';
      el.classList.toggle('error', kind === 'error');
      el.classList.toggle('ok', kind === 'ok');
    };

    const passwordState = () => {
      if (window.Logic) return Logic.passwordSetupState(pw.value, pw2.value);
      const validLength = pw.value.trim().length >= 6;
      return {
        password: pw.value ? (validLength ? 'ok' : 'short') : 'empty',
        confirm: !pw2.value ? 'empty' : (pw2.value !== pw.value ? 'mismatch' : (validLength ? 'ok' : 'short')),
        canSubmit: validLength && pw2.value.length > 0 && pw2.value === pw.value,
      };
    };

    let submitted = false;
    const refreshPasswordState = () => {
      if (!password) return passwordState();
      const state = passwordState();
      const shortText = `${I18N.t('error.password_too_short')} · ${I18N.t('error.password_min_length')}`;
      const showShort = state.password === 'short' || (submitted && state.password === 'empty');
      if (state.password === 'empty' && !submitted) {
        setFieldMsg(pwMsg, I18N.t('error.password_min_length'), 'hint');
        pw.removeAttribute('aria-invalid');
      } else if (showShort) {
        setFieldMsg(pwMsg, shortText, 'error');
        pw.setAttribute('aria-invalid', 'true');
      } else {
        setFieldMsg(pwMsg, I18N.t('dialog.password_rule_ok'), 'ok');
        pw.removeAttribute('aria-invalid');
      }
      if (confirmPassword) {
        if (state.confirm === 'empty' && !submitted) {
          setFieldMsg(pw2Msg, I18N.t('dialog.confirm_hint'), 'hint');
          pw2.removeAttribute('aria-invalid');
        } else if (state.confirm === 'empty' && submitted) {
          setFieldMsg(pw2Msg, I18N.t('dialog.confirm_password'), 'error');
          pw2.setAttribute('aria-invalid', 'true');
        } else if (state.confirm === 'mismatch') {
          setFieldMsg(pw2Msg, I18N.t('error.password_mismatch'), 'error');
          pw2.setAttribute('aria-invalid', 'true');
        } else if (state.confirm === 'short') {
          // 上方密码本身太短，第一行已经红字说明；这里只保留“需一致”的提示，避免同一错误刷两遍。
          setFieldMsg(pw2Msg, I18N.t('dialog.confirm_hint'), 'hint');
          pw2.removeAttribute('aria-invalid');
        } else {
          setFieldMsg(pw2Msg, I18N.t('dialog.password_match'), 'ok');
          pw2.removeAttribute('aria-invalid');
        }
      }
      return state;
    };
    refreshPasswordState();

    const finish = (result) => {
      $('dlg').classList.add('hidden');
      ok.removeEventListener('click', onOk);
      $('dlg-cancel').removeEventListener('click', onCancel);
      field.removeEventListener('keydown', onKey);
      pw.removeEventListener('keydown', onKey);
      pw2.removeEventListener('keydown', onKey);
      pw.removeEventListener('input', onPwInput);
      pw2.removeEventListener('input', onPwInput);
      document.removeEventListener('keydown', onGlobalKey, true);
      resolve(result);
    };
    const onOk = () => {
      if (password) {
        submitted = true;
        const state = refreshPasswordState();
        if (!state.canSubmit) {
          (state.password === 'ok' ? pw2 : pw).focus();
          return;
        }
        finish(pw.value);
        return;
      }
      finish(input ? (field.value || null) : true);
    };
    const onCancel = () => finish(password || input ? null : false);
    const onKey = (ev) => {
      if (ev.key !== 'Enter') return;
      ev.preventDefault();
      if (password) {
        const state = refreshPasswordState();
        if (ev.target === pw && state.password === 'ok' && confirmPassword) {
          pw2.focus();
          return;
        }
      }
      onOk();
    };
    const onPwInput = () => refreshPasswordState();
    const onGlobalKey = (ev) => {
      if (ev.key === 'Escape') { ev.preventDefault(); ev.stopPropagation(); onCancel(); }
    };
    ok.addEventListener('click', onOk);
    $('dlg-cancel').addEventListener('click', onCancel);
    field.addEventListener('keydown', onKey);
    pw.addEventListener('keydown', onKey);
    pw2.addEventListener('keydown', onKey);
    pw.addEventListener('input', onPwInput);
    pw2.addEventListener('input', onPwInput);
    document.addEventListener('keydown', onGlobalKey, true);
  });
}
const askConfirm = (title, message, danger = false) => showDialog({ title, message, danger });
const askPrompt = (title, value, opts = {}) => showDialog({ title, input: true, value, ...opts });

/** 眼睛按钮：默认隐藏；点一下变明文，再点恢复。 */
function bindPasswordEye(btn, input) {
  if (!btn || !input) return;
  input.type = 'password';
  btn.classList.remove('revealed');
  btn.setAttribute('aria-label', I18N.t('action.show_password'));
  btn.onclick = () => {
    const reveal = input.type === 'password';
    input.type = reveal ? 'text' : 'password';
    btn.classList.toggle('revealed', reveal);
    btn.setAttribute('aria-label', I18N.t(reveal ? 'action.hide_password' : 'action.show_password'));
    input.focus();
  };
}

function markDirty() {
  S.dirty = true;
  clearTimeout(S.saveTimer);
  S.saveTimer = setTimeout(() => save(), 900);
}

async function save() {
  if (!S.dirty || !S.data || !S.prefs) return;
  S.dirty = false;
  try { await invoke('save_state', { data: S.data, prefs: S.prefs }); }
  catch (e) { S.dirty = true; toast(I18N.t('error.save_failed'), String(e)); }
}

const linkById = (id) => S.data.links.find((l) => l.id === id);
const dirById = (id) => S.data.dirs.find((d) => d.id === id);
const kindLabel = (k) => KIND_LABEL[k] || String(k || '');

function effective(link) {
  return window.Logic.effective(S.data, link);
}

function hostPort(link) {
  return window.Logic.hostPort(link, DEFAULT_PORT[link.kind]);
}

function treeNodes() {
  const q = S.search.trim().toLowerCase();
  if (q || S.filter !== 'all') {
    return S.data.links
      .filter((l) => Logic.matches(l, S.search, S.filter))
      .map((l) => ({ id: l.id, name: l.name, kind: l.kind, host: l.server, isDir: false, depth: 0 }));
  }
  const out = [];
  const byOrder = (a, b) => (a.sort_order ?? 0) - (b.sort_order ?? 0) || a.name.localeCompare(b.name);
  const walk = (parent, depth) => {
    const dirs = S.data.dirs.filter((d) => (d.parent_id ?? null) === parent).sort(byOrder);
    const links = S.data.links.filter((l) => (l.parent_id ?? null) === parent).sort(byOrder);
    for (const d of dirs) {
      out.push({ id: d.id, name: d.name, isDir: true, depth });
      if (S.expanded.has(d.id)) walk(d.id, depth + 1);
    }
    for (const l of links) out.push({ id: l.id, name: l.name, kind: l.kind, host: l.server, isDir: false, depth });
  };
  walk(null, 0);
  return out;
}

/* ---------- 图标 ---------- */
const ICONS = {
  home: '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5"><rect x="2.5" y="2.5" width="6" height="6" rx="1.4"/><rect x="11.5" y="2.5" width="6" height="6" rx="1.4"/><rect x="2.5" y="11.5" width="6" height="6" rx="1.4"/><rect x="11.5" y="11.5" width="6" height="6" rx="1.4"/></svg>',
  remote: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7"><rect x="2" y="4" width="20" height="13" rx="2"/><path d="M8 21h8M12 17v4"/></svg>',
  settings: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.6 1.6 0 00.3 1.8l.1.1-2 2-1.1-.3a1.6 1.6 0 00-1.8.4l-.1.1v2.8h-2.8v-.2a1.6 1.6 0 00-1-1.5 1.6 1.6 0 00-1.8.3l-.1.1-2-2 .1-1.1a1.6 1.6 0 00-.4-1.8l-.1-.1H2.6v-2.8h.2a1.6 1.6 0 001.5-1 1.6 1.6 0 00-.3-1.8l-.1-.1 2-2 1.1.3a1.6 1.6 0 001.8-.4l.1-.1V2.6h2.8v.2a1.6 1.6 0 001 1.5 1.6 1.6 0 001.8-.3l.1-.1 2 2-.1 1.1a1.6 1.6 0 00.4 1.8l.1.1h2.8v2.8h-.2a1.6 1.6 0 00-1.5 1z"/></svg>',
  about: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7"><circle cx="12" cy="12" r="9"/><path d="M12 11v5M12 8h.01"/></svg>',
  dir: '<svg viewBox="0 0 16 16" fill="currentColor"><path d="M2 4h5l1.5 1.5H14V13H2z"/></svg>',
  rdp: '<svg viewBox="0 0 18 18" fill="none" stroke="#3B6EF6" stroke-width="1.4"><rect x="2" y="3" width="14" height="10" rx="1.5"/><path d="M6 16h6"/></svg>',
  ssh: '<svg viewBox="0 0 18 18" fill="none" stroke="#0E9384" stroke-width="1.4"><rect x="2" y="3" width="14" height="11" rx="1.5"/><path d="M5 7l2.5 2L5 11M9 11.5h4"/></svg>',
  telnet: '<svg viewBox="0 0 18 18" fill="none" stroke="#D97706" stroke-width="1.4"><path d="M3 13L6 9 4 5M9 13h6"/></svg>',
};
const CARD_ICON = {
  auth: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7"><circle cx="12" cy="8" r="4"/><path d="M4 21a8 8 0 0116 0"/></svg>',
  setting: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7"><circle cx="12" cy="12" r="3"/><path d="M12 2v3M12 19v3M2 12h3M19 12h3M5 5l2 2M17 17l2 2M19 5l-2 2M7 17l-2 2"/></svg>',
  general: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7"><circle cx="12" cy="12" r="3"/><path d="M12 2v3M12 19v3M2 12h3M19 12h3"/></svg>',
  shield: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7"><path d="M12 2l8 4v6c0 5-3.5 8-8 10-4.5-2-8-5-8-10V6z"/></svg>',
  key: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7"><circle cx="8" cy="15" r="4"/><path d="M11 12l9-9M17 6l2 2"/></svg>',
  folder: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7"><path d="M3 6h6l2 2h10v11H3z"/></svg>',
};
const WARN_ICON = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8"><path d="M12 3l10 18H2z"/><path d="M12 9v5M12 17h.01"/></svg>';
const INFO_ICON = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8"><path d="M12 2l8 4v6c0 5-3.5 8-8 10-4.5-2-8-5-8-10V6z"/><path d="M9 12l2 2 4-4"/></svg>';

