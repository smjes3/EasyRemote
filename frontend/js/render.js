/* 渲染层：导航、标签、连接树、详情页、设置/关于页与终端区域。 */
/* ---------- 渲染 ---------- */
function renderNav() {
  const items = [
    ['remote', I18N.t('nav.launchpad'), ICONS.home],
    ['settings', I18N.t('nav.settings'), ICONS.settings],
    ['about', I18N.t('nav.about'), ICONS.about],
  ];
  let h = items.map(([k,label,icon]) =>
    `<button class="rail-item ${S.page===k?'active':''}" data-page="${k}" title="${label}">${icon}<span>${label}</span></button>`).join('');
  h += '<div class="rail-spacer"></div>';
  $('nav').innerHTML = h;
}

function renderTabs() {
  let h = `<div class="dock-label"><svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5"><rect x="2.5" y="4" width="15" height="12" rx="2"/><path d="M6 19h8"/></svg>${I18N.t('nav.sessions')}</div>`;
  h += '<div class="dock-list">';
  S.tabs.forEach((t, i) => {
    h += `<div class="dock-tab ${i===S.active?'active':''}" data-tab="${i}">`;
    if (i > 0) {
      const link = t.linkId ? linkById(t.linkId) : null;
      const color = link ? (link.kind === 'rdp' ? 'var(--rdp)' : link.kind === 'ssh' ? 'var(--ssh)' : 'var(--telnet)') : 'var(--brand)';
      h += `<span class="d-dot" style="background:${color}"></span>`;
    }
    const title = t.kind === 'home' ? I18N.t(t.titleKey || 'nav.home') : t.title;
    h += `<span class="d-name">${esc(title)}</span>`;
    if (i > 0) h += `<span class="d-x" data-close="${i}" title="${I18N.t('action.close')}">×</span>`;
    h += '</div>';
  });
  h += '</div>';
  h += `<span class="dock-count">${S.tabs.length>1?(S.tabs.length-1)+I18N.t('common.sessions_suffix'):''}</span>`;
  $('tabbar').innerHTML = h;
}

function renderToolrow() {
  const chips = [['all',I18N.t('filter.all')],['rdp','RDP'],['ssh','SSH'],['telnet','Telnet']];
  return `<div class="toolrow">
    <label class="search"><svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6"><circle cx="8.8" cy="8.8" r="5.6"/><path d="M13 13l4.2 4.2"/></svg><input id="search" placeholder="${I18N.t('placeholder.search_short')}" value="${esc(S.search)}" /></label>
    ${chips.map(([k,label])=>`<button class="fchip ${S.filter===k?'on':''}" data-filter="${k}">${label}</button>`).join('')}
    <span class="spacer"></span>
    <button id="new-link">${I18N.t('action.new_connection')}</button>
    <span class="cnt">${S.data.links.length}${I18N.t('common.connections_suffix')}</span>
  </div>`;
}

function renderTree() {
  const nodes = treeNodes();
  let items = '';
  let pendingDirs = [];
  const flushDirs = () => {
    if (!pendingDirs.length) return;
    items += pendingDirs.map((d) =>
      `<div class="grp-h ${S.expanded.has(d.id)?'':'closed'} ${S.selected===d.id?'selected':''} node" data-id="${esc(d.id)}" style="padding-left:${12 + d.depth*16}px"><span class="caret tw" data-toggle="${esc(d.id)}"></span><span class="gname name">${esc(d.name)}</span></div>`).join('');
    pendingDirs = [];
  };
  for (const n of nodes) {
    if (n.isDir) { pendingDirs.push(n); continue; }
    flushDirs();
    const colorCls = n.kind;
    items += `<div class="s-item node ${S.selected===n.id?'selected':''}" data-id="${esc(n.id)}" style="padding-left:${12 + n.depth*16}px">
      <span class="badge ${colorCls}">${kindLabel(n.kind)}</span>
      <div class="si-body"><div class="si-name">${esc(n.name)}</div><div class="si-host">${esc(hostPort(n))}</div></div>
      <span class="si-go">›</span>
    </div>`;
  }
  flushDirs();
  if (!items) items = `<div class="empty-list">${I18N.t('state.no_matching_connections')}</div>`;
  return `<div class="split-list">
    <div class="lh">${I18N.t('nav.connection_list')}<button class="s-lh-add" id="new-dir" title="${I18N.t('action.new_folder')}"><svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6"><path d="M3.5 6.5h5l1.5 2h6.5v7.5h-13z"/><path d="M14 3v5M11.5 5.5h5"/></svg></button></div>
    <div class="items" id="tree-list">${items}</div>
  </div>`;
}

function emptyDetail(icon, text) {
  return `<div class="split-detail"><div class="empty">${icon}<p>${text}</p></div></div>`;
}

function detailField(label, inner, hint = '') {
  return `<div class="field"><label${hint ? ` title="${esc(hint)}"` : ''}>${esc(label)}</label>${inner}</div>`;
}

/* 密码显示按钮：详情页、解锁页和设置对话框共用同一套眼睛图标。 */
const PASSWORD_EYE_ICONS = `<svg class="eye-open" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6"><path d="M2 10s3-5 8-5 8 5 8 5-3 5-8 5-8-5-8-5z"/><circle cx="10" cy="10" r="2.5"/></svg><svg class="eye-off" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6"><path d="M2 10s3-5 8-5 8 5 8 5-3 5-8 5-8-5-8-5z"/><path d="M3 3l14 14"/></svg>`;
function passwordEyeButton(revealed) {
  const label = I18N.t(revealed ? 'action.hide_password' : 'action.show_password');
  return `<button type="button" class="pw-eye${revealed ? ' revealed' : ''}" data-act="toggle-pw" aria-label="${esc(label)}" aria-pressed="${revealed}" title="${esc(label)}">${PASSWORD_EYE_ICONS}</button>`;
}

const RDP_PERF = ['option.use_default','rdp.performance.modem','rdp.performance.low_bandwidth','rdp.performance.satellite','rdp.performance.broadband','rdp.performance.wan','rdp.performance.lan','rdp.performance.auto'];
const RDP_BPP = ['option.use_default','rdp.color.high_15','rdp.color.high_16','rdp.color.true_24','rdp.color.highest_32'];
const RDP_AUDIO = ['option.use_default','rdp.audio.local','rdp.audio.remote','rdp.audio.none'];
const RDP_REC = ['option.use_default','rdp.recording.local','rdp.recording.none'];
const RDP_KBD = ['option.use_default','rdp.keyboard.local','rdp.keyboard.remote','rdp.keyboard.fullscreen'];
const PUTTY_CURSOR = ['option.use_default','putty.cursor.block','putty.cursor.underline','putty.cursor.vertical'];
const PUTTY_BS = ['option.use_default','putty.backspace.ctrl_h','putty.backspace.delete'];
const PUTTY_HOME = ['option.use_default','putty.home_end.standard','putty.home_end.rxvt'];
const PUTTY_FKEY = ['option.use_default','putty.function.esc_n','putty.function.linux','putty.function.xterm_r6','putty.function.vt400','putty.function.vt100_plus','putty.function.sco'];
const FONT_NAMES = ['Consolas','Cascadia Mono','Cascadia Code','Courier New','Lucida Console','Lucida Sans Typewriter','SimSun','NSimSun','Microsoft YaHei UI','Microsoft YaHei','Sarasa Mono SC','Source Code Pro','JetBrains Mono','Fira Code','IBM Plex Mono','Noto Sans Mono CJK SC'];
const PUTTY_CHARSET = [
  ['','option.use_default'], ['UTF-8','UTF-8'], ['GBK','GBK (936)'], ['GB18030','GB18030 (54936)'], ['Big5','Big5 (950)'],
  ['Shift_JIS','Shift-JIS (932)'], ['EUC-JP','EUC-JP (51932)'], ['ISO-2022-JP','ISO-2022-JP'],
  ['EUC-KR','EUC-KR (949)'], ['UTF-16LE','UTF-16 LE'], ['UTF-16BE','UTF-16 BE'],
  ['windows-1250','charset.windows_1250'], ['windows-1251','charset.windows_1251'], ['windows-1252','charset.windows_1252'],
  ['windows-1253','charset.windows_1253'], ['windows-1254','charset.windows_1254'], ['windows-1255','charset.windows_1255'],
  ['windows-1256','charset.windows_1256'], ['windows-1257','charset.windows_1257'], ['windows-1258','charset.windows_1258'],
  ['KOI8-R','KOI8-R'], ['KOI8-U','KOI8-U'], ['IBM866','IBM866'],
  ['ISO-8859-1','ISO-8859-1 (Latin-1)'], ['ISO-8859-2','ISO-8859-2 (Latin-2)'], ['ISO-8859-5','charset.iso_8859_5'],
  ['ISO-8859-6','charset.iso_8859_6'], ['ISO-8859-7','charset.iso_8859_7'], ['ISO-8859-8','charset.iso_8859_8'],
  ['ISO-8859-9','charset.iso_8859_9'], ['ISO-8859-13','ISO-8859-13'], ['ISO-8859-15','ISO-8859-15'],
  ['macintosh','Mac Roman'], ['x-mac-cyrillic','Mac Cyrillic'],
];
const PUTTY_MOUSE = ['option.use_default','option.mouse_mixed','option.mouse_xterm','option.mouse_windows'];
const REDIRS = [['redirect_printer','rdp.redirect.printer'],['redirect_clipboard','rdp.redirect.clipboard'],['redirect_smartcard','rdp.redirect.smartcard'],['redirect_port','rdp.redirect.port'],['redirect_drive','rdp.redirect.drive']];

function renderDetail() {
  const link = linkById(S.selected);
  if (!link) {
    const d = dirById(S.selected);
    if (d) return emptyDetail(ICONS.dir, I18N.t('folder.empty_hint', { name: esc(d.name) }));
    return emptyDetail(ICONS.remote, I18N.t('empty.select_connection'));
  }
  const e = effective(link);
  const showPw = S.showPw.has(link.id);
  const sel = (group, key, names, cur) =>
    `<select data-${group}="${key}">${names.map((n, i) => `<option value="${i}" ${Number(cur) === i ? 'selected' : ''}>${I18N.t(n)}</option>`).join('')}</select>`;
  const tri = (key, cur) => {
    const v = cur === null || cur === undefined ? '' : (cur ? '1' : '0');
    return `<select data-rdp="${key}"><option value="" ${v === '' ? 'selected' : ''}>${I18N.t('option.use_default')}</option><option value="1" ${v === '1' ? 'selected' : ''}>${I18N.t('option.enabled')}</option><option value="0" ${v === '0' ? 'selected' : ''}>${I18N.t('option.disabled')}</option></select>`;
  };
  const triPutty = (key, cur) => {
    const v = cur === null || cur === undefined ? '' : (cur ? '1' : '0');
    return `<select data-putty="${key}"><option value="" ${v === '' ? 'selected' : ''}>${I18N.t('option.use_default')}</option><option value="1" ${v === '1' ? 'selected' : ''}>${I18N.t('option.enabled')}</option><option value="0" ${v === '0' ? 'selected' : ''}>${I18N.t('option.disabled')}</option></select>`;
  };
  const chk = (group, key, on, label) =>
    `<label class="checkline"><input type="checkbox" class="plaincheck" data-${group}="${key}" ${on ? 'checked' : ''}>${I18N.t(label)}</label>`;
  const kindBadge = `<span class="badge ${link.kind}">${kindLabel(link.kind)}</span>`;
  let h = `<div class="split-detail"><div class="sd-head">
    <div class="sd-top">${kindBadge}<h2>${esc(link.name)}</h2></div>
    <div class="sdhost">${esc(hostPort(link))}</div>
    <div class="sdact">`;
  if (link.kind === 'rdp') {
    h += `<button class="primary" data-act="open-win">${I18N.t('action.open_window')}</button>`;
  } else {
    h += `<button class="primary" data-act="open-tab">${I18N.t('action.connect')}</button><button data-act="open-bg">${I18N.t('action.open_background')}</button><button data-act="open-win">${I18N.t('action.open_window')}</button>`;
  }
  h += `<button data-act="rename">${I18N.t('action.rename')}</button><button class="danger" data-act="delete">${I18N.t('action.delete')}</button>`;
  h += `</div></div><div class="sd-body"><div class="sd-grid">`;

  h += `<div class="dgroup"><h4>${I18N.t('section.authentication')}</h4>`;
  h += detailField(I18N.t('field.type'), `<select data-meta="kind">${KINDS.map((k, i) => `<option value="${i}" ${k === link.kind ? 'selected' : ''}>${KIND_LABEL[k]}</option>`).join('')}</select>`);
  h += detailField(I18N.t('field.name'), `<input data-field="name" value="${esc(link.name)}">`);
  h += detailField(I18N.t('field.server'), `<input data-field="server" placeholder="${I18N.t('placeholder.host')}" value="${esc(link.server)}">`);
  h += detailField(I18N.t('field.username'), `<input data-field="username" value="${esc(link.username)}">`);
  h += detailField(I18N.t('field.password'), `<div class="pwfield"><input data-field="password" type="${showPw ? 'text' : 'password'}" value="${esc(link.password)}">${passwordEyeButton(showPw)}</div>`);
  if (link.kind === 'ssh') {
    h += detailField(I18N.t('field.private_key'), `<div class="keyfield"><input data-field="private_key" readonly placeholder="${I18N.t('placeholder.no_private_key')}" value="${esc(link.private_key)}"><button type="button" class="ghost" data-act="import-key">${I18N.t('action.import_key')}</button>${link.private_key ? `<button type="button" class="ghost" data-act="clear-key">${I18N.t('action.clear')}</button>` : ''}</div>`);
    h += `<div class="dgroup-tip key-tip">${I18N.t('hint.managed_key')}</div>`;
  }
  h += '</div>';

  h += `<div class="dgroup"><h4>${I18N.t('section.server_description')}</h4>`;
  h += detailField(I18N.t('field.description'), `<textarea data-field="description" rows="4">${esc(link.description)}</textarea>`);
  h += `<div class="dgroup-tip">${I18N.t('hint.double_click_connect')}</div>`;
  h += '</div>';

  h += `<div class="dgroup full"><h4>${I18N.t('section.remote_settings')}</h4><div class="dgrid2">`;
  if (link.kind === 'rdp') {
    h += detailField(I18N.t('field.resolution'), sel('rdp', 'size_index', sizeLabels(), link.rdp.size_index || 0));
    h += detailField(I18N.t('field.performance'), sel('rdp', 'performance', RDP_PERF, link.rdp.performance || 0));
    h += detailField(I18N.t('field.color_depth'), sel('rdp', 'color_depth', RDP_BPP, link.rdp.color_depth || 0));
    h += detailField(I18N.t('field.audio'), sel('rdp', 'audio', RDP_AUDIO, link.rdp.audio || 0));
    h += detailField(I18N.t('field.record'), sel('rdp', 'audio_capture', RDP_REC, link.rdp.audio_capture || 0));
    h += detailField(I18N.t('field.keyboard'), sel('rdp', 'keyboard', RDP_KBD, link.rdp.keyboard || 0));
    h += `</div><div class="redir-section"><h4>${I18N.t('section.redirection')}</h4><div class="dgrid2">`;
    for (const [key, label] of REDIRS) h += detailField(I18N.t(label), tri(key, link.rdp[key]));
    h += `</div></div><div class="doptbox">`;
    h += chk('rdp', 'direct', !!link.rdp.direct, 'option.prefer_direct');
    h += `</div>`;
  } else {
    const schemeNames = ['', ...(window.THEMES ? THEMES.names() : [])];
    const defaultScheme = schemeNames[1];
    const schemeLabel = (n) => n === '' ? I18N.t('option.use_default') : (n === defaultScheme ? I18N.t('theme.default') : n);
    const schemeIdx = link.putty.color_scheme ? schemeNames.indexOf(link.putty.color_scheme) : 0;
    h += detailField(I18N.t('field.preferred_mode'), sel('putty', 'open_mode', ['option.use_default','option.open_tab','option.open_background_tab','option.open_external'], link.putty.open_mode || 0));
    h += detailField(I18N.t('field.cursor'), sel('putty', 'cursor', PUTTY_CURSOR, link.putty.cursor || 0));
    h += detailField(I18N.t('field.font'), `<input list="font-names" data-putty="font_name" value="${esc(e.putty.font_name)}" placeholder="Consolas"><datalist id="font-names">${FONT_NAMES.map((n) => `<option value="${n}"></option>`).join('')}</datalist>`);
    h += detailField(I18N.t('field.font_size'), `<input type="number" data-putty="font_size" value="${e.putty.font_size}" min="9" max="32">`);
    h += detailField(I18N.t('field.color_scheme'), `<div class="pwfield"><select id="scheme-select" data-putty="color_scheme">${schemeNames.map((n, i) => `<option value="${i}" ${i === (schemeIdx < 0 ? 0 : schemeIdx) ? 'selected' : ''}>${schemeLabel(n)}</option>`).join('')}</select><span class="scheme-strip" id="scheme-strip"></span></div>`);
    const cs = link.putty.charset || '';
    h += detailField(I18N.t('field.charset'), `<select data-putty="charset">${PUTTY_CHARSET.map(([v, label]) => `<option value="${v}" ${cs === v ? 'selected' : ''}>${I18N.t(label)}</option>`).join('')}</select>`);
    h += detailField(I18N.t('field.mouse_action'), sel('putty', 'mouse_action', PUTTY_MOUSE, link.putty.mouse_action || 0));
    h += detailField(I18N.t('field.backspace'), sel('putty', 'backspace', PUTTY_BS, link.putty.backspace || 0));
    h += detailField(I18N.t('field.home_end'), sel('putty', 'home_end', PUTTY_HOME, link.putty.home_end || 0), I18N.t('hint.term_home_end'));
    h += detailField(I18N.t('field.function_keys'), sel('putty', 'function_keys', PUTTY_FKEY, link.putty.function_keys || 0), I18N.t('hint.term_function_keys'));
    h += `</div><div class="dgrid2">`;
    h += detailField(I18N.t('option.lf_add_cr'), triPutty('lf_implies_cr', link.putty.lf_implies_cr), I18N.t('hint.term_lf_cr'));
    h += detailField(I18N.t('option.cr_add_lf'), triPutty('cr_implies_lf', link.putty.cr_implies_lf), I18N.t('hint.term_cr_lf'));
    h += detailField(I18N.t('option.cjk_ambiguous_wide'), triPutty('cjk_ambig_wide', link.putty.cjk_ambig_wide), I18N.t('hint.term_cjk_ambiguous'));
    h += detailField(I18N.t('option.capslock_cyrillic'), triPutty('caps_lock_cyr', link.putty.caps_lock_cyr), I18N.t('hint.term_capslock_cyrillic'));
    h += `</div>`;
  }
  h += `<div class="foot-actions"><button data-act="reset-setting">${I18N.t('action.reset_settings')}</button><button data-act="set-default">${I18N.t('action.set_default')}</button></div>`;
  h += '</div>';

  if (link.kind === 'rdp') {
    h += `<div class="security-note info">${INFO_ICON}<span>${I18N.t('hint.rdp_audio')}</span></div>`;
  } else if (link.kind === 'telnet') {
    h += `<div class="security-note warn">${WARN_ICON}<span>${I18N.t('hint.telnet_plaintext')}</span></div>`;
  } else {
    h += `<div class="security-note info">${INFO_ICON}<span>${I18N.t('hint.host_fingerprint')}</span></div>`;
  }
  h += '</div></div>';
  return h;
}

function paintSchemeStrip() {
  const el = $('scheme-strip');
  const select = $('scheme-select');
  if (!el || !select || !window.THEMES) return;
  const names = THEMES.names();
  const i = Number(select.value) - 1;
  const th = THEMES.get(i >= 0 ? names[i] : names[0]);
  el.innerHTML = [th.background, th.foreground, th.red, th.green, th.blue, th.yellow, th.magenta, th.cyan]
    .map((c) => `<i style="background:${c}"></i>`).join('');
}

function renderSettings() {
  const p = S.prefs;
  const pwOn = !!p.has_password;
  const stateText = pwOn
    ? I18N.t('settings.password_is_set')
    : I18N.t('settings.password_not_set');
  return `<div class="page-scroll"><div class="set-grid">
    <div class="set-card">
      <h3>${CARD_ICON.general}${I18N.t('settings.general')}</h3>
      <div class="csub">${I18N.t('section.startup_interface')}</div>
      <div class="set-row"><div class="txt"><b>${I18N.t('settings.start_with_windows')}</b><small>${I18N.t('settings.start_with_windows_hint')}</small></div><input type="checkbox" class="switch" id="pref-bootup"></div>
      <div class="set-row"><div class="txt"><b>${I18N.t('settings.minimize_to_tray')}</b><small>${I18N.t('settings.minimize_to_tray_hint')}</small></div><input type="checkbox" class="switch" id="pref-tray" ${p.minimize_to_tray?'checked':''}></div>
      <div class="set-row"><div class="txt"><b>${I18N.t('settings.language')}</b><small>${I18N.t('settings.language_hint')}</small></div><select id="pref-lang" class="lang-select"><option value="zh-CN" ${(p.language || 'en-US') === 'zh-CN' ? 'selected' : ''}>${I18N.t('language.zh_cn')}</option><option value="en-US" ${p.language === 'en-US' ? 'selected' : ''}>English</option></select></div>
    </div>

    <div class="set-card">
      <h3>${CARD_ICON.shield}${I18N.t('settings.app_password')}</h3>
      <div class="csub">${I18N.t('settings.password_short_hint')}</div>
      <div class="state" id="pw-state"><span class="dot"></span>${stateText}</div>
      <p class="hint">${I18N.t('settings.password_hint')}</p>
      <div class="btnrow"><button id="btn-setpw">${I18N.t('action.set_password')}</button><button id="btn-clearpw">${I18N.t('action.remove_password')}</button></div>
    </div>

    <div class="set-card">
      <h3>${CARD_ICON.key}${I18N.t('settings.ssh_host_keys')}</h3>
      <div class="csub">${I18N.t('settings.ssh_host_keys_hint')}</div>
      <div id="hostkeys" class="hint" style="margin:8px 0;word-break:break-all">${I18N.t('state.loading')}</div>
      <div class="btnrow"><button id="btn-clear-hosts" class="danger">${I18N.t('action.clear_host_keys')}</button></div>
    </div>

    <div class="set-card full">
      <h3>${CARD_ICON.folder}${I18N.t('settings.data_location')}</h3>
      <div class="path" id="datadir">${I18N.t('state.loading')}</div>
    </div>
  </div></div>`;
}

function renderAbout() {
  return `<div class="page-scroll"><div class="about-card">
    <div class="logo-lg"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="7" cy="14" r="3"/><circle cx="17" cy="14" r="3"/><path d="M7 11c1.5-4 8.5-4 10 0"/></svg></div>
    <h2>EasyRemote</h2>
    <div class="ver">Rust + Tauri · 1.0</div>
    <p>${I18N.t('about.description')}</p>
    <p>${I18N.t('about.features')}</p>
  </div></div>`;
}

function renderTermStatus() {
  const bar = $('termstatus');
  if (!bar) return;
  const active = S.tabs[S.active];
  const obj = active && active.kind === 'term' ? S.terms[active.id] : null;
  if (!obj || !obj.sid) {
    bar.classList.add('hidden');
    return;
  }
  const st = S.termStatus[obj.sid] || { status: I18N.t('term.connecting'), kind: 'connecting' };
  const wasHidden = bar.classList.contains('hidden');
  bar.dataset.kind = st.kind || 'connecting';
  $('termstatus-text').textContent = st.status || I18N.t('term.connecting');
  bar.classList.remove('hidden');
  // 状态条占用 28px 高度；首次出现时重新 fit，避免终端底部被裁掉。
  if (wasHidden) setTimeout(() => { try { obj.fit.fit(); } catch (_) {} }, 0);
}

/** 终端状态/屏幕的统一入口：事件和主动快照共用。 */
function applyTerminalUpdate(sid, p) {
  if (!sid || !p) return;
  if (p.status || p.kind) S.termStatus[sid] = { status: p.status || '', kind: p.kind || '' };
  let hasObj = false;
  for (const obj of Object.values(S.terms)) {
    if (obj.sid !== sid) continue;
    hasObj = true;
    if (p.screen && obj.last !== p.screen) {
      obj.last = p.screen;
      obj.term.clear();
      obj.term.write(p.screen.replace(/\n/g, '\r\n'));
    }
  }
  if (hasObj && p.kind === 'error' && !S.termNotified.has(sid)) {
    S.termNotified.add(sid);
    toast((S.termStatus[sid] && S.termStatus[sid].status) || I18N.t('error.connection_failed'), '');
  }
  renderTermStatus();
}

function renderTermArea() {
  const area = $('termarea');
  S.tabs.forEach((tab) => {
    if (tab.kind !== 'term') return;
    let wrap = $(`termwrap-${tab.id}`);
    if (!wrap) {
      wrap = document.createElement('div');
      wrap.id = `termwrap-${tab.id}`;
      wrap.className = 'termwrap';
      area.appendChild(wrap);
    }
    wrap.classList.toggle('hidden', tab.id !== S.tabs[S.active].id);
  });
  const active = S.tabs[S.active];
  const obj = active && active.kind === 'term' ? S.terms[active.id] : null;
  if (obj) setTimeout(() => { try { obj.fit.fit(); } catch (_) {} }, 20);
  renderTermStatus();
}

function render() {
  renderTabs();
  renderNav();
  const active = S.tabs[S.active];
  if (active && active.kind === 'term') {
    $('main').classList.add('hidden');
    $('termarea').classList.remove('hidden');
    renderTermArea();
    renderTermStatus();
    return;
  }
  $('termarea').classList.add('hidden');
  $('termstatus').classList.add('hidden');
  $('main').classList.remove('hidden');
  $('content').innerHTML = S.page === 'remote'
    ? `${renderToolrow()}<div class="split">${renderTree()}${renderDetail()}</div>`
    : S.page === 'settings' ? renderSettings() : renderAbout();
  if (S.page === 'remote') paintSchemeStrip();
  if (S.page === 'settings') setupSettings();
}

