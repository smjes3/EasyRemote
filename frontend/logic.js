/* 连接树拖放与排序的纯逻辑，浏览器与 Node 测试共用。 */
(function (root) {
  'use strict';

  const parentOf = (n) => (n && n.parent_id != null && n.parent_id !== '' ? n.parent_id : null);
  const rank = (n) => (typeof n.sort_order === 'number' ? n.sort_order : 0);

  function byId(data, id) {
    if (!id) return null;
    return data.links.find((l) => l.id === id) || data.dirs.find((d) => d.id === id) || null;
  }

  /** 同一父目录下的全部同级节点（目录与连接混排），按 sort_order 排序。 */
  function sortedSiblings(data, parentId) {
    const p = parentId == null ? null : parentId;
    return [...data.dirs, ...data.links]
      .filter((n) => parentOf(n) === p)
      .sort((a, b) => rank(a) - rank(b) || String(a.name).localeCompare(String(b.name)));
  }

  /** 把 src 移到 target 所在位置是否会形成环（target 是 src 自身或 src 的后代）。 */
  function wouldCycle(data, srcId, targetId) {
    if (!targetId) return false;
    if (srcId === targetId) return true;
    let cur = data.dirs.find((d) => d.id === targetId);
    if (!cur) return false; // 目标是连接，不构成目录环
    const seen = new Set();
    while (cur && !seen.has(cur.id)) {
      seen.add(cur.id);
      if (parentOf(cur) === srcId) return true;
      cur = parentOf(cur) ? data.dirs.find((d) => d.id === parentOf(cur)) : null;
    }
    return false;
  }

  /** 规划一次拖放（就地修改 data）；position: 'inside' | 'before' | 'after' | 'end'。 */
  function planDrop(data, srcId, targetId, position) {
    const src = byId(data, srcId);
    if (!src || srcId === targetId) return { changed: false };

    let newParent;
    let orderedIds;

    if (position === 'inside') {
      if (!targetId || wouldCycle(data, srcId, targetId)) return { changed: false };
      newParent = targetId;
      const sibs = sortedSiblings(data, targetId).map((n) => n.id).filter((id) => id !== srcId);
      orderedIds = [...sibs, srcId];
    } else if (position === 'before' || position === 'after') {
      const target = byId(data, targetId);
      if (!target) return { changed: false };
      newParent = parentOf(target);
      const sibs = sortedSiblings(data, newParent).map((n) => n.id).filter((id) => id !== srcId);
      const idx = sibs.indexOf(targetId);
      if (idx < 0) return { changed: false };
      sibs.splice(position === 'before' ? idx : idx + 1, 0, srcId);
      orderedIds = sibs;
    } else {
      newParent = null;
      const sibs = sortedSiblings(data, null).map((n) => n.id).filter((id) => id !== srcId);
      orderedIds = [...sibs, srcId];
    }

    // 同步父目录 + 连续编号
    src.parent_id = newParent;
    orderedIds.forEach((id, i) => {
      const n = byId(data, id);
      if (n) n.sort_order = i;
    });
    return { changed: true, parentId: newParent, orderedIds };
  }

  /** 落点判定：目录上/下边缘为同级 before/after，中间为 inside；连接只有 before/after。 */
  function dropPosition(targetIsDir, ratio) {
    if (targetIsDir) {
      if (ratio < 0.28) return 'before';
      if (ratio > 0.72) return 'after';
      return 'inside';
    }
    return ratio < 0.5 ? 'before' : 'after';
  }

  /** 根据指针 y 在候选节点中找落点；列表为空时返回 end。 */
  function dropTarget(candidates, y) {
    if (!Array.isArray(candidates) || !candidates.length || typeof y !== 'number') {
      return { targetId: null, position: 'end' };
    }
    const list = [...candidates].sort((a, b) => a.top - b.top);
    for (const c of list) {
      // 节点上方（含与前一节点之间的空隙）：插到它前面
      if (y <= c.top) return { targetId: c.id, position: 'before' };
      // 节点内部：按三段（目录）或两段（连接）判定
      if (y < c.bottom) {
        const ratio = (y - c.top) / Math.max(1, c.bottom - c.top);
        return { targetId: c.id, position: dropPosition(!!c.isDir, ratio) };
      }
      // y 在该节点下方，继续检查下一个
    }
    // y 在最后一个节点下方
    const last = list[list.length - 1];
    return { targetId: last.id, position: 'after' };
  }

  /** 搜索/协议筛选：名称、主机、用户名匹配，filter 为 all/rdp/ssh/telnet。 */
  function matches(link, query, filter) {
    if (filter && filter !== 'all' && link.kind !== filter) return false;
    const q = String(query || '').trim().toLowerCase();
    if (!q) return true;
    return `${link.name} ${link.server} ${link.username}`.toLowerCase().includes(q);
  }

  /** 解析连接最终生效的 RDP/终端设置：数值 0、空串表示继承默认值。 */
  function effective(data, link) {
    const defaults = (data && data.defaults) || {};
    const kind = link && link.kind;
    const puttyBase = (kind === 'telnet' ? defaults.telnet : defaults.ssh) || {};
    const rawPutty = (link && link.putty) || {};
    const rawRdp = (link && link.rdp) || {};
    const putty = { ...puttyBase, ...rawPutty };
    const rdp = { ...(defaults.rdp || {}), ...rawRdp };
    for (const k of Object.keys(putty)) {
      if (putty[k] === undefined || putty[k] === null || putty[k] === '' || putty[k] === 0) putty[k] = puttyBase[k];
    }
    for (const k of Object.keys(rdp)) {
      if (rdp[k] === undefined || rdp[k] === null || rdp[k] === 0) rdp[k] = (defaults.rdp || {})[k];
    }
    // 直连是条目自身的启动方式，不从默认值继承。
    rdp.direct = !!(link && rawRdp.direct);
    putty.font_size = Number(putty.font_size) || 13;
    return { rdp, putty };
  }

  /** 主机:端口显示值；裸 IPv6 自动加方括号，显式端口只在单冒号时识别。 */
  function hostPort(link, defaultPort) {
    const raw = String((link && link.server) || '').trim();
    const fallback = defaultPort == null ? '' : String(defaultPort);
    const validPort = (value) => /^\d+$/.test(value) && Number(value) <= 65535;
    if (!raw) return '';
    if (raw.startsWith('[')) {
      const close = raw.indexOf(']');
      if (close > 0) {
        const host = raw.slice(1, close);
        const tail = raw.slice(close + 1);
        const explicit = tail.startsWith(':') ? tail.slice(1) : '';
        const port = validPort(explicit) ? String(Number(explicit)) : fallback;
        if (!host) return '';
        return port ? `[${host}]:${port}` : `[${host}]`;
      }
    }
    const colons = (raw.match(/:/g) || []).length;
    if (colons > 1) return fallback ? `[${raw}]:${fallback}` : `[${raw}]`;
    if (colons === 1) {
      const suffix = raw.slice(raw.indexOf(':') + 1);
      if (validPort(suffix)) return `${raw.slice(0, raw.indexOf(':'))}:${Number(suffix)}`;
      return fallback ? `${raw}:${fallback}` : raw;
    }
    return fallback ? `${raw}:${fallback}` : raw;
  }

  /** 设置打开密码：逐字段状态和可提交条件。 */
  function passwordSetupState(password, confirm, minLength = 6) {
    const value = String(password ?? '');
    const again = String(confirm ?? '');
    const validLength = value.trim().length >= minLength;
    const passwordState = value.length === 0 ? 'empty' : (validLength ? 'ok' : 'short');
    const confirmState = again.length === 0 ? 'empty'
      : (again !== value ? 'mismatch' : (validLength ? 'ok' : 'short'));
    return {
      password: passwordState,
      confirm: confirmState,
      canSubmit: validLength && again.length > 0 && again === value,
      minLength,
    };
  }

  const api = { byId, sortedSiblings, wouldCycle, planDrop, dropPosition, dropTarget, matches, effective, hostPort, passwordSetupState };
  root.Logic = api;
  if (typeof module !== 'undefined' && module.exports) module.exports = api;
})(typeof globalThis !== 'undefined' ? globalThis : this);
