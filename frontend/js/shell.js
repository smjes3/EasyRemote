/* 应用外壳：命令面板、设置表单和全局 DOM 事件绑定。 */
/* ---------- 命令面板 ---------- */
function renderCmdResults() {
  const q = ($('cmdinput').value || '').trim().toLowerCase();
  const list = S.data.links.filter((l) => !q || `${l.name} ${l.server} ${l.username}`.toLowerCase().includes(q)).slice(0, 12);
  const el = $('cmdresults');
  if (!list.length) { el.innerHTML = `<div class="cmd-empty">${I18N.t('state.no_matching_connections')}</div>`; return; }
  el.innerHTML = list.map((l) => `<div class="cmd-row" data-cmd="${esc(l.id)}">
    <span class="badge ${l.kind}">${kindLabel(l.kind)}</span>
    <span class="cr-name">${esc(l.name)}</span><span class="cr-host">${esc(hostPort(l))}</span>
  </div>`).join('');
}

function openCmd() {
  if (!S.data) return;
  S.cmdOpen = true;
  const pal = $('cmdpalette');
  pal.classList.remove('hidden');
  $('cmdinput').value = '';
  renderCmdResults();
  setTimeout(() => { $('cmdinput').focus(); }, 10);
}

function closeCmd() {
  S.cmdOpen = false;
  $('cmdpalette').classList.add('hidden');
}

function setupSettings() {
  invoke('bootup_state').then((v) => { const el = $('pref-bootup'); if (el) el.checked = v; }).catch(() => {});
  invoke('host_keys').then((list) => {
    const el = $('hostkeys');
    if (el) el.innerHTML = list.length ? list.map(([h,f]) => `${esc(h)} · ${esc(f)}`).join('<br>') : I18N.t('state.no_records');
  }).catch(() => {});
  invoke('data_dir').then((p) => { const el = $('datadir'); if (el) el.textContent = p; }).catch(() => {});
}

/* ---------- 事件绑定 ---------- */
document.addEventListener('click', async (e) => {
  if (suppressClick) { e.preventDefault(); e.stopPropagation(); return; }
  const t = e.target;
  if (!t.closest('#ctxmenu, .pop')) S.treeFocus = !!t.closest('#tree-list, .split-list');
  const menuItem = t.closest('[data-menu]');
  if (menuItem) {
    const id = menuItem.closest('#ctxmenu') ? $('ctxmenu')._id : null;
    const a = menuItem.dataset.menu;
    $('ctxmenu').classList.add('hidden');
    $('newmenu').classList.add('hidden');
    if (a === 'open-tab') openLink(id, 'tab');
    else if (a === 'open-bg') openLink(id, 'bg');
    else if (a === 'open-win') openLink(id, 'win');
    else if (a.startsWith('new-')) newItem(a.slice(4), id);
    else if (a === 'cut') cutItem(id);
    else if (a === 'copy') copyItem(id);
    else if (a === 'paste') pasteItem(id);
    else if (a === 'rename') renameNode(id);
    else if (a === 'delete') deleteNode(id);
    return;
  }
  if (!$('ctxmenu').classList.contains('hidden')) $('ctxmenu').classList.add('hidden');
  if (!t.closest('#newmenu') && !t.closest('#new-link')) $('newmenu').classList.add('hidden');

  // 协议筛选
  const chip = t.closest('[data-filter]');
  if (chip) { S.filter = chip.dataset.filter; render(); return; }

  // 命令面板结果
  const cmdRow = t.closest('[data-cmd]');
  if (cmdRow) { closeCmd(); openLink(cmdRow.dataset.cmd, 'default'); return; }
  if (t.id === 'cmdpalette') { closeCmd(); return; }

  const nav = t.closest('[data-page]');
  if (nav) { S.page = nav.dataset.page; render(); return; }

  const close = t.closest('[data-close]');
  if (close) {
    const i = Number(close.dataset.close);
    const tab = S.tabs[i];
    if (tab && tab.kind === 'term') closeTerminal(tab.id);
    S.tabs.splice(i, 1);
    if (S.active >= S.tabs.length) S.active = Math.max(0, S.tabs.length - 1);
    render();
    return;
  }
  const tab = t.closest('[data-tab]');
  if (tab) {
    const i = Number(tab.dataset.tab);
    const target = S.tabs[i];
    if (target && target.kind === 'term') activateTerm(target.id);
    S.active = i;
    render();
    return;
  }
  const tw = t.closest('[data-toggle]');
  if (tw && tw.dataset.toggle) {
    const id = tw.dataset.toggle;
    if (S.expanded.has(id)) S.expanded.delete(id); else S.expanded.add(id);
    S.prefs.expanded = [...S.expanded];
    markDirty();
    render();
    return;
  }
  const node = t.closest('.node');
  if (node) { selectNode(node.dataset.id); return; }
  if (t.closest('#new-link')) {
    const m = $('newmenu');
    m.classList.toggle('hidden');
    if (!m.classList.contains('hidden')) {
      const r = t.closest('#new-link').getBoundingClientRect();
      m.style.left = `${Math.max(4, r.right - 160)}px`;
      m.style.top = `${r.bottom + 6}px`;
    }
    return;
  }
  if (t.closest('#new-dir')) { newItem('dir'); return; }

  const act = t.closest('[data-act]');
  if (act) {
    const link = linkById(S.selected);
    if (!link) return;
    const a = act.dataset.act;
    if (a === 'open-win') openLink(link.id, 'win');
    else if (a === 'open-tab') openLink(link.id, 'tab');
    else if (a === 'open-bg') openLink(link.id, 'bg');
    else if (a === 'toggle-pw') {
      if (S.showPw.has(link.id)) S.showPw.delete(link.id); else S.showPw.add(link.id);
      render();
    } else if (a === 'import-key') {
      act.disabled = true;
      try {
        const path = await invoke('import_private_key', { linkId: link.id });
        if (path) {
          link.private_key = path;
          markDirty();
          render();
          toast(I18N.t('toast.key_imported'), I18N.t('toast.key_copied'));
        }
      } catch (err) {
        toast(I18N.t('error.import_failed'), String(err));
      } finally {
        act.disabled = false;
      }
    } else if (a === 'clear-key') {
      link.private_key = '';
      markDirty();
      render();
    } else if (a === 'reset-setting') {
      const key = link.kind === 'rdp' ? 'rdp' : 'putty';
      link[key] = {};
      markDirty();
      render();
      toast(I18N.t('toast.reset'), I18N.t('toast.reset_defaults'));
    }
    else if (a === 'set-default') {
      const key = link.kind === 'rdp' ? 'rdp' : (link.kind === 'telnet' ? 'telnet' : 'ssh');
      S.data.defaults[key] = JSON.parse(JSON.stringify(link.kind === 'rdp' ? link.rdp : link.putty));
      markDirty();
      toast(I18N.t('toast.default_set'), '');
    } else if (a === 'rename') {
      const v = await askPrompt(I18N.t('action.rename'), link.name);
      if (v) { link.name = v; markDirty(); render(); }
    } else if (a === 'delete') {
      if (await askConfirm(I18N.t('action.delete'), I18N.t('dialog.delete_connection'), true)) deleteItem(link.id);
    }
    return;
  }

  if (t.closest('#pref-tray')) { S.prefs.minimize_to_tray = t.closest('#pref-tray').checked; markDirty(); }
  if (t.closest('#pref-bootup')) invoke('set_bootup', { enable: t.closest('#pref-bootup').checked }).catch((e)=>toast(I18N.t('error.setting_failed'), String(e)));
  if (t.closest('#btn-clear-hosts')) invoke('forget_all_hosts').then(() => { setupSettings(); toast(I18N.t('toast.cleared'), ''); });
  if (t.closest('#btn-setpw')) {
    const v = await showDialog({
      title: I18N.t('dialog.set_password'),
      password: true,
      confirmPassword: true,
      okText: I18N.t('common.ok'),
    });
    if (v !== null) {
      invoke('set_password', { password: v, data: S.data })
        .then(() => invoke('get_state'))
        .then((st) => { S.prefs = st.prefs; render(); toast(I18N.t('toast.password_set'), I18N.t('toast.password_required')); })
        .catch((e)=>toast(I18N.t('error.setting_failed'), String(e)));
    }
  }
  if (t.closest('#btn-clearpw')) {
    if (await askConfirm(I18N.t('action.remove_password'), I18N.t('dialog.remove_password'))) {
      invoke('clear_password', { data: S.data })
        .then(() => invoke('get_state'))
        .then((st) => { S.prefs = st.prefs; render(); toast(I18N.t('toast.password_removed'), ''); })
        .catch((e)=>toast(I18N.t('error.operation_failed'), String(e)));
    }
  }
});

document.addEventListener('input', (e) => {
  const t = e.target;
  if (t.id === 'search') {
    S.search = t.value;
    render();
    const el = $('search');
    if (el) { el.focus(); el.setSelectionRange(el.value.length, el.value.length); }
  }
  if (t.id === 'cmdinput') renderCmdResults();
  const l = linkById(S.selected);
  if (!l) return;

  if (t.dataset.meta === 'kind') {
    const next = KINDS[Number(t.value)];
    if (next && next !== l.kind) {
      l.kind = next;
      l.rdp = next === 'rdp' ? (l.rdp || {}) : {};
      l.putty = next !== 'rdp' ? (l.putty || {}) : {};
      markDirty();
      render();
    }
    return;
  }
  if (t.dataset.field) { l[t.dataset.field] = t.value; markDirty(); return; }

  if (t.dataset.rdp) {
    l.rdp = l.rdp || {};
    const k = t.dataset.rdp;
    if (k === 'direct') l.rdp.direct = t.checked;
    else if (k.startsWith('redirect_')) l.rdp[k] = t.value === '' ? null : t.value === '1';
    else l.rdp[k] = Number(t.value);
    markDirty();
    return;
  }
  if (t.dataset.putty) {
    l.putty = l.putty || {};
    const k = t.dataset.putty;
    if (k === 'lf_implies_cr' || k === 'cr_implies_lf' || k === 'cjk_ambig_wide' || k === 'caps_lock_cyr') l.putty[k] = t.value === '' ? null : t.value === '1';
    else if (k === 'charset') l.putty.charset = t.value;
    else if (k === 'color_scheme') {
      const names = window.THEMES ? THEMES.names() : [];
      const i = Number(t.value) - 1;
      l.putty.color_scheme = i >= 0 ? (names[i] || '') : '';
      paintSchemeStrip();
    } else if (k === 'font_size') l.putty.font_size = Number(t.value) || 13;
    else if (k === 'font_name') l.putty.font_name = t.value;
    else l.putty[k] = Number(t.value);
    markDirty();
  }
});

document.addEventListener('keydown', (e) => {
  const mod = e.ctrlKey || e.metaKey;
  if (mod && e.key.toLowerCase() === 'k') {
    e.preventDefault();
    if (S.cmdOpen) closeCmd(); else openCmd();
    return;
  }
  if (e.key === 'Escape') {
    if (S.cmdOpen) { closeCmd(); return; }
    if (!$('newmenu').classList.contains('hidden')) $('newmenu').classList.add('hidden');
    if (!$('ctxmenu').classList.contains('hidden')) $('ctxmenu').classList.add('hidden');
    return;
  }
  // 旧版快捷键只在连接树获得焦点时生效；输入框、终端和弹窗内不劫持。
  if (!S.treeFocus || S.page !== 'remote' || S.cmdOpen || !$('dlg').classList.contains('hidden')) return;
  if (e.target.closest('input, textarea, select, [contenteditable="true"], .xterm')) return;
  if (e.altKey) return;
  const key = e.key.length === 1 ? e.key.toLowerCase() : e.key;

  if (!mod && !e.shiftKey && key === 'F2') {
    e.preventDefault();
    if (S.selected) renameNode(S.selected);
    return;
  }
  if (!mod && !e.shiftKey && key === 'Delete') {
    e.preventDefault();
    if (S.selected) deleteNode(S.selected);
    return;
  }
  if (!mod && !e.shiftKey && key === 'Enter') {
    e.preventDefault();
    if (!S.selected) return;
    if (dirById(S.selected)) {
      if (S.expanded.has(S.selected)) S.expanded.delete(S.selected); else S.expanded.add(S.selected);
      S.prefs.expanded = [...S.expanded];
      markDirty();
      render();
    } else {
      const link = linkById(S.selected);
      if (link) openLink(link.id, 'default');
    }
    return;
  }
  if (mod && !e.shiftKey && (key === 'c' || key === 'x' || key === 'v')) {
    e.preventDefault();
    if (key === 'c' && S.selected) copyItem(S.selected);
    else if (key === 'x' && S.selected) cutItem(S.selected);
    else if (key === 'v') pasteItem(S.selected);
    return;
  }
  if (mod && e.shiftKey) {
    const kind = { n: 'dir', r: 'rdp', s: 'ssh', t: 'telnet' }[key];
    if (kind) {
      e.preventDefault();
      newItem(kind);
    }
  }
});

document.addEventListener('change', async (e) => {
  if (e.target && e.target.id === 'pref-lang') {
    const language = e.target.value;
    S.prefs.language = language;
    await I18N.setLang(language);
    invoke('refresh_tray_language', { language }).catch(() => {});
    markDirty();
    render();
  }
});

document.addEventListener('dblclick', (e) => {
  const node = e.target.closest('.node');
  if (!node) return;
  const n = linkById(node.dataset.id);
  if (n) openLink(n.id, 'default');
});

// 只有连接树用自定义菜单；其余区域禁掉浏览器原生菜单（刷新/打印/检查…）。
// 输入框保留原生菜单，否则没法粘贴密码和地址。
document.addEventListener('contextmenu', (e) => {
  if (e.target.closest('input, textarea, [contenteditable="true"]')) return;
  e.preventDefault();
  $('ctxmenu').classList.add('hidden');
  const node = e.target.closest('.node');
  if (node) {
    S.treeFocus = true;
    selectNode(node.dataset.id);
    openMenu(e.clientX, e.clientY, node.dataset.id);
    return;
  }
  if (e.target.closest('#tree-list') || e.target.closest('.split-list')) {
    S.treeFocus = true;
    openMenu(e.clientX, e.clientY, null);
  }
});

/* 拖放排序：pointer 事件实现，落点计算复用 logic.js。 */
