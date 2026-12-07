/* 连接与目录操作：新建、删除、子树复制/剪切/粘贴、打开 RDP/SSH/Telnet。 */
/* ---------- 连接操作 ---------- */
function selectNode(id) {
  S.selected = id;
  render();
}

function openMenu(x, y, id) {
  const m = $('ctxmenu');
  const link = linkById(id);
  let h = '';
  if (link) {
    if (link.kind === 'rdp') h += `<div class="item" data-menu="open-win">${I18N.t('action.open_window')}</div>`;
    else h += `<div class="item" data-menu="open-tab">${I18N.t('action.connect_menu')}</div><div class="item" data-menu="open-bg">${I18N.t('action.open_background')}</div><div class="item" data-menu="open-win">${I18N.t('action.open_window')}</div>`;
    h += '<div class="sep"></div>';
  }
  h += `<div class="item" data-menu="new-rdp">${I18N.t('action.new_rdp')}</div><div class="item" data-menu="new-ssh">${I18N.t('action.new_ssh')}</div><div class="item" data-menu="new-telnet">${I18N.t('action.new_telnet')}</div><div class="item" data-menu="new-dir">${I18N.t('action.new_folder')}</div>`;
  h += '<div class="sep"></div>';
  if (link || dirById(id)) {
    h += `<div class="item" data-menu="cut">${I18N.t('action.cut')}<span class="sc">Ctrl+X</span></div><div class="item" data-menu="copy">${I18N.t('action.copy')}<span class="sc">Ctrl+C</span></div>`;
  }
  h += `<div class="item${S.clipboard ? '' : ' disabled'}" data-menu="paste">${I18N.t('action.paste')}<span class="sc">Ctrl+V</span></div>`;
  if (link || dirById(id)) {
    h += `<div class="sep"></div><div class="item" data-menu="rename">${I18N.t('action.rename')}<span class="sc">F2</span></div><div class="item danger" data-menu="delete">${I18N.t('action.delete')}<span class="sc">Delete</span></div>`;
  }
  m.innerHTML = h;
  m.classList.remove('hidden');
  const w = m.offsetWidth || 190, ht = m.offsetHeight || 180;
  m.style.left = `${Math.max(4, Math.min(x, innerWidth - w - 4))}px`;
  m.style.top = `${Math.max(4, Math.min(y, innerHeight - ht - 4))}px`;
  m._id = id;
}

function newItem(kind, targetId = S.selected) {
  const id = uid();
  // 旧版行为：选中目录时建在其内部，选中连接时建在同级。
  const targetDir = targetId ? dirById(targetId) : null;
  const targetLink = targetId ? linkById(targetId) : null;
  const parentId = targetDir ? targetDir.id : (targetLink ? (targetLink.parent_id ?? null) : null);
  const nextOrder = nextSortOrder(parentId);
  if (kind === 'dir') {
    S.data.dirs.push({ id, parent_id: parentId, name: I18N.t('action.new_folder'), sort_order: nextOrder });
  } else {
    const setting = { ...(kind === 'rdp' ? S.data.defaults.rdp : kind === 'telnet' ? S.data.defaults.telnet : S.data.defaults.ssh) };
    S.data.links.push({
      id, parent_id: parentId, sort_order: nextOrder, kind, name: I18N.t('action.new_kind_connection', { kind: kindLabel(kind) }), server: '',
      username: kind === 'rdp' ? 'Administrator' : 'root', password: '',
      private_key: '', description: '', expander_auth: true, expander_setting: true,
      rdp: kind === 'rdp' ? setting : {}, putty: kind !== 'rdp' ? setting : {},
      window_width: 0, window_height: 0, window_maximized: false,
    });
  }
  // 新建目录后自动展开父级，否则新节点看不见。
  if (parentId) S.expanded.add(parentId);
  S.selected = id;
  markDirty();
  render();
}

function deleteItem(id) {
  const ids = new Set([id]);
  let changed = true;
  while (changed) {
    changed = false;
    for (const d of S.data.dirs) {
      if (d.parent_id && ids.has(d.parent_id) && !ids.has(d.id)) { ids.add(d.id); changed = true; }
    }
    // 目录下的连接也要一起收集，否则删目录会留下孤立的连接节点。
    for (const l of S.data.links) {
      if (l.parent_id && ids.has(l.parent_id) && !ids.has(l.id)) { ids.add(l.id); changed = true; }
    }
  }
  S.data.dirs = S.data.dirs.filter((d) => !ids.has(d.id));
  S.data.links = S.data.links.filter((l) => !ids.has(l.id));
  for (const tab of S.tabs) {
    if (tab.linkId && ids.has(tab.linkId)) closeTerminal(tab.id);
  }
  S.tabs = S.tabs.filter((t) => !t.linkId || !ids.has(t.linkId));
  S.active = Math.max(0, Math.min(S.active, S.tabs.length - 1));
  S.selected = null;
  markDirty();
  render();
}

/* ---------- 连接树剪贴板：复制/剪切/粘贴子树 ---------- */
function nextSortOrder(parentId) {
  const sibs = Logic.sortedSiblings(S.data, parentId);
  return sibs.length ? Math.max(...sibs.map((n) => n.sort_order ?? 0)) + 1 : 0;
}

function isDescendant(rootId, nodeId) {
  let cur = nodeId ? dirById(nodeId) : null;
  while (cur) {
    if (cur.parent_id === rootId) return true;
    cur = cur.parent_id ? dirById(cur.parent_id) : null;
  }
  return false;
}

function cloneSubtree(srcId, parentId) {
  const dir = dirById(srcId);
  const link = linkById(srcId);
  if (!dir && !link) return null;
  const id = uid();
  if (dir) {
    S.data.dirs.push({ ...dir, id, parent_id: parentId, sort_order: nextSortOrder(parentId) });
    // 先取原目录的子节点，再递归克隆，避免把新节点也遍历进去。
    const children = Logic.sortedSiblings(S.data, srcId).slice();
    for (const child of children) cloneSubtree(child.id, id);
    return id;
  }
  const copy = JSON.parse(JSON.stringify(link));
  copy.id = id;
  copy.parent_id = parentId;
  copy.sort_order = nextSortOrder(parentId);
  S.data.links.push(copy);
  return id;
}

function copyItem(id) {
  const node = dirById(id) || linkById(id);
  if (!node) return;
  S.clipboard = { id, cut: false };
  toast(I18N.t('toast.copied'), node.name);
  render();
}

function cutItem(id) {
  const node = dirById(id) || linkById(id);
  if (!node) return;
  S.clipboard = { id, cut: true };
  toast(I18N.t('toast.cut'), node.name);
  render();
}

function pasteItem(targetId) {
  const clip = S.clipboard;
  if (!clip) return;
  const src = dirById(clip.id) || linkById(clip.id);
  if (!src) { S.clipboard = null; render(); return; }

  let parentId = null;
  if (targetId) {
    if (dirById(targetId)) parentId = targetId;
    else {
      const target = linkById(targetId);
      if (target) parentId = target.parent_id ?? null;
    }
  }
  if (parentId && (parentId === clip.id || isDescendant(clip.id, parentId))) {
    toast(I18N.t('error.paste_into_self'), '');
    return;
  }

  const newId = cloneSubtree(clip.id, parentId);
  if (!newId) return;
  if (clip.cut) {
    S.clipboard = null;
    deleteItem(clip.id);
  }
  S.selected = newId;
  markDirty();
  render();
}

async function renameNode(id) {
  const n = linkById(id) || dirById(id);
  if (!n) return;
  const v = await askPrompt(I18N.t('action.rename'), n.name);
  if (v) { n.name = v; markDirty(); render(); }
}

async function deleteNode(id) {
  const isDir = !!dirById(id);
  if (!isDir && !linkById(id)) return;
  const msg = isDir ? I18N.t('dialog.delete_folder') : I18N.t('dialog.delete_connection');
  if (await askConfirm(I18N.t('action.delete'), msg, true)) deleteItem(id);
}

function closeTerminal(tabId) {
  const obj = S.terms[tabId];
  if (!obj) return;
  invoke('terminal_close', { id: obj.sid }).catch(() => {});
  if (obj.sid) {
    delete S.termStatus[obj.sid];
    S.termNotified.delete(obj.sid);
  }
  try { obj.term.dispose(); } catch (_) {}
  delete S.terms[tabId];
  const wrap = $(`termwrap-${tabId}`);
  if (wrap) wrap.remove();
  renderTermStatus();
}

async function openRdp(link) {
  try {
    const info = await invoke('rdp_launch', { link, setting: effective(link).rdp });
    const switchedText = I18N.t('toast.session_switched');
    toast(String(info).includes(switchedText) ? switchedText : I18N.t('toast.rdp_started'), info);
  } catch (err) { toast(I18N.t('error.start_failed'), String(err)); }
}

async function openDetached(link) {
  try {
    await invoke('terminal_detach', { link, setting: effective(link).putty });
    toast(I18N.t('toast.detached_started'), link.name);
  } catch (err) { toast(I18N.t('error.start_failed'), String(err)); }
}

async function pasteClipboard(term) {
  try {
    const text = await navigator.clipboard.readText();
    if (text) term.paste(text);
    term.focus();
  } catch (err) {
    toast(I18N.t('error.paste_failed'), String(err));
  }
}

// 鼠标动作在捕获阶段处理，抢在 xterm 自己的 contextmenu / auxclick 之前。
function installTermMouse(wrap, term, action) {
  const mode = window.TermMouse ? TermMouse.actionMode(action) : 'mixed';
  wrap.addEventListener('contextmenu', (ev) => {
    const what = window.TermMouse ? TermMouse.rightButton(mode) : 'paste';
    if (what === 'paste') {
      ev.preventDefault();
      ev.stopPropagation();
      pasteClipboard(term);
    } else if (what === 'menu') {
      // 不 preventDefault：让 WebView2 弹原生菜单（复制/粘贴/全选）。
      ev.stopPropagation();
    } else {
      // xterm：右键只作为扩展键，别让 xterm 再选词/弹菜单。
      ev.preventDefault();
      ev.stopPropagation();
    }
  }, true);
  wrap.addEventListener('mousedown', (ev) => {
    // 非 xterm 模式右键不发给远端，避免“粘贴/菜单”之外又夹一个鼠标上报。
    if (ev.button === 2) {
      const what = window.TermMouse ? TermMouse.rightButton(mode) : 'paste';
      if (what !== 'extend') {
        ev.preventDefault();
        ev.stopPropagation();
      }
      return;
    }
    if (ev.button !== 1) return;
    const what = window.TermMouse ? TermMouse.middleButton(mode) : 'extend';
    if (what === 'paste') {
      ev.preventDefault();
      ev.stopPropagation();
      pasteClipboard(term);
    } else {
      ev.preventDefault(); // 阻止中键自动滚动，鼠标上报仍由 xterm 处理
    }
  }, true);
  // xterm 把 mouseup 挂在 document 上；粘贴/菜单模式在 wrap 冒泡阶段截住，
  // 避免“按下没发、松开却发了一个 release”的怪事件。
  wrap.addEventListener('mouseup', (ev) => {
    const swallow = (ev.button === 2 && (window.TermMouse ? TermMouse.rightButton(mode) : 'paste') !== 'extend')
      || (ev.button === 1 && (window.TermMouse ? TermMouse.middleButton(mode) : 'extend') === 'paste');
    if (swallow) {
      ev.preventDefault();
      ev.stopPropagation();
    }
  });
}

async function openTerm(link, background) {
  const id = uid();
  const e = effective(link);
  S.tabs.push({ id, kind: 'term', title: link.name, linkId: link.id });
  if (!background) S.active = S.tabs.length - 1;
  render();

  const theme = window.THEMES
    ? THEMES.get(e.putty.color_scheme)
    : { background: '#0E1117', foreground: '#D5DAE3', cursor: '#D5DAE3' };
  // 光标样式：1 方块 / 2 下划线 / 3 竖线（0 已在 effective() 里解析成默认值）
  const cursorStyle = window.TermSettings ? TermSettings.cursorStyle(e.putty.cursor) : 'underline';
  const fontSize = window.TermSettings ? TermSettings.fontSize(e.putty.font_size) : 13;
  const fontFamily = window.TermSettings
    ? TermSettings.fontFamily(e.putty.font_name)
    : 'Consolas, "Courier New", monospace';
  const term = new Terminal({ fontFamily, fontSize, cursorBlink: true, cursorStyle, theme });
  // CJK 不确定宽度：必须在写入任何数据前打补丁，之后终端量宽就走新表。
  if (window.TermWidth) TermWidth.apply(term, !!e.putty.cjk_ambig_wide);
  const keyOpts = {
    backspace: e.putty.backspace,
    home_end: e.putty.home_end,
    function_keys: e.putty.function_keys,
  };
  const fit = new FitAddon.FitAddon();
  term.loadAddon(fit);
  // 后台标签此时不在前台，renderTermArea 不会创建容器；必须自己建并先隐藏，
  // 否则 xterm 从未 attach 到 DOM，切过去就是空白终端。
  let wrap = $(`termwrap-${id}`);
  if (!wrap) {
    wrap = document.createElement('div');
    wrap.id = `termwrap-${id}`;
    wrap.className = 'termwrap hidden';
    $('termarea').appendChild(wrap);
  }
  term.open(wrap);
  installTermMouse(wrap, term, e.putty.mouse_action);

  const start = () => {
    try { fit.fit(); } catch (_) {}
    invoke('terminal_open', { link, setting: e.putty, cols: term.cols || 80, rows: term.rows || 24 })
      .then((sid) => {
        S.terms[id] = { term, fit, sid, last: '' };
        S.termStatus[sid] = { status: I18N.t('term.connecting'), kind: 'connecting' };
        renderTermStatus();
        // 认证失败可能早于本回调，主动拉一次快照，避免错误状态被丢掉。
        invoke('terminal_snapshot', { id: sid })
          .then((p) => applyTerminalUpdate(sid, p))
          .catch(() => {});
        term.onData((d) => {
          const out = window.TermKeys
            ? TermKeys.translate(d, keyOpts, { capsLockCyr: e.putty.caps_lock_cyr, capsOn: S.capsOn })
            : d;
          invoke('terminal_send', { id: sid, data: Array.from(new TextEncoder().encode(out)) }).catch(() => {});
        });
        term.onResize(({ cols, rows }) => invoke('terminal_resize', { id: sid, cols, rows }).catch(() => {}));
      })
      .catch((err) => toast(I18N.t('error.connection_failed'), String(err)));
  };
  // 后台标签是隐藏的，FitAddon 量不到尺寸；等真正切过去再 fit + 连接。
  if (background) S.terms[id] = { term, fit, sid: '', last: '', pending: start };
  else setTimeout(start, 30);
}

function activateTerm(tabId) {
  const obj = S.terms[tabId];
  if (obj && obj.pending) {
    const start = obj.pending;
    obj.pending = null;
    setTimeout(start, 30);
  }
}

function openLink(id, mode) {
  const link = linkById(id);
  if (!link) return;
  if (link.kind === 'rdp') return openRdp(link);
  const e = effective(link);
  let m = mode || 'default';
  if (m === 'default') {
    m = window.TermSettings ? TermSettings.openModeTarget(e.putty.open_mode) : 'tab';
  }
  if (m === 'win') return openDetached(link);
  const background = (m === 'bg');
  const existing = S.tabs.find((t) => t.linkId === id && t.kind === 'term');
  if (existing) {
    if (!background) {
      S.active = S.tabs.indexOf(existing);
      activateTerm(existing.id);
    }
    render();
    return;
  }
  return openTerm(link, background);
}

