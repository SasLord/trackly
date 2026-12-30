#!/usr/bin/env node
// [check-chat-shell] Гейт компонентов чата: то, что ломалось вживую и в ревью фазы 48, а в сторах не видно.
//
//   [L1] меню ДС Link: узел, вынесенный в остров, удаляется при уничтожении (поведение portal.ts),
//        LkMenu пользуется именно этим действием — иначе меню остаётся на экране навсегда;
//   [L2] Feed: сброс прокрутки зависит от id беседы, а не от объекта (объект меняется при каждом
//        обновлении списка, и лента прыгала);
//   [L3] Feed: подгрузка вниз помечена до отработки эффекта хвоста (CR-06); переход в конец грузит
//        последнюю страницу (WR-03); размер области отслеживается (WR-09); якорь — от текущей прокрутки (WR-15);
//   [L4] ChatShell: неудачное открытие повторяется по ресинку и по щелчку (WR-06);
//   [L7] порядок открытия общий с веткой: ChatShell сам сторы беседы не зовёт, а threadSession
//        открывает беседу, начинает отслеживание, ждёт сверку и только потом открывает черновик;
//   [L5] участники: подтверждение выхода не подменяет состав открытой панели (WR-07, поведение
//        стора), панель рисует только состав своей беседы;
//   [L6] явный выход стирает локальные копии до сброса пользователя (D-03, WR-12); фоновый отказ
//        чата не даёт тоста (WR-10).
// Ограничение: компоненты проверяются по тексту (DOM в гейте нет), вид и прокрутка — в приложении.
//
// Usage: node scripts/check-chat-shell.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { stripComments } from './_strip.mjs';
import { gateMain, installHarness, pkgUrl, SRC } from './_rune-harness.mjs';

const TAG = '[check-chat-shell]';
const CHAT = '../../packages/chat/src/';
const MENU = '../../packages/link-design/src/LkMenu.svelte';
const PORTAL = '../../packages/link-design/src/portal.ts';
const FEED = CHAT + 'components/Feed.svelte';
const SHELL = CHAT + 'components/ChatShell.svelte';
const SESSION = CHAT + 'threadSession.ts';
const PANEL = CHAT + 'components/MembersPanel.svelte';
const CMENU = CHAT + 'components/ConversationMenu.svelte';
const MEMB = CHAT + 'stores/membership.svelte.ts';
const SIDEBAR = 'features/layout/Sidebar.svelte';
const EMPL = 'features/layout/EmployeeLayout.svelte';
const MAIN = 'main.ts';

/** Тело блока, который открывается первой `{` после позиции at. */
function bodyFrom(src, at) {
  const open = src.indexOf('{', at);
  let depth = 0;
  for (let i = open; i >= 0 && i < src.length; i++) {
    if (src[i] === '{') depth++;
    else if (src[i] === '}' && --depth === 0) return src.slice(open + 1, i);
  }
  return '';
}

function fnBody(src, name) {
  const at = src.search(new RegExp(`function ${name}\\([^)]*\\)`));
  if (at < 0) return '';
  return bodyFrom(src, src.indexOf(')', at));
}

/** Куски идут в исходнике именно в этом порядке. */
function inOrder(src, ...parts) {
  let at = -1;
  for (const p of parts) {
    at = src.indexOf(p, at + 1);
    if (at < 0) return false;
  }
  return true;
}

async function runCases(overrides) {
  const read = (rel) => {
    const abs = path.join(SRC, rel);
    let src = fs.readFileSync(abs, 'utf8');
    for (const [from, to] of overrides[abs] ?? []) {
      const n = src.split(from).length - 1;
      if (n !== 1) throw new Error(`якорь мутации встречается ${n} раз в ${rel}: ${from}`);
      src = src.replace(from, () => to);
    }
    return stripComments(src);
  };
  installHarness({ stubs: {}, overrides });
  const bad = [];
  const expect = (code, cond, text) => {
    if (!cond) bad.push(`[${code}] ${text}`);
  };

  // L1
  const { mountInIsland } = await import(pkgUrl('link-design', 'portal.ts'));
  const island = { children: [], appendChild: (n) => island.children.push(n) };
  const node = {
    closest: (sel) => (sel === '.lk-root' ? island : null),
    remove: () => void (island.children = island.children.filter((n) => n !== node)),
  };
  const action = mountInIsland(node);
  expect('L1', island.children.length === 1, 'узел не перенесён в остров');
  action?.destroy?.();
  expect('L1', island.children.length === 0, 'узел меню остался в острове после уничтожения');
  const menu = read(MENU);
  expect(
    'L1',
    /import \{ mountInIsland \} from '\.\/portal'/.test(menu) && /use:mountInIsland/.test(menu),
    'LkMenu не пользуется действием portal.ts',
  );

  // L2
  const feed = read(FEED);
  expect(
    'L2',
    /const convId = \$derived\(conversation\?\.id \?\? null\);/.test(feed),
    'convId не $derived от id беседы',
  );
  let resetEffect = null;
  for (let at = feed.indexOf('$effect('); at >= 0; at = feed.indexOf('$effect(', at + 1)) {
    const body = bodyFrom(feed, at);
    if (/\binitialDone = false;/.test(body)) resetEffect = body;
  }
  expect(
    'L2',
    resetEffect !== null &&
      resetEffect.slice(0, resetEffect.indexOf('untrack(')).trim() === 'void convId;',
    'эффект сброса ленты зависит не только от id беседы',
  );

  // L3
  const newer = fnBody(feed, 'pageNewer');
  expect(
    'L3',
    inOrder(
      newer,
      'pagingNewer = true;',
      'await loadNewer();',
      'await tick();',
      'pagingNewer = false;',
    ) && newer.split('pagingNewer = false;').length === 2,
    'pageNewer: признак страницы снят раньше эффекта хвоста',
  );
  expect('L3', /fromPage: pagingNewer,/.test(feed), 'эффект хвоста не знает о подгрузке страницы');
  expect(
    'L3',
    inOrder(fnBody(feed, 'jumpDown'), 'hasNewer', 'await jumpToLatest();', 'scrollToBottom();'),
    'jumpDown не грузит последнюю страницу',
  );
  expect(
    'L3',
    inOrder(feed, 'new ResizeObserver(', 'ro.observe(listEl);', 'ro.disconnect();'),
    'размер области ленты не отслеживается',
  );
  expect(
    'L3',
    inOrder(
      fnBody(feed, 'pageOlder'),
      'await loadOlder();',
      'await tick();',
      'scrollTop: listEl.scrollTop',
    ),
    'pageOlder: позиция взята до запроса',
  );

  // L4
  const shell = read(SHELL);
  const session = read(SESSION);
  expect(
    'L4',
    session.includes('emit({ feedReady: true, failed: !ok });') &&
      shell.includes('openFailed = p.failed;'),
    'select не помечает неудачу',
  );
  expect(
    'L4',
    fnBody(shell, 'onopen').includes('!openFailed'),
    'щелчок по той же строке не повторяет открытие',
  );
  expect(
    'L4',
    shell.includes('onresync: () => session.retryFailed(),') &&
      session.includes('stops.push(subscribeResync(() => cfg.onresync?.()));') &&
      /retryFailed: \(\) => \{\s*if \(phase\.failed\) retry\(\);/.test(session),
    'ресинк не повторяет неудачное открытие',
  );

  // L7
  expect(
    'L7',
    inOrder(
      bodyFrom(
        session,
        session.indexOf('Promise<void> {', session.indexOf('async function select(')),
      ),
      'stopTracking();',
      'await openConversation(',
      'startTracking(',
      'loadForConversation(id)',
      'await awaitReconcile(RECONCILE_WAIT_MS, id);',
      'await openDraft(',
      'draftReady: true',
    ),
    'threadSession: нарушен порядок открытия беседы',
  );
  expect(
    'L7',
    !/\b(?:openConversation|closeConversation|startTracking|stopTracking|openDraft|closeDraft|awaitReconcile)\(/.test(
      shell,
    ),
    'ChatShell открывает или закрывает беседу мимо threadSession',
  );

  // L5
  const hostMod = await import(pkgUrl('chat', 'host.ts'));
  const person = (id) => ({ userId: id, fullName: 'Иванов И.И.', joinedAtUtc: id });
  hostMod.setChatHost({
    call: async (_n, a) => (a.conversationId === 1 ? [person(1)] : [person(2), person(3)]),
    userId: () => 1,
    now: () => 0,
  });
  const mem = await import(pkgUrl('chat', 'stores/membership.svelte.ts'));
  await mem.loadMembers(1);
  const asked = await mem.fetchMembers(2);
  expect('L5', asked?.length === 2, 'fetchMembers не вернул состав');
  expect(
    'L5',
    mem.chatMembers.conversationId === 1 && mem.chatMembers.list.length === 1,
    'запрос состава другой беседы подменил открытую панель',
  );
  mem.clearMembers(2);
  expect('L5', mem.chatMembers.list.length === 1, 'закрытие чужой панели очистило состав');
  expect('L5', !/\bloadMembers\b/.test(read(CMENU)), 'меню беседы пишет в стор панели');
  const panel = read(PANEL);
  expect(
    'L5',
    /const members = \$derived\(foreign \? foreignMembers : own \? chatMembers\.list : \[\]\);/.test(
      panel,
    ) &&
      /const own = \$derived\(!foreign && chatMembers\.conversationId === conversation\.id\);/.test(
        panel,
      ) &&
      panel.split('chatMembers.list').length === 2,
    'панель рисует состав без сверки беседы',
  );

  // L6
  for (const rel of [SIDEBAR, EMPL]) {
    expect(
      'L6',
      inOrder(
        fnBody(read(rel), 'logout'),
        'finally',
        'forgetLocalUser();',
        'authStore.user = null;',
      ),
      `${rel}: выход не стирает локальные копии чата`,
    );
  }
  const main = read(MAIN);
  expect(
    'L6',
    /onForbidden: \(_err, name\) => \{\s*if \(isBackgroundChatCall\(name\)\) return;/.test(main),
    'main.ts: тост на фоновый отказ чата',
  );
  return bad;
}

const MUTANTS = [
  {
    name: 'меню не удаляется',
    file: PORTAL,
    from: 'destroy: () => node.remove()',
    to: 'destroy: () => {}',
    expect: 'L1',
  },
  { name: 'LkMenu без действия', file: MENU, from: '  use:mountInIsland\n', to: '', expect: 'L1' },
  {
    name: 'сброс ленты по объекту беседы',
    file: FEED,
    from: '    void convId;',
    to: '    void conversation?.id;',
    expect: 'L2',
  },
  {
    name: 'convId — сам объект',
    file: FEED,
    from: '$derived(conversation?.id ?? null)',
    to: '$derived(conversation)',
    expect: 'L2',
  },
  {
    name: 'страница не отличима от нового (CR-06)',
    file: FEED,
    from: 'fromPage: pagingNewer,',
    to: 'fromPage: false,',
    expect: 'L3',
  },
  {
    name: 'признак страницы снят до эффекта (CR-06)',
    file: FEED,
    from: '      await loadNewer();\n',
    to: '      await loadNewer();\n      pagingNewer = false;\n',
    expect: 'L3',
  },
  {
    name: '«↓» не грузит конец (WR-03)',
    file: FEED,
    from: '      await jumpToLatest();',
    to: '      await loadNewer();',
    expect: 'L3',
  },
  {
    name: 'нет ResizeObserver (WR-09)',
    file: FEED,
    from: '    ro.observe(listEl);\n',
    to: '',
    expect: 'L3',
  },
  {
    name: 'якорь от старой прокрутки (WR-15)',
    file: FEED,
    from: 'scrollTop: listEl.scrollTop,\n          });',
    to: 'scrollTop: anchor.offset,\n          });',
    expect: 'L3',
  },
  {
    name: 'щелчок не повторяет открытие (WR-06)',
    file: SHELL,
    from: 'feedReady && !openFailed) return;',
    to: 'feedReady) return;',
    expect: 'L4',
  },
  {
    name: 'ресинк не повторяет открытие (WR-06)',
    file: SESSION,
    from: 'if (phase.failed) retry();',
    to: 'if (false) retry();',
    expect: 'L4',
  },
  {
    name: 'черновик открыт раньше сверки',
    file: SESSION,
    edits: [
      ['    await awaitReconcile(RECONCILE_WAIT_MS, id);\n', ''],
      [
        '    emit({ draftReady: true });',
        '    await awaitReconcile(RECONCILE_WAIT_MS, id);\n    emit({ draftReady: true });',
      ],
    ],
    expect: 'L7',
  },
  {
    name: 'ChatShell закрывает беседу сам',
    file: SHELL,
    from: 'else session.close();\n  }',
    to: 'else closeConversation();\n  }',
    expect: 'L7',
  },
  {
    name: 'меню пишет в стор панели (WR-07)',
    file: CMENU,
    from: '(await fetchMembers(conv.id)) ?? []',
    to: '(await loadMembers(conv.id)) ?? []',
    expect: 'L5',
  },
  {
    name: 'fetchMembers пишет в стор (WR-07)',
    file: MEMB,
    from: '  try {\n',
    to: '  chatMembers.conversationId = conversationId;\n  try {\n',
    expect: 'L5',
  },
  {
    name: 'панель без сверки беседы (WR-07)',
    file: PANEL,
    from: 'foreignMembers : own ? chatMembers.list : []',
    to: 'foreignMembers : chatMembers.list',
    expect: 'L5',
  },
  {
    name: 'выход не стирает копии',
    file: SIDEBAR,
    from: '      forgetLocalUser();\n',
    to: '',
    expect: 'L6',
  },
  {
    name: 'выход сотрудника не стирает копии',
    file: EMPL,
    from: '      forgetLocalUser();\n',
    to: '',
    expect: 'L6',
  },
  {
    name: 'тост на фоновый отказ (WR-10)',
    file: MAIN,
    from: '    if (isBackgroundChatCall(name)) return;\n',
    to: '',
    expect: 'L6',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
