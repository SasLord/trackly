#!/usr/bin/env node
// [check-chat-presence] Гейт кружка присутствия (Фаза 55.2, план 04; ONL-01, D-09..D-13).
//
// Структура по исходникам без комментариев:
//   [P1] Avatar: состояние читается из источника только при presence, kind === 'person' и
//        числовом id - все условия стоят ДО вызова lookup, соединены &&; presence по
//        умолчанию true;
//   [P2] Avatar: без записи кружка нет; при кружке title «В сети»/«Отошёл»/«Не в сети»,
//        aria-label «Имя: состояние» (IN-06), role="img", без кружка или при announce={false}
//        aria-hidden; маска с -webkit- вариантом;
//   [P16] IN-06: строка беседы (сама озвучивает состояние) - announce={false}, прочие нет
//        (AvatarButton проверяет P19);
//   [P3] D-10: ForwardModal, все три списка MessageInfoModal, NotifyCard, UserAvatar Trackly, меню
//        учётной записи и «Профиль» Link - presence={false};
//   [P4] фиктивный id (номер беседы или сообщения): ConversationRow, ConversationHeader и
//        MessageGroup выключают кружок, когда id пользователя неизвестен;
//   [P17] фото (Фаза 55.3, T-55.3-08): там, где id бывает номером беседы, сообщения или именем,
//        photo= стоит дословно по таблице PHOTO;
//   [P18] в прочих местах id - всегда id человека, photo= там не пишут;
//   [P19] просмотр крупно (Фаза 55.3, D-15): AvatarButton только в шапке, ленте и «Участниках»,
//        Avatar внутри кнопки молчит, щелчок не всплывает, AvatarViewer берёт только `large`;
//   [P5] прочие места вызова кружок не выключают (D-09).
// Поведение стора stores/presence.svelte.ts (план 06; подменные часы, заглушка ws и host.call):
//   [P6] снимок заменяет состояние целиком, state null удаляет запись, ресинк перечитывает;
//   [P7] кадр, пришедший пока снимок в пути, накатывается поверх снимка;
//   [P8] DSN-05: после ws_lost 29 с кружки есть, на 30-й нет; ресинк отменяет таймер;
//   [P9] отказ снимка глотается; после обрыва прежнее состояние не остаётся;
//   [P10] смена пользователя и остановка очищают, ответ прежнего пользователя отбрасывается;
//   [P15] WR-02: после отказа снимок повторяется по паузам 2/5/15 с; 404 старого сервера,
//         обрыв и удачный снимок повтор снимают;
//   [P14] im_presence_batch (WR-01) применяется по порядку и накатывается поверх снимка.
// Подключение источника (план 07):
//   [P11] Link и Trackly вызывают setPresenceSource(presenceOf) при инициализации;
//   [P12] общий запуск ветки (threadSession) запускает и останавливает сторы присутствия и набора;
//   [P13] Link на link-window-hidden гасит сигналы набора (D-16).
// Ограничение: не рендер. Вид кружка, вырез и подсказка проверяются только в приложении.
//
// Usage: node scripts/check-chat-presence.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { gateMain, installHarness, pkgUrl, SRC, UI } from './_rune-harness.mjs';
import { installFakeClock } from './_fake-clock.mjs';
import { walk } from './_roots.mjs';
import { stripComments } from './_strip.mjs';

const TAG = '[check-chat-presence]';
const AV = '../../packages/link-design/src/Avatar.svelte';
const CH = '../../packages/chat/src/components';
const FWD = `${CH}/ForwardModal.svelte`;
const INFO = `${CH}/MessageInfoModal.svelte`;
const CARD = `${CH}/NotifyCard.svelte`;
const ROW = `${CH}/ConversationRow.svelte`;
const HEAD = `${CH}/ConversationHeader.svelte`;
const GRP = `${CH}/MessageGroup.svelte`;
const MEMBERS = `${CH}/MembersPanel.svelte`;
const BUTTON = `${CH}/AvatarButton.svelte`;
const VIEWER = `${CH}/AvatarViewer.svelte`;
const STORE = '../../packages/chat/src/stores/presence.svelte.ts';
const SHELL = `${CH}/ChatShell.svelte`;
const SESSION = '../../packages/chat/src/threadSession.ts';
const LINK_APP = '../../link-ui/src/App.svelte';
const SCREEN = '../src/features/chat/ChatScreen.svelte';
const USER_AV = '../src/features/profile/UserAvatar.svelte';
const LINK_MENU = '../../link-ui/src/components/AccountMenu.svelte';
const LINK_PROFILE = '../../link-ui/src/components/ProfilePanel.svelte';

const STUBS = {
  '@trackly/transport/ws': `export function onWsEvent(h) { const s = globalThis.__h.ws; s.add(h); return () => s.delete(h); }
  export function onWsResync(h) { const s = globalThis.__h.resync; s.add(h); return () => s.delete(h); }`,
};

/** Файлы, где выключение или условие presence разрешено; во всех прочих - запрещено. */
const GUARDED = new Set([FWD, INFO, CARD, USER_AV, LINK_MENU, LINK_PROFILE, ROW, HEAD, GRP]);
/** Единственные места с photo=: условие «id человека известен». */
const PHOTO = [
  [HEAD, 'photo={conversation.peerUserId != null}'],
  [ROW, 'photo={conversation.peerUserId != null}'],
  [GRP, 'photo={group.authorUserId != null}'],
  [FWD, 'photo={isRoomLike(c.kind) || c.peerUserId != null}'],
  [CARD, 'photo={item.authorUserId != null}'],
];

function read(rel, overrides) {
  const abs = path.join(SRC, rel);
  let src = fs.readFileSync(abs, 'utf8');
  for (const [from, to] of overrides[abs] ?? []) {
    const n = src.split(from).length - 1;
    if (n !== 1) throw new Error(`якорь мутации встречается ${n} раз в ${rel}: ${from}`);
    src = src.replace(from, () => to);
  }
  return stripComments(src);
}

/** Вызовы Avatar и AvatarButton: у кнопки те же пропы. */
const calls = (src) => src.match(/<Avatar(?:Button)?\b[\s\S]*?\/>/g) ?? [];
const squash = (s) => s.replace(/\s+/g, ' ');

async function runCases(overrides) {
  const bad = [];
  const expect = (code, cond, text) => {
    if (!cond) bad.push(`[${code}] ${text}`);
  };

  const av = squash(read(AV, overrides));
  const state = /const presenceState = \$derived\( ?(.*?) ?\);/.exec(av)?.[1] ?? '';
  const parts = /^([^?|]+?) \? lookup\(id\) : null,?$/.exec(state.trim())?.[1];
  const conds = (parts ?? '').split('&&').map((c) => c.trim());
  for (const c of ['presence', "kind === 'person'", "typeof id === 'number'", 'lookup'])
    expect('P1', conds.includes(c), `до lookup(id) нет условия ${c}: «${state}»`);
  expect('P1', av.split('lookup(').length === 2, 'lookup вызывается не ровно один раз');
  expect('P1', /\bpresence = true,/.test(av), 'presence не включён по умолчанию');

  expect(
    'P2',
    /\{#if presenceState\} <span class="dot \{presenceState\}">/.test(av),
    'кружок без условия state',
  );
  expect('P2', av.includes('class:cut={presenceState}'), 'вырез без условия state');
  for (const [k, t] of [
    ['online', 'В сети'],
    ['away', 'Отошёл'],
    ['offline', 'Не в сети'],
  ])
    expect('P2', av.includes(`${k}: '${t}'`), `нет подписи «${t}»`);
  for (const a of [
    "role={spoken ? 'img' : undefined}",
    'title={label}',
    'aria-label={spoken}',
    "aria-hidden={spoken ? undefined : 'true'}",
    'const spoken = $derived(label && announce ? (name ? `${name}: ${label}` : label) : undefined);',
    'announce = true,',
    '-webkit-mask: radial-gradient(',
  ])
    expect('P2', av.includes(a), `в Avatar нет «${a}»`);

  for (const [rel, count] of [
    [FWD, 1],
    [INFO, 3],
    [CARD, 1],
    [USER_AV, 1],
    [LINK_MENU, 2],
    [LINK_PROFILE, 1],
  ]) {
    const c = calls(read(rel, overrides));
    expect('P3', c.length === count, `${path.basename(rel)}: вызовов ${c.length}, нужно ${count}`);
    expect(
      'P3',
      c.every((x) => x.includes('presence={false}')),
      `${path.basename(rel)}: есть аватар без presence={false}`,
    );
  }

  for (const [rel, attr] of [
    [ROW, 'presence={conversation.peerUserId != null}'],
    [HEAD, 'presence={conversation.peerUserId != null}'],
    [GRP, 'presence={group.authorUserId != null}'],
  ]) {
    const c = calls(read(rel, overrides));
    expect('P4', c.length === 1, `${path.basename(rel)}: вызовов ${c.length}, нужен 1`);
    expect('P4', c[0]?.includes(attr), `${path.basename(rel)}: нет ${attr}`);
  }

  for (const [rel, attr] of PHOTO) {
    const c = calls(read(rel, overrides));
    expect(
      'P17',
      c.length === 1 && c[0].includes(attr),
      `${path.basename(rel)}: нет ${attr} - по номеру беседы найдётся чужое фото`,
    );
  }
  expect(
    'P17',
    /item\.convKind === 'room'\s*\? item\.convId\s*: \(item\.authorUserId \?\? item\.authorName\)\}/.test(
      calls(read(CARD, overrides))[0] ?? '',
    ),
    'NotifyCard: id не автора, цвет инициалов разойдётся с чатом',
  );
  const photoFiles = new Set(PHOTO.map(([rel]) => path.join(SRC, rel)));
  for (const file of walk({ exts: ['.svelte'] })) {
    if (photoFiles.has(file)) continue;
    for (const c of calls(read(path.relative(SRC, file), overrides)))
      expect('P18', !/\bphoto\b/.test(c), `${path.relative(UI, file)}: лишний photo=`);
  }

  const rowCall = calls(read(ROW, overrides))[0] ?? '';
  expect('P16', rowCall.includes('announce={false}'), 'ConversationRow: состояние читается дважды');
  let announcers = 0;
  for (const file of walk({ exts: ['.svelte'] }))
    for (const c of file === path.join(SRC, BUTTON)
      ? []
      : calls(read(path.relative(SRC, file), overrides)))
      if (/\bannounce\b/.test(c)) announcers++;
  expect(
    'P16',
    announcers === 1,
    `announce у ${announcers} вызовов Avatar, нужен 1 (строка беседы)`,
  );

  const inPlace = walk({ exts: ['.svelte'] })
    .filter((file) => /<AvatarButton\b/.test(read(path.relative(SRC, file), overrides)))
    .map((file) => path.basename(file))
    .sort();
  expect(
    'P19',
    inPlace.join() === [HEAD, MEMBERS, GRP].map((rel) => path.basename(rel)).join(),
    `AvatarButton стоит в: ${inPlace.join(', ')}`,
  );
  const button = squash(read(BUTTON, overrides));
  expect(
    'P19',
    /<button\b[^>]*aria-label=\{label\}[\s\S]*?<Avatar \{\.\.\.props\} announce=\{false\} \/> <\/button>/.test(
      button,
    ) && button.includes('`Открыть фото: ${props.name}'),
    'AvatarButton: кнопка без подписи или Avatar внутри неё озвучивает состояние второй раз',
  );
  expect('P19', button.includes('e.stopPropagation();'), 'AvatarButton: щелчок всплывает');
  const viewer = squash(read(VIEWER, overrides));
  expect(
    'P19',
    viewer.includes('{#each [urls.large] as src (src)}') && !/\bsource\b|\bsmall\b/.test(viewer),
    'AvatarViewer: показан не вырезанный кадр',
  );

  const guarded = new Set([...GUARDED].map((r) => path.join(SRC, r)));
  let others = 0;
  // Все корни фронтенда (ui, packages/*, link-ui) - общий обходчик _roots.mjs.
  for (const file of walk({ exts: ['.svelte'] })) {
    if (guarded.has(file)) continue;
    for (const c of calls(read(path.relative(SRC, file), overrides))) {
      others++;
      expect('P5', !/\bpresence\b/.test(c), `${path.relative(UI, file)}: кружок выключен`);
    }
  }
  expect('P5', others >= 8, `прочих вызовов ${others} (< 8) - вакуум`);

  for (const rel of [LINK_APP, SCREEN]) {
    const src = squash(read(rel, overrides));
    // Вызов на верхнем уровне <script>: setContext действует только при инициализации.
    expect(
      'P11',
      /\n {2}setPresenceSource\(presenceOf\);/.test(read(rel, overrides)) &&
        src.includes("from '@trackly/link-design/presence'"),
      `${path.basename(rel)}: нет setPresenceSource(presenceOf) при инициализации`,
    );
  }
  const session = squash(read(SESSION, overrides));
  for (const name of ['startChatPresence', 'startChatTyping'])
    expect('P12', session.includes(`stops.push(${name}());`), `threadSession: ${name} не запущен`);
  expect(
    'P12',
    session.includes('for (const stop of stops.reverse()) stop();') &&
      /const stopRuntime = startThreadRuntime\(\{.*stopRuntime\(\);/.test(
        squash(read(SHELL, overrides)),
      ),
    'ChatShell не запускает фоновые части или не останавливает их',
  );
  expect(
    'P13',
    /subscribeNative\('link-window-hidden', \(\) => \{[^}]*stopAllTyping\(\);[^}]*\}\);/.test(
      squash(read(LINK_APP, overrides)),
    ),
    'App Link: скрытие окна не гасит набор',
  );

  await storeCases(overrides, expect);

  return bad;
}

async function storeCases(overrides, expect) {
  const H = { ws: new Set(), resync: new Set(), calls: [], waiting: [] };
  globalThis.__h = H;
  installHarness({ stubs: STUBS, overrides });
  const hostMod = await import(pkgUrl('chat', 'host.ts'));
  hostMod.setChatHost({
    call: (n) => {
      H.calls.push(n);
      return new Promise((resolve, reject) => H.waiting.push({ resolve, reject }));
    },
    userId: () => 1,
    now: () => 0,
  });
  const scoped = await import(pkgUrl('kit', 'stores/userScoped.svelte.ts'));
  const p = await import(pkgUrl('chat', 'stores/presence.svelte.ts'));
  const clock = installFakeClock();
  const emit = (ev) => {
    for (const h of [...H.ws]) h(ev);
  };
  const frame = (userId, state) => emit({ type: 'im_presence', userId, state });
  const resync = () => {
    for (const h of [...H.resync]) h();
  };
  const users = (...list) => ({ users: list.map(([userId, state]) => ({ userId, state })) });
  const answer = async (value) => {
    H.waiting.shift()?.resolve(value);
    await clock.flush();
  };
  const refuse = async () => {
    H.waiting.shift()?.reject({ code: 'HTTP_404' });
    await clock.flush();
  };
  const see = (code, text, want, ids = [5, 6]) => {
    const got = JSON.stringify(ids.map((i) => p.presenceOf(i)));
    expect(code, got === JSON.stringify(want), `${text}: ${got} != ${JSON.stringify(want)}`);
  };

  const stop = p.startChatPresence();
  expect('P6', H.calls[0] === 'im_presence_snapshot', `вызов: ${H.calls}`);
  await answer(users([5, 'online'], [6, 'away']));
  see('P6', 'снимок', ['online', 'away']);
  frame(5, null);
  see('P6', 'state null', [null, 'away']);
  resync();
  await answer(users([5, 'offline']));
  see('P6', 'ресинк заменяет целиком', ['offline', null]);

  resync();
  frame(5, 'offline');
  frame(7, 'away');
  await answer(users([5, 'online'], [6, 'online']));
  see('P7', 'кадр во время снимка', ['offline', 'online', 'away'], [5, 6, 7]);

  const batch = (...list) =>
    emit({ type: 'im_presence_batch', users: list.map(([userId, state]) => ({ userId, state })) });
  batch([5, 'away'], [6, null], [5, 'online']);
  see('P14', 'пачка по порядку', ['online', null, 'away'], [5, 6, 7]);
  resync();
  batch([6, 'away']);
  await answer(users([5, 'online'], [6, 'online']));
  see('P14', 'пачка во время снимка', ['online', 'away']);
  frame(5, 'offline');
  frame(6, 'online');

  emit({ type: 'ws_lost' });
  await clock.advance(29_000);
  see('P8', '29 с после обрыва', ['offline', 'online']);
  await clock.advance(1000);
  see('P8', '30 с после обрыва', [null, null]);
  resync();
  await answer(users([5, 'online']));
  see('P8', 'новый снимок', ['online', null]);
  emit({ type: 'ws_lost' });
  await clock.advance(10_000);
  resync();
  await answer(users([5, 'away']));
  await clock.advance(30_000);
  see('P8', 'ресинк отменил таймер', ['away', null]);
  resync();
  emit({ type: 'ws_lost' });
  await clock.advance(30_000);
  await answer(users([5, 'online']));
  see('P8', 'снимок, начатый до обрыва', [null, null]);

  resync();
  await refuse();
  frame(6, 'online');
  see('P9', 'кадр после отказа', [null, 'online']);
  resync();
  await refuse();
  see('P9', 'отказ без обрыва состояние не трогает', [null, 'online']);
  emit({ type: 'ws_lost' });
  resync();
  await refuse();
  see('P9', 'отказ после обрыва', [null, null]);

  const fail = async () => {
    H.waiting.shift()?.reject({ code: 'HTTP_503' });
    await clock.flush();
  };
  const calledSince = (n) => H.calls.length - n;
  resync();
  await answer(users([5, 'online'], [6, 'online']));
  emit({ type: 'ws_lost' });
  resync();
  await fail();
  see('P15', 'отказ после обрыва', [null, null]);
  let n = H.calls.length;
  await clock.advance(1999);
  expect('P15', calledSince(n) === 0, 'повтор раньше 2 с');
  await clock.advance(1);
  expect('P15', calledSince(n) === 1, `через 2 с повторов ${calledSince(n)}, нужен 1`);
  await fail();
  n = H.calls.length;
  await clock.advance(4999);
  expect('P15', calledSince(n) === 0, 'вторая пауза короче 5 с');
  await clock.advance(1);
  expect('P15', calledSince(n) === 1, 'нет второго повтора через 5 с');
  await answer(users([5, 'away']));
  see('P15', 'повтор вернул кружки', ['away', null]);
  n = H.calls.length;
  await clock.advance(60_000);
  expect('P15', calledSince(n) === 0, 'повтор после удачного снимка');
  resync();
  await refuse();
  n = H.calls.length;
  await clock.advance(60_000);
  expect('P15', calledSince(n) === 0, '404 старого сервера повторяется');
  resync();
  await fail();
  n = H.calls.length;
  emit({ type: 'ws_lost' });
  await clock.advance(60_000);
  expect('P15', calledSince(n) === 0, 'повтор после обрыва связи');

  resync();
  await answer(users([5, 'online']));
  resync();
  scoped.resetUserScoped();
  see('P10', 'смена пользователя', [null, null]);
  await answer(users([5, 'online']));
  see('P10', 'ответ прежнему пользователю', [null, null]);
  const second = p.startChatPresence();
  await answer(users([5, 'online']));
  second();
  second();
  frame(6, 'away');
  see('P10', 'повторная остановка не снимает чужую подписку', ['online', 'away']);
  stop();
  see('P10', 'остановка очищает', [null, null]);
  frame(5, 'online');
  see('P10', 'после остановки', [null, null]);
}

const MUTANTS = [
  ...[LINK_APP, SCREEN].map((file) => ({
    name: `${path.basename(file)}: источник присутствия не подключён`,
    file,
    from: '  setPresenceSource(presenceOf);\n',
    to: '',
    expect: 'P11',
  })),
  {
    name: 'присутствие не запускается',
    file: SESSION,
    from: '  stops.push(startChatPresence());\n',
    to: '',
    expect: 'P12',
  },
  {
    name: 'приём набора не запускается',
    file: SESSION,
    from: '  stops.push(startChatTyping());\n',
    to: '',
    expect: 'P12',
  },
  {
    name: 'ChatShell не останавливает фоновые части',
    file: SHELL,
    from: '      stopRuntime();\n',
    to: '',
    expect: 'P12',
  },
  {
    name: 'скрытое окно Link не гасит набор',
    file: LINK_APP,
    from: '        stopAllTyping();\n',
    to: '',
    expect: 'P13',
  },
  {
    name: 'снято условие kind',
    file: AV,
    from: "presence && kind === 'person' && typeof",
    to: 'presence && typeof',
    expect: 'P1',
  },
  {
    name: 'IN-06: читалка слышит состояние без имени',
    file: AV,
    from: 'label && announce ? (name ? `${name}: ${label}` : label) : undefined',
    to: 'label && announce ? label : undefined',
    expect: 'P2',
  },
  {
    name: 'IN-06: aria-label из одного состояния',
    file: AV,
    from: 'aria-label={spoken}',
    to: 'aria-label={label}',
    expect: 'P2',
  },
  {
    name: 'IN-06: строка беседы озвучивает состояние дважды',
    file: ROW,
    from: '      announce={false}\n',
    to: '',
    expect: 'P16',
  },
  {
    name: 'IN-06: лента выключила озвучку аватара',
    file: GRP,
    from: 'presence={group.authorUserId != null}',
    to: 'presence={group.authorUserId != null} announce={false}',
    expect: 'P16',
  },
  {
    name: 'условие kind переставлено после вызова lookup',
    file: AV,
    from: "presence && kind === 'person' && typeof id === 'number' && lookup ? lookup(id) : null,",
    to: "presence && typeof id === 'number' && lookup ? lookup(id) : kind === 'person' ? null : null,",
    expect: 'P1',
  },
  {
    name: 'кружок выключен по умолчанию',
    file: AV,
    from: 'presence = true,',
    to: 'presence = false,',
    expect: 'P1',
  },
  {
    name: 'нет варианта маски для WKWebView',
    file: AV,
    from: '-webkit-mask: radial-gradient(',
    to: '-webkit-mask-image: none; x: (',
    expect: 'P2',
  },
  {
    name: 'пересылка показывает кружок',
    file: FWD,
    from: 'presence={false}',
    to: '',
    expect: 'P3',
  },
  ...['r', 'u', 'p'].map((v) => ({
    name: `сведения о сообщении: список ${v} показывает кружок`,
    file: INFO,
    from: `id={${v}.userId} size={32} presence={false}`,
    to: `id={${v}.userId} size={32}`,
    expect: 'P3',
  })),
  {
    name: 'карточка уведомления показывает кружок',
    file: CARD,
    from: 'presence={false}',
    to: '',
    expect: 'P3',
  },
  {
    name: 'кружок вне чата',
    file: USER_AV,
    from: ' presence={false}',
    to: '',
    expect: 'P3',
  },
  ...[
    [LINK_PROFILE, 'size={96}'],
    [LINK_MENU, 'size={28}'],
    [LINK_MENU, 'size={40}'],
  ].map(([file, size]) => ({
    name: `${path.basename(file)}, ${size}: кружок у своего фото`,
    file,
    from: `${size} presence={false}`,
    to: size,
    expect: 'P3',
  })),
  ...[ROW, HEAD].map((file) => ({
    name: `${path.basename(file)}: кружок по номеру беседы`,
    file,
    from: 'presence={conversation.peerUserId != null}',
    to: '',
    expect: 'P4',
  })),
  {
    name: 'лента: кружок по номеру сообщения',
    file: GRP,
    from: 'presence={group.authorUserId != null}',
    to: '',
    expect: 'P4',
  },
  ...PHOTO.map(([file, attr]) => ({
    name: `${path.basename(file)}: фото по id, который не человек`,
    file,
    from: attr,
    to: '',
    expect: 'P17',
  })),
  {
    name: 'карточка уведомления красит инициалы по имени',
    file: CARD,
    from: '(item.authorUserId ?? item.authorName)',
    to: 'item.authorName',
    expect: 'P17',
  },
  {
    name: 'панель участников выключила фото',
    file: MEMBERS,
    from: 'id={row.userId} size={32}',
    to: 'id={row.userId} size={32} photo={false}',
    expect: 'P18',
  },
  {
    name: 'панель участников выключила кружок',
    file: MEMBERS,
    from: 'id={row.userId} size={32}',
    to: 'id={row.userId} size={32} presence={false}',
    expect: 'P5',
  },
  {
    name: 'просмотр крупно в списке бесед',
    file: ROW,
    from: '<Avatar\n',
    to: '<AvatarButton\n',
    expect: 'P19',
  },
  {
    name: 'в шапке беседы фото не открывается',
    file: HEAD,
    from: '<AvatarButton\n',
    to: '<Avatar\n',
    expect: 'P19',
  },
  {
    name: 'аватарка внутри кнопки озвучена второй раз',
    file: BUTTON,
    from: ' announce={false}',
    to: '',
    expect: 'P19',
  },
  {
    name: 'щелчок по аватарке всплывает к сообщению',
    file: BUTTON,
    from: '    e.stopPropagation();\n',
    to: '',
    expect: 'P19',
  },
  {
    name: 'просмотр показывает исходник',
    file: VIEWER,
    from: '[urls.large] as src',
    to: "[urls.large.replace('large', 'source')] as src",
    expect: 'P19',
  },
  {
    name: 'снимок затирает кадры, пришедшие пока он был в пути',
    file: STORE,
    from: 'for (const f of pending) apply(next, f);',
    to: '',
    expect: 'P7',
  },
  {
    name: 'буфер накатывается под снимок',
    file: STORE,
    edits: [
      ['for (const f of pending) apply(next, f);', ''],
      [
        'for (const u of users ?? []) {',
        'for (const f of pending) apply(next, f);\n  for (const u of users ?? []) {',
      ],
    ],
    expect: 'P7',
  },
  {
    name: 'пачка присутствия не применяется',
    file: STORE,
    from: 'for (const u of frame.users) {',
    to: 'for (const u of [] as typeof frame.users) {',
    expect: 'P14',
  },
  {
    name: 'пачка присутствия применяется задом наперёд',
    file: STORE,
    from: 'for (const u of frame.users) {',
    to: 'for (const u of [...frame.users].reverse()) {',
    expect: 'P14',
  },
  {
    name: 'пачка во время снимка не буферизуется',
    file: STORE,
    from: 'buffer?.push(one);',
    to: '',
    expect: 'P14',
  },
  {
    name: 'кружки скрываются сразу при обрыве',
    file: STORE,
    from: 'export const PRESENCE_LOST_GRACE_MS = 30_000;',
    to: 'export const PRESENCE_LOST_GRACE_MS = 0;',
    expect: 'P8',
  },
  {
    name: 'ресинк не отменяет таймер обрыва',
    file: STORE,
    from: 'function onResync(): void {\n  cancelLost();',
    to: 'function onResync(): void {',
    expect: 'P8',
  },
  {
    name: 'снимок после отказа не повторяется',
    file: STORE,
    from: 'if (users === null && retry) {',
    to: 'if (users === null && retry && false) {',
    expect: 'P15',
  },
  {
    name: 'пауза повтора не растёт',
    file: STORE,
    from: 'const delay = SNAPSHOT_RETRY_MS[Math.min(retryAttempt, SNAPSHOT_RETRY_MS.length - 1)];',
    to: 'const delay = SNAPSHOT_RETRY_MS[0];',
    expect: 'P15',
  },
  {
    name: '404 старого сервера повторяется',
    file: STORE,
    from: 'retry = !isMissingRoute(e);',
    to: 'retry = true;',
    expect: 'P15',
  },
  {
    name: 'обрыв не снимает повтор',
    file: STORE,
    from: 'buffer = null;\n  cancelRetry();\n  retryAttempt = 0;',
    to: 'buffer = null;',
    expect: 'P15',
  },
  {
    name: 'ответ прежнего пользователя применяется',
    file: STORE,
    from: 'if (mine !== token) return;',
    to: '',
    expect: 'P10',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
