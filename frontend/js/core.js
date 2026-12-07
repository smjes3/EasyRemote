/* EasyRemote 前端：原生 HTML/CSS/JS，无框架 */
const T = window.__TAURI__;
const core = (T && (T.core || T)) || {};
const invoke = (cmd, args = {}) => core.invoke(cmd, args);
const listen = (event, cb) => T.event.listen(event, (e) => cb(e.payload));
const $ = (id) => document.getElementById(id);
const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
const uid = () => crypto.randomUUID();

const S = {
  data: null, prefs: null, page: 'remote', selected: null, search: '', filter: 'all',
  expanded: new Set(), tabs: [{ id: 'home', kind: 'home', titleKey: 'nav.home' }], active: 0,
  terms: {}, dirty: false, saveTimer: null, dragSrc: null, detached: null,
  cmdOpen: false, showPw: new Set(), capsOn: false, clipboard: null, treeFocus: false,
  termStatus: {}, termNotified: new Set(),
};

const KINDS = ['rdp', 'ssh', 'telnet'];
const KIND_LABEL = { rdp: 'RDP', ssh: 'SSH', telnet: 'Telnet' };
const DEFAULT_PORT = { rdp: 3389, ssh: 22, telnet: 23 };
const SIZES = [[1024,768],[1280,720],[1280,800],[1280,1024],[1366,768],[1440,900],[1600,900],[1680,1050],[1920,1080],[1920,1200],[2560,1440],[3840,2160]];
const sizeLabels = () => [I18N.t('option.use_default'), I18N.t('option.adaptive_resolution'), I18N.t('option.fullscreen'), ...SIZES.map(([w,h]) => `${w} × ${h}`)];

// CapsLock 状态给“CapsLock 切西里尔”用；每次按键都读系统状态，
// 这样启动时 CapsLock 已经按下的情况也不会漏掉。
document.addEventListener('keydown', (e) => {
  S.capsOn = e.getModifierState('CapsLock');
}, true);
document.addEventListener('keyup', (e) => {
  if (e.key === 'CapsLock') S.capsOn = e.getModifierState('CapsLock');
}, true);

