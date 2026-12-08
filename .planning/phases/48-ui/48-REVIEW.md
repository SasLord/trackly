---
phase: 48-ui
reviewed: 2026-12-08T15:10:00Z
depth: standard
files_reviewed: 92
files_reviewed_list:
  - crates/link-app/src/commands.rs
  - crates/link-app/src/main.rs
  - crates/link-app/src/runtime.rs
  - crates/link-app/src/tray.rs
  - crates/trackly-app/src/http/im.rs
  - crates/trackly-app/src/http/ws.rs
  - crates/trackly-app/src/services/im_hub.rs
  - crates/trackly-app/src/services/im_service.rs
  - crates/trackly-core/src/domain/im.rs
  - crates/trackly-infra/src/repos/im_ops.rs
  - crates/trackly-infra/src/repos/im_sqlite.rs
  - migrations/V065__im_client_state.sql
  - link-ui/src/App.svelte
  - link-ui/src/components/AboutModal.svelte
  - link-ui/src/components/AccountMenu.svelte
  - link-ui/src/components/LoginScreen.svelte
  - link-ui/src/lib/linkApi.ts
  - link-ui/src/lib/linkInfo.ts
  - link-ui/src/lib/linkPrefs.ts
  - packages/chat/src/components/AddMembersModal.svelte
  - packages/chat/src/components/ChatShell.svelte
  - packages/chat/src/components/ChatToastHost.svelte
  - packages/chat/src/components/Composer.svelte
  - packages/chat/src/components/ConversationHeader.svelte
  - packages/chat/src/components/ConversationList.svelte
  - packages/chat/src/components/ConversationMenu.svelte
  - packages/chat/src/components/ConversationRow.svelte
  - packages/chat/src/components/DayDivider.svelte
  - packages/chat/src/components/Feed.svelte
  - packages/chat/src/components/JumpButtons.svelte
  - packages/chat/src/components/MembersPanel.svelte
  - packages/chat/src/components/MessageGroup.svelte
  - packages/chat/src/components/NewChatModal.svelte
  - packages/chat/src/components/NewDivider.svelte
  - packages/chat/src/components/PendingMessage.svelte
  - packages/chat/src/components/PeoplePicker.svelte
  - packages/chat/src/components/ReadOnlyBar.svelte
  - packages/chat/src/components/SearchBar.svelte
  - packages/chat/src/components/SidebarPanel.svelte
  - packages/chat/src/components/SystemRow.svelte
  - packages/chat/src/host.ts
  - packages/chat/src/policies/composerKeys.ts
  - packages/chat/src/policies/conversationMenu.ts
  - packages/chat/src/policies/dates.ts
  - packages/chat/src/policies/draftMerge.ts
  - packages/chat/src/policies/feed.ts
  - packages/chat/src/policies/memberActions.ts
  - packages/chat/src/policies/merge.ts
  - packages/chat/src/policies/newChat.ts
  - packages/chat/src/policies/preview.ts
  - packages/chat/src/policies/readDecision.ts
  - packages/chat/src/policies/roomTitle.ts
  - packages/chat/src/policies/scroll.ts
  - packages/chat/src/policies/search.ts
  - packages/chat/src/policies/sendPolicy.ts
  - packages/chat/src/readObserver.ts
  - packages/chat/src/storage.ts
  - packages/chat/src/stores/conversations.svelte.ts
  - packages/chat/src/stores/drafts.svelte.ts
  - packages/chat/src/stores/membership.svelte.ts
  - packages/chat/src/stores/messages.svelte.ts
  - packages/chat/src/stores/pending.svelte.ts
  - packages/chat/src/stores/peopleSearch.svelte.ts
  - packages/chat/src/stores/readTracker.svelte.ts
  - packages/chat/src/stores/realtime.svelte.ts
  - packages/chat/src/toast.svelte.ts
  - packages/chat/src/types.ts
  - packages/link-design/src/Avatar.svelte
  - packages/link-design/src/Icon.svelte
  - packages/link-design/src/LkButton.svelte
  - packages/link-design/src/LkCallout.svelte
  - packages/link-design/src/LkConfirm.svelte
  - packages/link-design/src/LkInput.svelte
  - packages/link-design/src/LkMenu.svelte
  - packages/link-design/src/LkModal.svelte
  - packages/link-design/src/LkRoot.svelte
  - packages/link-design/src/LkSpinner.svelte
  - packages/link-design/src/LkToast.svelte
  - packages/link-design/src/avatar.ts
  - packages/link-design/src/islandAttrs.ts
  - packages/link-design/src/prefs.ts
  - ui/src/features/chat/ChatScreen.svelte
  - ui/src/features/chat/chatBadge.svelte.ts
  - ui/src/features/chat/chatHost.ts
  - ui/src/features/layout/EmployeeLayout.svelte
  - ui/src/features/layout/Layout.svelte
  - ui/src/features/layout/Sidebar.svelte
  - ui/src/features/layout/sidebar-config.ts
  - ui/src/main.ts
  - ui/src/routes.ts
  - ui/scripts/check-chat-drafts.mjs
  - ui/scripts/check-chat-messages.mjs
findings:
  critical: 6
  warning: 17
  info: 7
  total: 30
status: issues_found
---

# Фаза 48: отчёт код-ревью

**Проверено:** 2026-12-08
**Глубина:** standard
**База:** `00a4243a^..HEAD`
**Статус:** issues_found

## Narrative Findings (AI reviewer)

## Summary

Серверная часть в порядке. Все `im_*` проверяют активность вызывающего и членство; окно исключённого режется в SQL; сигналы без тела идут только участникам; курсор прочтения монотонный; `clientMsgId` дедуплицируется в транзакции; V065 аддитивна и ставит `PRAGMA user_version = 65`. Утечек и обходов авторизации на сервере не найдено. XSS нет: тексты рисуются текстовыми узлами, `{@html}` в просмотренных компонентах не используется.

Дефекты сосредоточены в клиентских сторах и ленте: дыра в курсоре синхронизации, потеря черновика, отправка под чужой сессией, неживой бейдж и две ошибки прочтения.

Ничего не запускалось, выводы получены чтением кода. Часть файлов скоупа просмотрена только по диффу или не читалась: стили, токены, иконки, `dto/im.rs`, служебные экраны Link кроме `LoginScreen`, тесты. Из гейтов прочитаны фрагменты двух указанных в списке и поиск по остальным.

## Critical Issues

### CR-01: ответ im_send сдвигает курсор im_sync, чужие сообщения навсегда выпадают из ленты

**Классификация:** BLOCKER
**File:** `packages/chat/src/stores/messages.svelte.ts:201, 248-251`
**Issue:** курсор `im_sync` равен `maxRev(chatMessages.items)`, а `ingestLocal` вливает собственное сообщение с большим rev, не проверяя пропуск перед ним.
**Сценарий:** последнее сообщение в ленте N. WebSocket оборван или переподключается (backoff до 30 с), HTTP работает. Собеседник пишет N+1..N+5, пользователь отправляет своё и получает N+6. `ingestLocal` кладёт N+6. После ресинка `syncOpen` шлёт `rev = N+6`, сервер отвечает пусто. Сообщений N+1..N+5 в ленте нет до переоткрытия беседы, а `im_mark_read(N+6)` помечает их прочитанными. Без обрыва то же даёт гонка кадра `im_changed(N+1)` с ответом `im_send(N+2)`.
**Fix:** держать отдельный `syncedRev`, который двигают только `im_history` и `im_sync`:
```ts
let syncedRev = 0; // = maxRev(page.messages) в openConversation; = maxRev(msgs) после im_sync
cursors: [{ conversationId: id, rev: syncedRev }]
// ingestLocal syncedRev не трогает
```
Гейт: окно до N, `ingestLocal(N+2)`, затем `syncOpen` обязан запросить `rev = N`.

### CR-02: бейдж «Чат» не обновляется вне экрана чата

**Классификация:** BLOCKER
**File:** `ui/src/features/chat/chatBadge.svelte.ts:15-27`; `packages/chat/src/stores/conversations.svelte.ts:147-151`
**Issue:** `startChatBadge` вызывает `startChatRealtime()` и один раз `loadConversations()`. Обработчики кадров и ресинка (`handleFrame`, `loadConversations`) подписывает только `startChatConversations`, а её зовёт лишь `ChatShell`. На других экранах `frameHandlers` пуст.
**Сценарий:** сотрудник сидит в «Заявках», ему пишут: число у пункта «Чат» не меняется до перезагрузки или захода в чат. Прочтение в другом месте тоже не гасит бейдж. Нарушены CHT-07 и D-07.
**Fix:** использовать `startChatConversations` (refcount уже есть):
```ts
let stop: (() => void) | null = null;
// start: stop = startChatConversations();
// stop:  stop?.(); stop = null;
```
Гейт `check-chat-section` [S6] проверяет в файле бейджа только текст `reconcileAll(`; нужен поведенческий случай «кадр im_changed без ChatShell вызывает im_list».

### CR-03: доставка сообщения стирает новый черновик закрытой беседы

**Классификация:** BLOCKER
**File:** `packages/chat/src/stores/drafts.svelte.ts:299-314`
**Issue:** `clearAfterSend` безусловно удаляет таймер, `latest` и локальную копию. Набранное после отправки переутверждается, только если беседа открыта (`conv === chatDrafts.conversationId`).
**Сценарий:** нет связи. В беседе А отправлено сообщение («Отправляется…»), затем набран новый текст: он лежит только локальной копией, put не прошёл. Пользователь переходит в беседу Б. Связь вернулась, сообщение А ушло, `clearAfterSend(A)` удаляет единственную копию. Текст потерян. При живой связи то же происходит, если put нового текста опередил `im_send` (сервер стёр черновик в транзакции) или переход в Б сделан до истечения 500 мс.
**Fix:** удалять только то, что старше момента отправки, остальное переутверждать:
```ts
export function clearAfterSend(conv: number, sentStamp: number): void {
  const cur = latest.get(conv) ?? local.get(conv);
  const newer = cur && cur.stamp > sentStamp ? ('text' in cur ? cur.text : cur.body) : '';
  // ...прежняя очистка...
  const typed = conv === chatDrafts.conversationId ? chatDrafts.editorValue : newer;
  if (typed !== '') schedule(conv, typed);
}
```
`sentStamp` возвращает `beginSend`. Гейт T4 проверяет только открытую беседу.

### CR-04: повторы отправки переживают выход, сообщение уходит от имени следующего пользователя

**Классификация:** BLOCKER
**File:** `packages/chat/src/stores/pending.svelte.ts:155-169, 184-188`
**Issue:** сброс при смене пользователя увеличивает `session`, но цикл `sendWithRetry` (до 63 с) продолжает вызывать `im_send`: сессия проверяется только ПОСЛЕ результата. Элементы очереди захватывают `sess` при старте `deliver`, то есть уже новую сессию. Автора сервер берёт из cookie.
**Сценарий:** общий компьютер, сервер недоступен. Иванов И.И. отправляет сообщение Петрову П.П. и выходит: `Sidebar.logout` сбрасывает пользователя даже при ошибке запроса. Сервер поднимается, Петров входит в той же вкладке в пределах минуты. Очередной повтор уходит с cookie Петрова, он участник этого диалога, и текст Иванова появляется как сообщение Петрова.
**Fix:** захватывать сессию при постановке и проверять перед каждой попыткой:
```ts
function enqueue(item, ready) {
  const sess = session;
  // prev.then(() => (sess === session ? deliver(item, sess, ready) : undefined))
}
// в deliver:
() => {
  if (sess !== session) throw { code: 'SESSION_CHANGED', message: '' }; // не повторяемая
  return host.call('im_send', …);
}
```
Ту же проверку добавить в `queue`/`doPut` черновиков: `sess` там берётся при старте работы, а не при постановке.

### CR-05: сообщение выше области ленты никогда не становится прочитанным

**Классификация:** BLOCKER
**File:** `packages/chat/src/policies/readDecision.ts:5-19`; `packages/chat/src/readObserver.ts:12-35`
**Issue:** условие «видно не меньше 60% сообщения» недостижимо, если сообщение выше `clientHeight / 0.6`.
**Сценарий:** область ленты 500 px, последнее сообщение — вставленный журнал на 50 строк (около 1000 px). Доля не превысит 0.5, `im_mark_read` не уйдёт. Счётчик горит, у отправителя в диалоге нет ✓✓, сколько ни прокручивай; снимает это только следующее сообщение ниже. Лимит текста 20000 знаков, так что случай рядовой.
**Fix:** засчитывать и заполнение области просмотра:
```ts
const rootH = e.rootBounds?.height ?? root.clientHeight;
const fill = rootH > 0 ? e.intersectionRect.height / rootH : 0;
const ratio = Math.max(e.intersectionRatio, fill);
```
Порогов `[0, .3, .6, 1]` для высоких элементов мало: нужна частая сетка (шаг 0.05) или признак «нижний край элемента был виден».

### CR-06: дочитывание вниз перепрыгивает в конец и помечает непрочитанное прочитанным

**Классификация:** BLOCKER
**File:** `packages/chat/src/components/Feed.svelte:198-223`
**Issue:** эффект хвоста не отличает живое сообщение от подгруженной страницы. `pageNewer` запускается именно при `nearBottom = true`; на последней странице `hasNewer` становится false, и выполняется `scrollToBottom()`. Кроме того, `ownTail` прокручивает вниз на любой странице, где есть своё сообщение (например, отправленное из другого места).
**Сценарий:** 45 непрочитанных. Окно вокруг первого содержит около 25 новых; пользователь дочитывает их, грузятся оставшиеся 20, лента прыгает в самый низ. Через 300 мс курсор встаёт на последнее сообщение, 20 непрочитанных считаются прочитанными. Противоречит D-05 («длинная пачка дочитывается по мере прокрутки»).
**Fix:** отмечать подгрузку страницы и в эффекте не прокручивать:
```ts
const fromPage = paging; // paging держать true до await tick() после loadNewer
if (sentNow || (!fromPage && (ownTail || (grew > 0 && nearBottom && !chatMessages.hasNewer))))
```

## Warnings

### WR-01: syncOpen теряет сигнал, пришедший во время запроса

**Классификация:** WARNING
**File:** `packages/chat/src/stores/messages.svelte.ts:213`
**Issue:** для комнаты без новых сообщений сервер беседу в ответ не включает, и `if (!entry) return` выходит из цикла, не проверив `syncDirty` и не сняв `error`.
**Сценарий:** своё сообщение в комнате уже влито, кадр `im_changed` вызывает `syncOpen`, ответ пуст. Пока он в пути, пришёл кадр о чужом ответе (`syncDirty = true`): выход, чужое сообщение не появляется до следующего события.
**Fix:** `if (!entry) { chatMessages.error = false; continue; }` (в `do…while` это переходит к проверке `syncDirty`); так же поступить с ветками `error`.

### WR-02: reload из im_sync выбрасывает пользователя из окна непрочитанного

**Классификация:** WARNING
**File:** `packages/chat/src/stores/messages.svelte.ts:200-232`
**Issue:** при `reload: true` окно заменяется последней страницей, даже если `hasNewer = true`. Во время первой загрузки (`items = []`) курсор равен 0, что даёт то же самое.
**Сценарий:** 300 непрочитанных, пользователь читает с первого. Приходит новое сообщение или ресинк: отставание больше 200, лента прыгает на последние 50, и `readTracker` помечает остальное прочитанным. Второй путь: кадр приходит между стартом и ответом `im_history`.
**Fix:** при `hasNewer` обновлять только сводку, игнорируя и `reload`; при `loading` откладывать sync до конца загрузки.

### WR-03: при незагруженном хвосте своё сообщение исчезает, а «↓» ведёт не в конец

**Классификация:** WARNING
**File:** `packages/chat/src/stores/messages.svelte.ts:248-249`; `packages/chat/src/components/Feed.svelte:159-163`
**Issue:** при `hasNewer` `ingestLocal` отбрасывает сообщение, а элемент pending удаляется. `jumpDown` грузит лишь одну страницу.
**Сценарий:** 200 непрочитанных, пользователь открыл беседу и сразу ответил. Строка «Отправляется…» пропала, сообщения в ленте нет; он отправляет повторно, у собеседника дубль. Кнопка «К последним сообщениям» доводит до конца за несколько нажатий.
**Fix:** функция `jumpToLatest()` (загрузка последней страницы `im_history` без указателя, замена окна, `hasNewer = false`); вызывать из `jumpDown` и при отправке с `hasNewer`.

### WR-04: отметка прочтения не повторяется после ошибки и теряется при быстром уходе

**Классификация:** WARNING
**File:** `packages/chat/src/policies/readDecision.ts:57-70`; `packages/chat/src/stores/readTracker.svelte.ts:48-51, 114-129`
**Issue:** комментарий обещает повтор на следующем `mark()`, но `evaluate` зовёт `mark` только при росте `maxVisibleSeq`. `cancel()` отменяет накопленное без отправки.
**Сценарий:** (а) сеть моргнула на `im_mark_read`: беседа остаётся непрочитанной и после восстановления. (б) Пользователь прочёл сообщение и через 0,6 с (удержание 300 мс + окно 500 мс) ушёл в другую беседу: счётчик не погас.
**Fix:** в catch взводить таймер с задержкой и повторять по ресинку; `stopTracking` должен отправлять накопленное (flush), а сброс пользователя — отменять.

### WR-05: текст отправляемого сообщения возвращается в поле при переключении бесед

**Классификация:** WARNING
**File:** `packages/chat/src/stores/drafts.svelte.ts:174-190, 281-292`
**Issue:** `beginSend` не убирает `serverDrafts[conv]`; запись снимает только `clearAfterSend` после успеха.
**Сценарий:** набран текст, прошла пауза больше 500 мс (черновик на сервере), Enter при пропавшей связи. Переход в другую беседу и обратно: `openDraft` подставляет тот же текст рядом с «Отправляется…». Enter даёт дубль. Без Enter `clearAfterSend` сохранит отправленный текст как новый черновик.
**Fix:** в `beginSend` удалять `serverDrafts[conv]` и `putBody`; в `openDraft` не подставлять серверный текст, совпадающий с pending этой беседы.

### WR-06: после неудачного открытия и ресинка нет поля ввода

**Классификация:** WARNING
**File:** `packages/chat/src/components/ChatShell.svelte:91-121`
**Issue:** при `ok = false` не вызваны `startTracking` и `openDraft`, но подписки живы: ресинк через `syncOpen` (курсор 0) наполнит ленту и снимет `error`. Кнопка «Повторить» исчезнет, а `onopen` выйдет по `c.id === selectedId && feedReady`.
**Сценарий:** беседа открыта в момент обрыва, связь вернулась: сообщения видны, поля ввода нет, прочтение не отмечается, щелчок по той же строке ничего не делает. Помогает только уход в другую беседу.
**Fix:** хранить `openFailed`; при нём `onopen` и ресинк вызывают `select(id)` заново.

### WR-07: панель «Участники» показывает состав другой комнаты

**Классификация:** WARNING
**File:** `packages/chat/src/components/ConversationMenu.svelte:67-71`; `packages/chat/src/components/MembersPanel.svelte:44-45, 195`
**Issue:** `askLeave` грузит участников в общий `chatMembers`, а панель не сверяет `chatMembers.conversationId` со своей беседой.
**Сценарий:** открыта панель комнаты А, правый клик по комнате Б, «Покинуть комнату», «Отмена». В панели А теперь участники Б. «Исключить из комнаты» отправит `im_member_remove` с беседой А: человек, состоящий в обеих, будет исключён из А по чужому списку.
**Fix:** `askLeave` получает список отдельным запросом без записи в стор; панель рисует список только при совпадении `conversationId`.

### WR-08: любая ошибка синхронизации показана как сбой истории, «Повторить» не работает

**Классификация:** WARNING
**File:** `packages/chat/src/stores/messages.svelte.ts:233-236`; `packages/chat/src/components/Feed.svelte:111-113`
**Issue:** `syncOpen`, `loadNewer` и `loadOlder` пишут в один флаг `error`. Баннер всегда «Не удалось загрузить более ранние сообщения», его кнопка зовёт `pageOlder`, которая при `hasOlder = false` сразу выходит.
**Сценарий:** короткая комната, сбой `im_sync`. Баннер висит, кнопка молчит; после восстановления ответ без `entry` (WR-01) флаг не снимает.
**Fix:** раздельные `olderError` / `syncError`; `syncError` тихий (D-09) и повторяется по ресинку.

### WR-09: лента не держится у низа при изменении высоты области

**Классификация:** WARNING
**File:** `packages/chat/src/components/Feed.svelte`; `packages/chat/src/components/ChatShell.svelte:103-110`
**Issue:** поле ввода появляется позже ленты (после сверки, до 3 с, и черновика) и растёт до 40% высоты. `.feed` при этом сжимается, а `scrollTop` не корректируется: `ResizeObserver` нет.
**Сценарий:** первое открытие после загрузки страницы: лента прокручена вниз, затем появляется поле (около 70 px) и закрывает последнее сообщение; оно может не набрать 60% видимости и остаться непрочитанным. То же при наборе многострочного текста.
**Fix:** `ResizeObserver` на `listEl`: при `nearBottom` вызвать `scrollToBottom()`, иначе `measure()`.

### WR-10: у исключённого каждый набор текста даёт тост «Недостаточно прав»

**Классификация:** WARNING
**File:** `packages/chat/src/stores/drafts.svelte.ts:201-222, 255-273`; `ui/src/main.ts:19-21`
**Issue:** `doPut` глотает любые ошибки и оставляет локальную копию, но глобальный хук `onForbidden` успевает показать тост.
**Сценарий:** участника исключили, сигнала ему нет (D-05), поле ввода на месте. Каждая пауза в наборе: `im_draft_put` -> 403 -> тост. Локальная копия не снимается, поэтому тост повторяется при каждом входе в чат и ресинке.
**Fix:** на 403/404 (`isGoneOrForbidden`) удалять копию, прекращать put по беседе и вызывать `loadConversations()`; для фоновых вызовов чата не поднимать `onForbidden`.

### WR-11: отставание часов ПК уничтожает офлайн-черновик

**Классификация:** WARNING
**File:** `packages/chat/src/stores/drafts.svelte.ts:265-268`; `packages/chat/src/policies/draftMerge.ts` (`pickInitial`)
**Issue:** сравниваются метки разных часов: `srv.ts` серверные, `e.ts` клиентские. Серверная метка к тому же может опережать время (`MAX(now, old + 1)`).
**Сценарий:** часы ПК отстают на 2 минуты. Черновик сохранён на сервере, через минуту связь пропала, текст дописан и беседа закрыта. При возврате связи `srv.ts > e.ts`, копия удаляется без отправки.
**Fix:** хранить в копии серверную метку базовой версии (`baseTs`); копия устарела, только если серверная `updatedAtUtc` стала больше `baseTs`.

### WR-12: отзыв сессии (401) стирает неотправленное и черновик

**Классификация:** WARNING
**File:** `packages/chat/src/stores/pending.svelte.ts:170-173`; `packages/chat/src/stores/drafts.svelte.ts:72-75`
**Issue:** 401 ставит `authStore.user = null`, `App.svelte` вызывает `resetUserScoped`, и `purgeRememberedUser` удаляет оба ключа. Принудительный отзыв неотличим от выхода по кнопке, хотя D-03 велит стирать копии при выходе.
**Сценарий:** сообщение «Отправляется…», администратор сменил пользователю пароль (сессии отозваны). Повтор получает 401; после входа под тем же именем текста нет ни в ленте, ни в черновике.
**Fix:** стирать ключи при явном выходе и при входе ДРУГОГО пользователя; при 401 сбрасывать только память.

### WR-13: вторая вкладка превращает чужую отправку в черновик

**Классификация:** WARNING
**File:** `packages/chat/src/stores/pending.svelte.ts:294-313`; `packages/chat/src/stores/drafts.svelte.ts:83-93`
**Issue:** ключ pending общий на все вкладки, а «живыми» считаются только элементы своей. `persistLocal` так же перезаписывает общий ключ черновиков картой одной вкладки.
**Сценарий:** во вкладке 1 сообщение повторяется или «Не отправлено». Открыта вкладка 2: `reconcileAll` не находит его в истории, кладёт текст в черновик и удаляет запись. Вкладка 1 доставляет сообщение, во вкладке 2 текст стоит в поле: отправка даёт дубль.
**Fix:** добавить в запись `tabId` (sessionStorage) и пропускать записи живых вкладок (Web Locks или heartbeat); черновики хранить по ключу на беседу.

### WR-14: скрытая закреплённая комната навсегда занимает место закрепления

**Классификация:** WARNING
**File:** `crates/trackly-infra/src/repos/im_ops.rs:682` (`hide_on`); `crates/trackly-app/src/services/im_service.rs:923-963`
**Issue:** `im_hide` не удаляет строку `im_pins`, а `pin_count_on` считает все закрепления.
**Сценарий:** закрепить комнату, выйти, «Убрать из списка». Открепить её больше негде. После десяти таких комнат (`PINS_MAX`) любое закрепление отклоняется при пустом блоке закреплённых.
**Fix:** в транзакции `hide` вызвать `repo.unpin_on(&tx, user_id, conversation_id)`.

### WR-15: подгрузка вверх возвращает прокрутку к устаревшей позиции

**Классификация:** WARNING
**File:** `packages/chat/src/components/Feed.svelte:111-130`
**Issue:** `prevScrollTop` и `prevScrollHeight` снимаются до `await loadOlder()`.
**Сценарий:** пользователь крутит колесо, за время запроса проходит ещё 300 px, по ответу лента отскакивает назад. Если за это время пришло сообщение снизу, прирост высоты ошибочно прибавится к позиции.
**Fix:** якориться за элемент: запомнить первый видимый `[data-seq]` и после `tick()` скорректировать по разнице его `top`, учитывая текущий `scrollTop`.

### WR-16: устаревший im_list закрывает только что открытый диалог

**Классификация:** WARNING
**File:** `packages/chat/src/stores/conversations.svelte.ts:72-110`; `packages/chat/src/components/ChatShell.svelte` (эффект «беседа исчезла из списка»)
**Issue:** `upsertConversation` не увеличивает `token`, поэтому `im_list`, начатый раньше, затирает новую запись, а эффект закрывает беседу.
**Сценарий:** сигнал запустил `im_list`; в это время нажато «Начать диалог». Диалог открылся, пришёл старый список без него: экран сбрасывается на «Выберите беседу».
**Fix:** при вставке новой беседы `token += 1` и `scheduleRefresh()`.

### WR-17: ключ разделителя дня повторяется при переводе часов сервера

**Классификация:** WARNING
**File:** `packages/chat/src/policies/feed.ts` (`buildFeed`, `key: day:…`)
**Issue:** ключ зависит только от даты, а порядок идёт по seq: немонотонное время даёт два элемента с одним ключом в `{#each}`.
**Сценарий:** часы сервера на час ушли на сутки вперёд, потом исправлены. В ленте 8-е, 9-е, снова 8-е: `each_key_duplicate` (ошибка в dev, некорректная сверка узлов в сборке) при каждом открытии беседы.
**Fix:** `key: \`day:${dayKey(m.createdAtUtc)}:${m.id}\``.

## Info

### IN-01: переполнение при крайнем beforeSeq/aroundSeq

**File:** `crates/trackly-infra/src/repos/im_sqlite.rs:1033`
**Issue:** `first - 1` при `beforeSeq = i64::MIN`: паника в debug (500), неверный `hasOlder` в release.
**Fix:** `first.saturating_sub(1)`.

### IN-02: вышедший без left_seq трактуется как действующий

**File:** `crates/trackly-app/src/services/im_service.rs:1253-1264` (тот же приём в `sync`)
**Issue:** при `left_at_utc` без `left_seq` окно становится живым. Инвариант «ставятся вместе» держится кодом записи, по коду фазы недостижимо, но отказ открытый.
**Fix:** `left_at_utc.is_some()` без `left_seq` -> Forbidden или пустое окно.

### IN-03: вышедшему добровольно пишут «Вас исключили»

**File:** `packages/chat/src/components/ReadOnlyBar.svelte:8`
**Issue:** причина `left` одна на выход и исключение. Текст утверждён только для исключения (UI-SPEC §7.12).
**Fix:** согласовать с пользователем нейтральный текст или различать причины на сервере.

### IN-04: «Добавить участников» может открыться пустым; очищается поиск сайдбара

**File:** `packages/chat/src/components/PeoplePicker.svelte:39`; `packages/chat/src/components/AddMembersModal.svelte`
**Issue:** 20 записей берутся до исключения участников: если первые 20 по списку уже в комнате, видно «Сотрудник не найден». Закрытие окна чистит общий `chatPeople` без `requery`.
**Fix:** передавать `excludeUserIds` на сервер или увеличить лимит; вызывать `requery` и здесь.

### IN-05: состав в открытой панели не обновляется по сигналам

**File:** `packages/chat/src/components/MembersPanel.svelte`
**Issue:** `loadMembers` вызывается при открытии и после своих действий; изменения из другого места не видны.
**Fix:** перечитывать по `im_changed` этой беседы.

### IN-06: обновление списка — хвостовой дебаунс без предела

**File:** `packages/chat/src/stores/conversations.svelte.ts:90-96`
**Issue:** сигналы чаще 500 мс откладывают `im_list` бесконечно.
**Fix:** максимальное ожидание 2 с.

### IN-07: слепые зоны гейтов

**File:** `ui/scripts/check-chat-section.mjs:158`, `ui/scripts/check-chat-drafts.mjs:175-235`, `ui/scripts/check-chat-messages.mjs:351-356`
**Issue:** [S6] проверяет в бейдже наличие текста `reconcileAll(`, а не подписку (CR-02). T4 моделирует отправку только с открытой беседой (CR-03). [S9] проверяет слияние по `clientMsgId`, но не курсор после `ingestLocal` (CR-01). [S5] закрепляет замену окна при reload, случай `hasNewer = true` не проверен (WR-02).
**Fix:** добавить названные случаи вместе с исправлениями и проверить их мутацией.

---

_Reviewed: 2026-12-08_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: standard_
