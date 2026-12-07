/* logic.js 的单元测试：纯 Node 运行，不启动应用、不操作 GUI。
 * 运行：node frontend/logic.test.js */
'use strict';
const assert = require('assert');
const path = require('path');
const Logic = require(path.join(__dirname, '..', '..', 'frontend', 'logic.js'));
const endpointCases = require(path.join(__dirname, '..', 'fixtures', 'endpoint_cases.json'));

function mk() {
  return {
    dirs: [
      { id: 'd1', parent_id: null, name: 'A', sort_order: 0 },
      { id: 'd2', parent_id: null, name: 'B', sort_order: 1 },
      { id: 'd3', parent_id: 'd1', name: 'C', sort_order: 0 },
    ],
    links: [
      { id: 'l1', parent_id: null, name: 'X', sort_order: 2 },
      { id: 'l2', parent_id: null, name: 'Y', sort_order: 3 },
      { id: 'l3', parent_id: 'd1', name: 'Z', sort_order: 1 },
    ],
  };
}
const order = (data, parent) => Logic.sortedSiblings(data, parent).map((n) => n.id).join(',');
let n = 0;
function test(name, fn) { fn(); n++; console.log('  ok - ' + name); }

console.log('logic.js 单元测试');

test('同级排序按 sort_order，缺失字段回退 0 后按名称', () => {
  const d = mk();
  delete d.links[0].sort_order; // l1 回退 0，与 d1 并列时按名称 A<X
  assert.strictEqual(order(d, null), 'd1,l1,d2,l2');
});

test('before：连接插到目标同级之前并重排', () => {
  const d = mk();
  const r = Logic.planDrop(d, 'l2', 'd1', 'before');
  assert.strictEqual(r.changed, true);
  assert.strictEqual(order(d, null), 'l2,d1,d2,l1');
  assert.deepStrictEqual(d.links.find((l) => l.id === 'l2').parent_id, null);
});

test('after：目录插到目标同级之后', () => {
  const d = mk();
  Logic.planDrop(d, 'd2', 'l1', 'after');
  assert.strictEqual(order(d, null), 'd1,l1,d2,l2');
});

test('inside：连接移入目录并追加到其子列表末尾', () => {
  const d = mk();
  const r = Logic.planDrop(d, 'l2', 'd1', 'inside');
  assert.strictEqual(r.changed, true);
  assert.strictEqual(order(d, 'd1'), 'd3,l3,l2');
  assert.strictEqual(d.links.find((l) => l.id === 'l2').parent_id, 'd1');
});

test('end：移回顶层末尾', () => {
  const d = mk();
  Logic.planDrop(d, 'l3', null, 'end');
  assert.strictEqual(order(d, null), 'd1,d2,l1,l2,l3');
  assert.strictEqual(d.links.find((l) => l.id === 'l3').parent_id, null);
});

test('拒绝把目录拖进自身子目录（防环）', () => {
  const d = mk();
  assert.strictEqual(Logic.wouldCycle(d, 'd1', 'd3'), true);
  const r = Logic.planDrop(d, 'd1', 'd3', 'inside');
  assert.strictEqual(r.changed, false);
  assert.strictEqual(order(d, 'd1'), 'd3,l3');
});

test('拒绝拖到自己身上', () => {
  const d = mk();
  assert.strictEqual(Logic.planDrop(d, 'd1', 'd1', 'before').changed, false);
});

test('落点判定：目录三段、连接两段', () => {
  assert.strictEqual(Logic.dropPosition(true, 0.1), 'before');
  assert.strictEqual(Logic.dropPosition(true, 0.5), 'inside');
  assert.strictEqual(Logic.dropPosition(true, 0.9), 'after');
  assert.strictEqual(Logic.dropPosition(false, 0.4), 'before');
  assert.strictEqual(Logic.dropPosition(false, 0.6), 'after');
});

test('before/after 跨目录会改变 parent_id', () => {
  const d = mk();
  Logic.planDrop(d, 'l3', 'd2', 'before'); // d2 在顶层，l3 从 d1 移到顶层
  assert.strictEqual(d.links.find((l) => l.id === 'l3').parent_id, null);
  assert.strictEqual(order(d, null), 'd1,l3,d2,l1,l2');
});

test('dropTarget：指针落在节点上半部为 before，下半部为 after', () => {
  const c = [
    { id: 'a', top: 10, bottom: 50, isDir: false },
    { id: 'b', top: 50, bottom: 90, isDir: false },
  ];
  assert.deepStrictEqual(Logic.dropTarget(c, 20), { targetId: 'a', position: 'before' });
  assert.deepStrictEqual(Logic.dropTarget(c, 80), { targetId: 'b', position: 'after' });
});

test('dropTarget：目录中间为 inside，列表外为 before/after', () => {
  const c = [
    { id: 'd', top: 10, bottom: 50, isDir: true },
    { id: 'l', top: 50, bottom: 90, isDir: false },
  ];
  assert.deepStrictEqual(Logic.dropTarget(c, 30), { targetId: 'd', position: 'inside' });
  assert.deepStrictEqual(Logic.dropTarget(c, 0), { targetId: 'd', position: 'before' });
  assert.deepStrictEqual(Logic.dropTarget(c, 120), { targetId: 'l', position: 'after' });
});

test('dropTarget：空候选回退 end，且能直接驱动 planDrop 完成同级排序', () => {
  assert.deepStrictEqual(Logic.dropTarget([], 100), { targetId: null, position: 'end' });
  const d = mk();
  const c = [
    { id: 'd1', top: 10, bottom: 50, isDir: true },
    { id: 'd2', top: 50, bottom: 90, isDir: true },
    { id: 'l1', top: 90, bottom: 130, isDir: false },
  ];
  const hint = Logic.dropTarget(c, 55); // d2 上半部 → before
  assert.strictEqual(hint.targetId, 'd2');
  assert.strictEqual(hint.position, 'before');
  Logic.planDrop(d, 'l1', hint.targetId, hint.position);
  assert.strictEqual(order(d, null), 'd1,l1,d2,l2');
});

test('dropTarget：落在节点之间的空隙时归到下一节点之前（不再掉到最后）', () => {
  const c = [
    { id: 'a', top: 10, bottom: 50, isDir: false },
    { id: 'b', top: 90, bottom: 130, isDir: false },
  ];
  assert.deepStrictEqual(Logic.dropTarget(c, 70), { targetId: 'b', position: 'before' });
});

test('dropTarget：源节点被排除后原地空隙也不会误判为末尾', () => {
  const c = [
    { id: 'd1', top: 10, bottom: 50, isDir: true },
    { id: 'd2', top: 90, bottom: 130, isDir: true },
    { id: 'l2', top: 130, bottom: 170, isDir: false },
  ];
  // y=70 是源节点 l1 被排除后留下的空隙
  const hint = Logic.dropTarget(c, 70);
  assert.strictEqual(hint.targetId, 'd2');
  assert.strictEqual(hint.position, 'before');
});

test('搜索/筛选：名称、主机、用户名大小写不敏感', () => {
  const link = { name: 'Prod Web', server: '10.0.0.8', username: 'root', kind: 'ssh' };
  assert.strictEqual(Logic.matches(link, 'prod', 'all'), true);
  assert.strictEqual(Logic.matches(link, '10.0.0', 'all'), true);
  assert.strictEqual(Logic.matches(link, 'ROOT', 'all'), true);
  assert.strictEqual(Logic.matches(link, 'missing', 'all'), false);
});

test('搜索/筛选：协议筛选与空查询', () => {
  const ssh = { name: 'A', server: 'h', username: 'u', kind: 'ssh' };
  const rdp = { name: 'B', server: 'h', username: 'u', kind: 'rdp' };
  assert.strictEqual(Logic.matches(ssh, '', 'all'), true);
  assert.strictEqual(Logic.matches(ssh, '', 'rdp'), false);
  assert.strictEqual(Logic.matches(rdp, '', 'rdp'), true);
  assert.strictEqual(Logic.matches(ssh, '  ', 'ssh'), true);
});

test('主机端口：与 Rust 共用同一组端点样例', () => {
  for (const c of endpointCases) {
    assert.strictEqual(
      Logic.hostPort({ kind: c.kind, server: c.server }, c.default_port),
      c.endpoint,
      c.server,
    );
  }
});

test('主机端口：裸 IPv6 自动加方括号，单冒号显式端口保留', () => {
  assert.strictEqual(Logic.hostPort({ server: '::1' }, 22), '[::1]:22');
  assert.strictEqual(Logic.hostPort({ server: '2001:db8::1' }, 3389), '[2001:db8::1]:3389');
  assert.strictEqual(Logic.hostPort({ server: '[::1]:2022' }, 22), '[::1]:2022');
  assert.strictEqual(Logic.hostPort({ server: 'example.com:2222' }, 22), 'example.com:2222');
});

test('主机端口：空地址、非法方括号和非数字端口不抛异常', () => {
  assert.strictEqual(Logic.hostPort({ server: '' }, 22), '');
  assert.strictEqual(Logic.hostPort({ server: '[::1]junk' }, 22), '[::1]:22');
  assert.strictEqual(Logic.hostPort({ server: 'host:notaport' }, 22), 'host:notaport:22');
});

test('最终设置：0/空串继承默认，显式值和 false 保留，direct 不继承', () => {
  const defaults = {
    rdp: {
      size_index: 1,
      audio: 2,
      redirect_printer: null,
      direct: true,
    },
    ssh: {
      font_size: 13,
      font_name: 'Consolas',
      color_scheme: 'default',
      cjk_ambig_wide: null,
    },
    telnet: { font_size: 15, font_name: 'Telnet' },
  };
  const data = { defaults };
  const ssh = {
    kind: 'ssh',
    putty: { font_size: 0, font_name: '', color_scheme: 'Dracula', cjk_ambig_wide: false },
    rdp: { size_index: 0, audio: 3, redirect_printer: false, direct: false },
  };
  const e = Logic.effective(data, ssh);
  assert.strictEqual(e.putty.font_size, 13);
  assert.strictEqual(e.putty.font_name, 'Consolas');
  assert.strictEqual(e.putty.color_scheme, 'Dracula');
  assert.strictEqual(e.putty.cjk_ambig_wide, false);
  assert.strictEqual(e.rdp.size_index, 1);
  assert.strictEqual(e.rdp.audio, 3);
  assert.strictEqual(e.rdp.redirect_printer, false);
  assert.strictEqual(e.rdp.direct, false, '条目 direct=false 不能被默认值覆盖');

  const telnet = { kind: 'telnet', putty: { font_size: 0 } };
  assert.strictEqual(Logic.effective(data, telnet).putty.font_size, 15);
  const explicit = { kind: 'ssh', putty: { font_size: 20 } };
  assert.strictEqual(Logic.effective(data, explicit).putty.font_size, 20);
});

test('最终设置：不修改原始条目，direct=true 保留', () => {
  const defaults = { rdp: { audio: 2, direct: false }, ssh: {}, telnet: {} };
  const link = { kind: 'rdp', rdp: { direct: true }, putty: {} };
  const e = Logic.effective({ defaults }, link);
  assert.strictEqual(e.rdp.direct, true);
  assert.strictEqual(e.rdp.audio, 2);
  assert.strictEqual(link.rdp.direct, true);
  assert.strictEqual(link.rdp.audio, undefined, 'effective 不能往原条目写默认值');
});

test('打开密码：空值、过短、不一致、可提交', () => {
  assert.deepStrictEqual(Logic.passwordSetupState('', ''), {
    password: 'empty', confirm: 'empty', canSubmit: false, minLength: 6,
  });
  assert.deepStrictEqual(Logic.passwordSetupState('123', ''), {
    password: 'short', confirm: 'empty', canSubmit: false, minLength: 6,
  });
  assert.deepStrictEqual(Logic.passwordSetupState('secret1', 'secret2'), {
    password: 'ok', confirm: 'mismatch', canSubmit: false, minLength: 6,
  });
  assert.deepStrictEqual(Logic.passwordSetupState('secret1', 'secret1'), {
    password: 'ok', confirm: 'ok', canSubmit: true, minLength: 6,
  });
});

test('打开密码：两次一致但密码过短仍不可提交', () => {
  assert.deepStrictEqual(Logic.passwordSetupState('123', '123'), {
    password: 'short', confirm: 'short', canSubmit: false, minLength: 6,
  });
});

test('打开密码：密码有效但确认未填不可提交', () => {
  assert.deepStrictEqual(Logic.passwordSetupState('secret1', ''), {
    password: 'ok', confirm: 'empty', canSubmit: false, minLength: 6,
  });
});

test('打开密码：自定义最小长度与空白字符', () => {
  assert.deepStrictEqual(Logic.passwordSetupState('12345678', '12345678', 8), {
    password: 'ok', confirm: 'ok', canSubmit: true, minLength: 8,
  });
  assert.deepStrictEqual(Logic.passwordSetupState('      ', '      '), {
    password: 'short', confirm: 'short', canSubmit: false, minLength: 6,
  });
});

console.log(`\n${n} 项通过`);
