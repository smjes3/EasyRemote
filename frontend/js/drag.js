/* 指针拖拽排序：候选落点、插入线、详情页收纳与取消逻辑。 */
let drag = null;
let suppressClick = false;
const nodeEls = () => Array.from(document.querySelectorAll('#tree-list .node'));
const nodeEl = (id) => nodeEls().find((n) => n.dataset.id === id);

function clearDragState() {
  nodeEls().forEach((el) => el.classList.remove('dragging', 'drop-into', 'drop-before', 'drop-after'));
  const detail = document.querySelector('.split-detail');
  if (detail) detail.classList.remove('drop-into');
  const g = $('drag-ghost');
  if (g) g.remove();
  const line = $('drop-line');
  if (line) line.classList.add('hidden');
  document.body.classList.remove('drag-active');
}

function dragCandidates() {
  if (!drag) return [];
  const out = [];
  for (const el of nodeEls()) {
    const id = el.dataset.id;
    if (id === drag.srcId || !window.Logic) continue;
    if (Logic.wouldCycle(S.data, drag.srcId, id)) continue;
    const r = el.getBoundingClientRect();
    out.push({ id, top: r.top, bottom: r.bottom, isDir: !!dirById(id) });
  }
  return out;
}

/** 选中的目录在右侧详情页留出整块落点：拖到本页等于拖进该目录。 */
function detailPaneRect(e) {
  const pane = document.querySelector('.split-detail');
  if (!pane) return null;
  const r = pane.getBoundingClientRect();
  if (!r || e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom) return null;
  return r;
}

function detailDropDir(e) {
  if (!S.data || !S.selected) return null;
  const dir = dirById(S.selected);
  if (!dir || !detailPaneRect(e)) return null;
  return dir;
}

function dropHintAt(e) {
  // 指针在详情页时不要再回落到左侧树：目录页收纳，连接页就是“无落点”。
  if (detailPaneRect(e)) {
    const dir = detailDropDir(e);
    return dir ? { targetId: dir.id, position: 'inside', viaDetail: true } : null;
  }
  return Logic.dropTarget(dragCandidates(), e.clientY);
}

/* 用一条独立的插入线表示 before/after 落点；inside 高亮目录或详情页。 */
function paintDropHint(hint) {
  nodeEls().forEach((el) => el.classList.remove('drop-into', 'drop-before', 'drop-after'));
  const detail = document.querySelector('.split-detail');
  if (detail) detail.classList.remove('drop-into');
  let line = $('drop-line');
  if (line) line.classList.add('hidden');
  if (!hint || !hint.targetId || hint.position === 'end') return;
  const el = nodeEl(hint.targetId);
  if (!el) return;
  if (hint.position === 'inside') {
    if (hint.viaDetail && detail) detail.classList.add('drop-into');
    else el.classList.add('drop-into');
    return;
  }
  if (!line) {
    line = document.createElement('div');
    line.id = 'drop-line';
    line.className = 'drop-line';
    document.body.appendChild(line);
  }
  const r = el.getBoundingClientRect();
  const list = $('tree-list');
  const lr = list ? list.getBoundingClientRect() : r;
  line.classList.remove('hidden');
  line.style.left = `${lr.left + 8}px`;
  line.style.width = `${Math.max(40, lr.width - 16)}px`;
  line.style.top = `${(hint.position === 'before' ? r.top : r.bottom) - 1}px`;
}

document.addEventListener('pointerdown', (e) => {
  if (e.button !== 0 || !window.Logic || !S.data) return;
  const node = e.target.closest('#tree-list .node');
  if (!node || e.target.closest('[data-toggle], button, input')) return;
  drag = { srcId: node.dataset.id, x: e.clientX, y: e.clientY, pointerId: e.pointerId, active: false, hint: null };
});

document.addEventListener('pointermove', (e) => {
  if (!drag || e.pointerId !== drag.pointerId) return;
  if (!drag.active) {
    if (Math.abs(e.clientX - drag.x) + Math.abs(e.clientY - drag.y) < 6) return;
    drag.active = true;
    document.body.classList.add('drag-active');
    const srcEl = nodeEl(drag.srcId);
    if (srcEl) srcEl.classList.add('dragging');
    const item = linkById(drag.srcId) || dirById(drag.srcId);
    const ghost = document.createElement('div');
    ghost.id = 'drag-ghost';
    ghost.textContent = item ? item.name : '';
    document.body.appendChild(ghost);
  }
  if (e.cancelable) e.preventDefault();
  // 靠近列表上下边缘时自动滚动，长列表也能拖到目标位置。
  const list = $('tree-list');
  if (list) {
    const r = list.getBoundingClientRect();
    if (e.clientY < r.top + 24) list.scrollTop -= 12;
    else if (e.clientY > r.bottom - 24) list.scrollTop += 12;
  }
  drag.hint = dropHintAt(e);
  paintDropHint(drag.hint);
  const ghost = $('drag-ghost');
  if (ghost) { ghost.style.left = `${e.clientX + 14}px`; ghost.style.top = `${e.clientY + 10}px`; }
});

document.addEventListener('pointerup', (e) => {
  if (!drag || e.pointerId !== drag.pointerId) return;
  const d = drag;
  if (!d.active) { clearDragState(); drag = null; return; } // 普通点击，交给 click 处理器
  // 松手仍落在源节点自身范围内 = 进入拖动后没真正移动，按取消处理。
  const srcEl = nodeEl(d.srcId);
  const sr = srcEl ? srcEl.getBoundingClientRect() : null;
  const detailDir = detailDropDir(e);
  const inSrc = !!sr && e.clientY >= sr.top && e.clientY <= sr.bottom
    && (sr.left == null || (e.clientX >= sr.left && e.clientX <= sr.right));
  const cancelled = !detailDir && inSrc;
  // 用松手坐标重算落点，不沿用最后一次 pointermove 的旧值。
  const hint = cancelled ? null : dropHintAt(e);
  clearDragState();
  drag = null;
  suppressClick = true;
  setTimeout(() => { suppressClick = false; }, 0);
  if (!hint) return;
  const before = JSON.stringify(S.data.dirs) + JSON.stringify(S.data.links);
  Logic.planDrop(S.data, d.srcId, hint.targetId, hint.position);
  const after = JSON.stringify(S.data.dirs) + JSON.stringify(S.data.links);
  if (before !== after) {
    if (hint.position === 'inside' && hint.targetId) S.expanded.add(hint.targetId);
    S.prefs.expanded = [...S.expanded];
    markDirty();
    render();
  }
});
document.addEventListener('pointercancel', () => { clearDragState(); drag = null; });
window.addEventListener('blur', () => { clearDragState(); drag = null; });
