#!/usr/bin/env node
// [check-computers-view] Поведенческий гейт решений вкладки «Компьютеры»
// (фаза 45.1, план 11; D-07, D-08, D-11, D-14, D-16, D-17).
//
// Исполняет НАСТОЯЩИЙ features/link/computersView.ts через стенд _rune-harness.mjs.
// Кейсы:
//   [S1] строка состояния: приоритет ошибка > устанавливается > ждёт простоя > скачивается > ожидает
//        подключения; версия совпала с целевой — строки нет; слов о каналах нет;
//   [T1] подсказка версии: строки без данных пропускаются;
//   [R1] sortRows: не устаревшие первыми, «в сети» выше, затем lastSeenAt по убыванию;
//   [C1] laggingTargets / staleTargets: скрытые и онлайн не считаются;
//   [M1] menuModel: состав, причины недоступности, разделители, опасные последними.
//
// Usage: node scripts/check-computers-view.mjs [--selftest]

import { gateMain, installHarness, srcUrl } from './_rune-harness.mjs';

const TAG = '[check-computers-view]';
const F = 'features/link/computersView.ts';

const row = (o = {}) => ({
  deviceId: 'd1',
  hostname: 'PC-EXAMPLE-01',
  os: 'windows',
  arch: 'x86_64',
  clientVersion: '0.0.1',
  lastUserFullName: 'Иванов И.И.',
  firstSeenAt: 1,
  lastSeenAt: 100,
  enrolledViaInviteId: null,
  hasActiveLogin: true,
  banned: false,
  revokedAt: null,
  channel: 'stable',
  channelSource: 'user',
  targetVersion: '0.0.2',
  online: false,
  updateState: null,
  updateReason: null,
  updateBuild: null,
  updateStateAt: null,
  lastCheckAt: null,
  updateNowPending: false,
  updateNowBlock: null,
  hidden: false,
  stale: false,
  ...o,
});

async function runCases(overrides) {
  installHarness({ overrides });
  const v = await import(srcUrl(F));
  const bad = [];
  const expect = (code, cond, msg) => {
    if (!cond) bad.push(`[${code}] ${msg}`);
  };
  const txt = (r) => v.statusLine(r)?.text ?? null;

  // S1
  expect('S1', txt(row()) === null, 'без состояния строка должна отсутствовать');
  expect(
    'S1',
    txt(row({ updateState: 'error', updateReason: 'download' })) === 'ошибка скачивания',
    'ошибка скачивания',
  );
  expect(
    'S1',
    txt(row({ updateState: 'error', updateReason: 'signature' })) === 'ошибка подписи',
    'ошибка подписи',
  );
  expect(
    'S1',
    txt(row({ updateState: 'error', updateReason: 'install' })) === 'ошибка установки',
    'ошибка установки',
  );
  expect(
    'S1',
    v.statusLine(row({ updateState: 'error', updateReason: 'install' }))?.tone === 'danger',
    'тон ошибки',
  );
  expect('S1', txt(row({ updateState: 'installing' })) === 'устанавливается', 'устанавливается');
  expect('S1', txt(row({ updateState: 'downloaded' })) === 'ждёт простоя', 'ждёт простоя');
  expect('S1', txt(row({ updateState: 'downloading' })) === 'скачивается', 'скачивается');
  expect(
    'S1',
    v.statusLine(row({ updateState: 'downloaded' }))?.tone === 'secondary',
    'тон «ждёт простоя»',
  );
  expect(
    'S1',
    txt(row({ updateNowPending: true, online: false })) === 'ожидает подключения',
    'ожидает подключения',
  );
  expect(
    'S1',
    txt(row({ updateNowPending: true, online: true })) === null,
    'в сети отметка не показывается',
  );
  expect(
    'S1',
    txt(row({ updateState: 'downloaded', updateNowPending: true })) === 'ждёт простоя',
    'состояние клиента выше «ожидает подключения»',
  );
  expect(
    'S1',
    txt(row({ clientVersion: '0.0.2', updateState: 'error', updateReason: 'install' })) === null,
    'версия совпала с целевой — прежняя ошибка не показывается',
  );
  for (const st of ['downloading', 'downloaded', 'installing']) {
    const t = txt(row({ updateState: st }));
    expect('S1', !/канал|стабильн|тестов/i.test(t ?? ''), `слова о каналах в «${t}»`);
  }

  expect(
    'S1',
    txt(row({ updateState: 'error', updateReason: 'download', updateNowPending: true })) ===
      'ошибка скачивания',
    'ошибка выше «ожидает подключения»',
  );

  // T1
  const fmt = (ts) => `T${ts}`;
  expect(
    'T1',
    v.versionTooltip(row(), fmt) === 'Установлена: 0.0.1\nНазначена: 0.0.2',
    `пустая подсказка: ${JSON.stringify(v.versionTooltip(row(), fmt))}`,
  );
  const full = v.versionTooltip(
    row({
      updateState: 'error',
      updateReason: 'signature',
      updateStateAt: 5,
      lastCheckAt: 7,
      updateBuild: '0.0.3',
    }),
    fmt,
  );
  expect(
    'T1',
    full ===
      'Установлена: 0.0.1\nНазначена: 0.0.2\nСостояние: подпись сборки не прошла проверку, сборка не установлена — T5\nПоследняя проверка: T7\nСборка в работе: 0.0.3',
    `полная подсказка: ${JSON.stringify(full)}`,
  );
  expect(
    'T1',
    !v.versionTooltip(row({ targetVersion: null }), fmt).includes('Назначена'),
    'строка «Назначена» без целевой версии',
  );

  // R1
  const rs = v
    .sortRows([
      row({ deviceId: 'old', stale: true, online: true, lastSeenAt: 900 }),
      row({ deviceId: 'off-new', lastSeenAt: 50 }),
      row({ deviceId: 'on', online: true, lastSeenAt: 10 }),
      row({ deviceId: 'off-newer', lastSeenAt: 80 }),
    ])
    .map((r) => r.deviceId);
  expect('R1', rs.join() === 'on,off-newer,off-new,old', `порядок: ${rs.join()}`);

  // C1
  const rows = [
    row({ deviceId: 'a' }),
    row({ deviceId: 'b', hidden: true }),
    row({ deviceId: 'c', updateNowBlock: 'up_to_date' }),
    row({ deviceId: 'd', updateNowBlock: 'pending' }),
  ];
  expect(
    'C1',
    v
      .laggingTargets(rows)
      .map((r) => r.deviceId)
      .join() === 'a',
    'laggingTargets должен вернуть только a',
  );
  const st = [
    row({ deviceId: 's1', stale: true }),
    row({ deviceId: 's2', stale: true, online: true }),
    row({ deviceId: 's3', stale: true, hidden: true }),
    row({ deviceId: 's4' }),
  ];
  expect(
    'C1',
    v
      .staleTargets(st)
      .map((r) => r.deviceId)
      .join() === 's1',
    'staleTargets должен вернуть только s1',
  );

  // M1
  const keys = (r) =>
    v
      .menuModel(r)
      .map((m) => m.key)
      .join();
  expect(
    'M1',
    keys(row()) === 'update_now,pin_stable,test_add,hide,ban,delete',
    `меню обычного ПК: ${keys(row())}`,
  );
  const m0 = v.menuModel(row());
  const sep = m0.map((m) => (m.separatorBefore ? 1 : 0)).join('');
  expect('M1', sep === '010110', `разделители: ${sep}`);
  expect('M1', m0[m0.length - 1].key === 'delete', '«Удалить…» должен быть последним');
  expect(
    'M1',
    m0
      .filter((m) => m.danger)
      .map((m) => m.key)
      .join() === 'ban,delete',
    'danger у Запретить и Удалить',
  );
  expect(
    'M1',
    m0.every((m) => m.disabledReason === null),
    'у обычного ПК нет недоступных пунктов',
  );
  const reason = (r, key) => v.menuModel(r).find((m) => m.key === key)?.disabledReason;
  expect(
    'M1',
    reason(row({ updateNowBlock: 'up_to_date' }), 'update_now') ===
      'Уже установлена назначенная версия',
    'причина up_to_date',
  );
  expect(
    'M1',
    reason(row({ updateNowBlock: 'no_build' }), 'update_now') ===
      'Сборка для этого компьютера не назначена',
    'причина no_build',
  );
  expect(
    'M1',
    reason(row({ updateNowBlock: 'pending' }), 'update_now') === 'Уже ожидает подключения',
    'причина pending',
  );
  expect(
    'M1',
    reason(row({ online: true }), 'delete') ===
      'Компьютер сейчас в сети. Удалить можно только отключённый — сначала запретите его',
    'Удалить для online должен быть недоступен с причиной',
  );
  expect('M1', reason(row({ online: false }), 'delete') === null, 'Удалить оффлайн доступен');
  expect(
    'M1',
    keys(row({ channel: 'stable', channelSource: 'device' })).startsWith(
      'update_now,unpin,test_add',
    ),
    'закреплён: «Снять закрепление»',
  );
  expect(
    'M1',
    keys(row({ channel: 'test', channelSource: 'device' })).startsWith(
      'update_now,pin_stable,test_remove',
    ),
    'в тестовом составе: «Убрать из тестового состава»',
  );
  expect(
    'M1',
    keys(row({ channel: 'test', channelSource: 'user' })).startsWith(
      'update_now,pin_stable,test_add',
    ),
    'тест по пользователю — компьютер в составе не состоит',
  );
  expect('M1', keys(row({ hidden: true })).includes('show,'), '«Показать» у скрытого');
  const banned = v.menuModel(row({ banned: true }));
  expect(
    'M1',
    banned.map((m) => m.key).join() === 'hide,allow,delete',
    `меню запрещённого: ${banned.map((m) => m.key).join()}`,
  );
  expect('M1', banned.find((m) => m.key === 'allow')?.danger === false, '«Разрешить» не danger');
  expect(
    'M1',
    keys(row({ os: 'macos' })) === 'hide,ban,delete',
    `меню не-Windows: ${keys(row({ os: 'macos' }))}`,
  );
  return bad;
}

const A = (name, from, to, expect, extra = {}) => ({ name, file: F, from, to, expect, ...extra });
const MUTANTS = [
  A(
    'ожидание подключения выше ошибки',
    'if (settled(r)) return null;\n  if (r.updateState',
    "if (settled(r)) return null;\n  if (r.updateNowPending && !r.online) return 'pending';\n  if (r.updateState",
    'S1',
  ),
  A('Удалить… для online не блокируется', 'r.online ? REASON.deleteOnline : null', 'null', 'M1'),
  A(
    'hidden входит в staleTargets',
    'r.stale && !r.online && !r.hidden',
    'r.stale && !r.online',
    'C1',
  ),
  A(
    'Удалить… не последний пункт',
    "item(4, 'delete', 'Удалить…', r.online ? REASON.deleteOnline : null, true);",
    "item(4, 'delete', 'Удалить…', r.online ? REASON.deleteOnline : null, true);\n  item(4, 'allow', 'Разрешить');",
    'M1',
  ),
  A(
    'версия совпала, ошибка остаётся',
    'if (settled(r)) return null;\n  if (r.updateState',
    'if (r.updateState',
    'S1',
  ),
  A(
    'laggingTargets включает скрытые',
    '!r.hidden && r.updateNowBlock == null',
    'r.updateNowBlock == null',
    'C1',
  ),
  A('устаревшие не в конце', 'if (a.stale !== b.stale) return a.stale ? 1 : -1;', '', 'R1'),
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
