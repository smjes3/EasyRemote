/* 启动引导：解锁、后端事件订阅和首次状态加载。 */
$('login-ok').addEventListener('click', async () => {
  try {
    const st = await invoke('unlock', { password: $('login-pw').value });
    S.data = st.data;
    S.prefs = st.prefs;
    $('login').classList.add('hidden');
    $('main').classList.remove('hidden');
    render();
  } catch (e) { $('login-err').textContent = String(e); }
});

listen('notice', (p) => toast(I18N.t(p.title), p.message));
listen('terminal-update', (p) => {
  applyTerminalUpdate(p.id, p);
});

window.addEventListener('beforeunload', () => { if (S.dirty) { S.dirty = false; invoke('save_state', { data: S.data, prefs: S.prefs }); } });

(async function init() {
  try {
    const st = await invoke('get_state');
    S.data = st.data;
    S.prefs = st.prefs;
    await I18N.setLang(S.prefs.language || 'en-US');
    bindPasswordEye($('login-pw-eye'), $('login-pw'));
    S.expanded = new Set(S.prefs.expanded || []);
    S.detached = st.detached || null;
    if (st.error) toast(I18N.t('error.data_load_failed'), st.error);
    if (st.locked) {
      $('login').classList.remove('hidden');
      return;
    }
    $('main').classList.remove('hidden');
    render();
    if (S.detached) openTerm(S.detached.link, false);
  } catch (e) {
    document.body.innerHTML = `<pre style="color:#c83c3c;padding:20px;white-space:pre-wrap">${I18N.t('error.initialization_failed')}：${esc(e)}</pre>`;
  }
})();
