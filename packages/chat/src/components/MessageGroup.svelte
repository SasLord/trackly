<script lang="ts">
  import { untrack } from 'svelte';
  import Icon from '@trackly/link-design/Icon.svelte';
  import { authorLabel } from '../policies/author';
  import { fullDateTitle, timeHHmm } from '../policies/dates';
  import { liveMessage } from '../policies/messageMenu';
  import { canPinIn, isPinned } from '../policies/pinPolicy';
  import { canReact, isMine } from '../policies/reactionPolicy';
  import { canReply } from '../policies/replyPolicy';
  import { startEdit } from '../stores/edit.svelte';
  import { openForward } from '../stores/forward.svelte';
  import { openInfo } from '../stores/messageInfo.svelte';
  import { hideMentionNotice, mentionNotices } from '../stores/mentionNotice.svelte';
  import { pinMessage, unpinMessage } from '../stores/pins.svelte';
  import { react } from '../stores/reactions.svelte';
  import { holdReactionSignal } from '../stores/typingSender';
  import { setReply } from '../stores/reply.svelte';
  import { getChatHost, type ForeignHandlers } from '../host';
  import { tableClipboard } from '../policies/tableCopy';
  import { copyRich, copyText as copyToClipboard } from '../render/copyText';
  import { showChatToast } from '../toast.svelte';
  import AvatarButton from './AvatarButton.svelte';
  import DeleteMessageModal from './DeleteMessageModal.svelte';
  import MessageContextMenu from './MessageContextMenu.svelte';
  import ReactionChips from './ReactionChips.svelte';
  import ReactionPopover from './ReactionPopover.svelte';
  import ReplyQuote from './ReplyQuote.svelte';
  import type { FeedGroup } from '../policies/feed';
  import { tickFor } from '../policies/infoPolicy';
  import type { TickConv } from '../policies/feed';
  import DocView from '../render/DocView.svelte';
  import type { ImMessage } from '../types';

  // Группа сообщений одного автора (UI-SPEC §7.1). Тело — документ (DocView, без innerHTML) либо
  // запасной текстовый узел с white-space: pre-wrap. Мета (время, ✓/✓✓) на каждом
  // сообщении; data-seq у всех сообщений, включая собственные: на нём держится прочтение (D-05).
  // «Ответить» (RTE-06, D-19): кнопка при наведении и пункт контекстного меню (правый клик,
  // Shift+F10, клавиша «Меню»). Ответ не предлагается в беседе только для чтения, у системных строк.
  let {
    group,
    conv,
    writable = true,
    foreign = false,
    foreignHandlers = {},
    foreignDisabled = false,
    canForward = true,
    deleteFilesNote = null,
  }: {
    group: FeedGroup;
    conv: TickConv & {
      myRole?: string | null;
      canPin?: boolean;
      pinnedMessage?: { id: number } | null;
    };
    writable?: boolean;
    /**
     * Чужая лента (Фаза 52, режим расследования): компонент не обращается к общим сторам чата и
     * getChatHost(); ответ, правка, пересылка, закреп и реакции отсутствуют, а не отключены.
     * Действия меню приходят только из foreignHandlers; нет обработчика: пункта нет.
     */
    foreign?: boolean;
    foreignHandlers?: ForeignHandlers;
    /** Чужая лента без связи: пункты меню, кроме «Копировать текст», неактивны. */
    foreignDisabled?: boolean;
    /** Есть ли пересылка у хоста: false убирает «Переслать» (Фаза 56, D-15). */
    canForward?: boolean;
    /** Что станет с файлами: строка подтверждения удаления, если у сообщения они есть. */
    deleteFilesNote?: string | null;
  } = $props();

  // Закреплять вправе участник диалога, Автор комнаты и администратор (D-16), в заявке — по сводке;
  // сервер проверяет сам.
  const canPin = $derived(
    foreign
      ? false
      : canPinIn({
          kind: conv.kind,
          myRole: conv.myRole,
          isAdmin: getChatHost().isAdmin?.() === true,
          readOnly: !writable,
          canPin: conv.canPin,
        }),
  );
  let deleting = $state<ImMessage | null>(null);

  // Меню и облачко держат id, а сообщение берут из группы: правка, реакции и удаление видны сразу,
  // у удалённого меню закрывается (C-WR-05).
  // `table` — порядковый номер таблицы сообщения, по которой щёлкнули, иначе null.
  let menu = $state<{
    x: number;
    y: number;
    id: number;
    el: HTMLElement;
    table: number | null;
  } | null>(null);
  const liveMenuMsg = $derived(menu ? liveMessage(group.messages, menu.id) : null);
  // Чужая лента: удалённое сообщение остаётся целью меню («Копировать текст», «История правок»).
  const foreignMenuMsg = $derived(
    menu ? (group.messages.find((x) => x.id === menu?.id) ?? null) : null,
  );
  const menuMsg = $derived(foreign ? foreignMenuMsg : liveMenuMsg);
  // Узел таблицы берётся из актуального документа: правка при открытом меню видна и здесь.
  const menuTable = $derived(menuMsg && menu ? tableAt(menuMsg, menu.table) : null);

  // Облачко реакций у кнопки «☺+» (D-13): то же облачко, что над контекстным меню.
  let reactPop = $state<{ id: number; btn: HTMLElement } | null>(null);
  const popMsg = $derived(reactPop ? liveMessage(group.messages, reactPop.id) : null);

  // Беседа стала только для чтения при открытом меню, облачке или подтверждении: они закрываются
  // (Фаза 56, UI-SPEC §7.2). В беседе, которая такой и была, меню работает.
  let wasWritable = untrack(() => writable);
  $effect(() => {
    const now = writable;
    untrack(() => {
      if (wasWritable && !now) {
        menu = null;
        reactPop = null;
        deleting = null;
      }
      wasWritable = now;
    });
  });

  // Реакции есть у живого отправленного текстового сообщения; в беседе только для чтения их нет (D-11).
  function reactable(m: ImMessage): boolean {
    if (foreign) return false;
    return canReact({
      readOnly: !writable,
      deleted: m.deleted === true,
      kind: m.kind,
      pending: false,
    });
  }

  // Реакция из облачка переключает: своя снимается, иначе ставится. Лимит три держит сервер (D-14).
  function reactTo(m: ImMessage, emoji: string): void {
    if (foreign || !reactable(m)) return;
    void react(m.conversationId, m.id, emoji, !isMine(m.reactions, emoji));
  }

  function closeReactPop(): void {
    const btn = reactPop?.btn;
    reactPop = null;
    if (btn && document.contains(btn)) btn.focus();
  }

  function replyable(m: ImMessage): boolean {
    return !foreign && writable && canReply({ kind: m.kind, deleted: m.deleted });
  }

  // Меню есть у любого живого пользовательского сообщения; в беседе только для чтения его
  // состав сужает политика (D-11).
  function menuable(m: ImMessage): boolean {
    if (foreign) return m.kind !== 'system' && m.kind !== 'deleted';
    return canReply({ kind: m.kind, deleted: m.deleted });
  }

  // Пометка «упоминание не получат» (G2): только под своим живым сообщением, не в чужой ленте.
  function absentNames(m: ImMessage): string[] | null {
    if (foreign || !m.isOwn || m.deleted) return null;
    if (mentionNotices.conversationId !== m.conversationId) return null;
    return mentionNotices.byMessage[m.id] ?? null;
  }

  // Кнопка исчезает вместе с пометкой: фокус остаётся на её сообщении.
  function hideNotice(btn: HTMLElement, id: number): void {
    if (foreign) return;
    btn.closest<HTMLElement>('.msg')?.focus({ preventScroll: true });
    void hideMentionNotice(id);
  }

  // Пометка в меню сообщения не участвует: у неё остаётся обычное меню браузера.
  function inNotice(e: Event): boolean {
    return (e.target as HTMLElement).closest('.absent') !== null;
  }

  function openAt(e: MouseEvent, m: ImMessage): void {
    if (inNotice(e) || !menuable(m)) return;
    e.preventDefault();
    const el = e.currentTarget as HTMLElement;
    // Таблицы в DOM сообщения идут в том же порядке, что узлы table в документе.
    const hit = (e.target as HTMLElement).closest('table');
    const at = hit ? Array.from(el.querySelectorAll('table')).indexOf(hit) : -1;
    menu = { x: e.clientX, y: e.clientY, id: m.id, el, table: at < 0 ? null : at };
  }

  function onMsgKey(e: KeyboardEvent, m: ImMessage): void {
    if (!((e.shiftKey && e.key === 'F10') || e.key === 'ContextMenu')) return;
    if (inNotice(e) || !menuable(m)) return;
    e.preventDefault();
    const el = e.currentTarget as HTMLElement;
    const r = el.getBoundingClientRect();
    menu = { x: r.left + 44, y: r.top + 8, id: m.id, el, table: null };
  }

  function closeMenu(): void {
    const el = menu?.el;
    menu = null;
    // Фокус возвращается на сообщение, с которого меню открыли.
    if (el && document.contains(el)) el.focus();
  }

  function reply(m: ImMessage): void {
    if (foreign) return;
    setReply(m.conversationId, m);
  }

  // «Копировать текст»: выделение внутри этого сообщения, иначе весь текст сообщения.
  async function copyText(m: ImMessage): Promise<void> {
    const sel = window.getSelection();
    const el = menu?.el;
    const picked =
      sel && !sel.isCollapsed && el && sel.anchorNode && el.contains(sel.anchorNode)
        ? sel.toString()
        : '';
    const ok = await copyToClipboard(
      picked !== '' ? picked : m.bodyText,
      el ?? document.querySelector<HTMLElement>('.lk-root'),
    );
    if (!ok) showChatToast('error', 'Не удалось скопировать текст');
  }

  // «Копировать таблицу» (D-18): HTML и текст с табуляциями той таблицы, по которой щёлкнули.
  async function copyTable(m: ImMessage): Promise<void> {
    const node = tableAt(m, menu?.table ?? null);
    if (!node) return;
    const ok = await copyRich(
      tableClipboard(node),
      menu?.el ?? document.querySelector<HTMLElement>('.lk-root'),
    );
    if (!ok) showChatToast('error', 'Не удалось скопировать таблицу');
  }

  // Обычная лента: действия через общие сторы. В чужой ленте набор пуст (запасной заслон).
  const storeMenuHandlers = $derived(
    foreign
      ? {}
      : {
          reply: (m: ImMessage) => reply(m),
          forward: (m: ImMessage) => openForward(m),
          info: (m: ImMessage) => void openInfo(m),
          copy: (m: ImMessage) => void copyText(m),
          copyTable: (m: ImMessage) => void copyTable(m),
          edit: (m: ImMessage) => void startEdit(m),
          delete: (m: ImMessage) => (deleting = m),
          pin: (m: ImMessage) => void pinMessage(m.conversationId, m.id),
          unpin: (m: ImMessage) => void unpinMessage(m.conversationId),
        },
  );

  // Чужая лента: только внедряемые обработчики; копирование локально (буфер обмена).
  const foreignMenuHandlers = $derived({
    copy: (m: ImMessage) => void copyText(m),
    copyTable: (m: ImMessage) => void copyTable(m),
    ...(foreignHandlers.info ? { info: (m: ImMessage) => foreignHandlers.info?.(m) } : {}),
    ...(foreignHandlers.history ? { history: (m: ImMessage) => foreignHandlers.history?.(m) } : {}),
    ...(foreignHandlers.delete ? { delete: (m: ImMessage) => foreignHandlers.delete?.(m) } : {}),
  });

  const menuHandlers = $derived(foreign ? foreignMenuHandlers : storeMenuHandlers);

  // Переключение чипа реакции (обычная лента); в чужой ленте чипы не нажимаются.
  function toggleReaction(m: ImMessage, emoji: string, present: boolean): void {
    if (foreign) return;
    void react(m.conversationId, m.id, emoji, present);
  }

  const name = $derived(authorLabel(group));
  // Документ сообщения; при ошибке разбора или чужом формате — прежний обычный текст.
  function parsedDoc(m: ImMessage): Record<string, unknown> | null {
    try {
      // Чужая лента: тело удалённого приходит в deletedBody (документ JSON), иначе в bodyJson.
      const v: unknown = JSON.parse(
        foreign && m.deleted && m.deletedBody ? m.deletedBody : m.bodyJson,
      );
      if (typeof v !== 'object' || v === null) return null;
      const d = (v as Record<string, unknown>)['doc'];
      return typeof d === 'object' && d !== null && (d as Record<string, unknown>)['type'] === 'doc'
        ? (d as Record<string, unknown>)
        : null;
    } catch {
      return null;
    }
  }

  /** `index`-я по счёту таблица документа сообщения; таблицы бывают только детьми `doc`. */
  function tableAt(m: ImMessage, index: number | null): unknown {
    const content = index === null ? null : parsedDoc(m)?.['content'];
    if (index === null || !Array.isArray(content)) return null;
    const tables = content.filter(
      (n: unknown) => (n as Record<string, unknown> | null)?.['type'] === 'table',
    );
    return tables[index] ?? null;
  }

  // «05.12.2026 14:40» (локальное время): подпись удалённого в чужой ленте.
  function deletedStamp(sec: number): string {
    const d = new Date(sec * 1000);
    const two = (n: number): string => String(n).padStart(2, '0');
    return `${two(d.getDate())}.${two(d.getMonth() + 1)}.${d.getFullYear()} ${timeHHmm(sec)}`;
  }

  const avatarId = $derived(group.authorUserId ?? group.firstId);
</script>

{#snippet meta(m: ImMessage, tick: ReturnType<typeof tickFor>)}
  <span class="meta">
    {#if m.editedAtUtc != null}<span class="edited" title="Изменено"
        ><Icon name="pencil" size={12} />изменено</span
      >{/if}
    <time
      datetime={new Date(m.createdAtUtc * 1000).toISOString()}
      title={fullDateTitle(m.createdAtUtc)}>{timeHHmm(m.createdAtUtc)}</time
    >
    {#if tick === 'sent'}<span class="tick" title="Отправлено"><Icon name="check" size={12} /></span
      >{:else if tick === 'read'}<span class="tick read" title="Прочитано"
        ><Icon name="check-double" size={14} /></span
      >{/if}
  </span>
{/snippet}

{#snippet live(
  m: ImMessage,
  doc: Record<string, unknown> | null,
  reacted: boolean,
  tick: ReturnType<typeof tickFor>,
)}
  {#if m.forwardedFrom}<div class="fwd">
      Переслано · автор: {m.forwardedFrom.authorName}
    </div>{/if}
  {#if m.replyTo}<ReplyQuote
      reply={m.replyTo}
      conversationId={m.conversationId}
      onJump={foreign ? foreignHandlers.jump : undefined}
      {foreign}
    />{/if}
  <div class="text">
    {#if doc}<span class="body doc"
        ><DocView
          node={doc}
          ctx={{
            attachments: m.attachments ?? [],
            messageId: m.id,
            conversationId: m.conversationId,
          }}
        /></span
      >{:else}<span class="body">{m.bodyText}</span>{/if}{#if !reacted}{@render meta(m, tick)}{/if}
  </div>
  {#if reacted}
    <!-- Реакции и время одной строкой: иначе над чипами остаётся пустая строка времени. -->
    <div class="foot">
      <ReactionChips
        reactions={m.reactions ?? []}
        interactive={reactable(m)}
        onToggle={(emoji, present) => toggleReaction(m, emoji, present)}
      />
      {@render meta(m, tick)}
    </div>
  {/if}
{/snippet}

<div class="group" class:own={group.isOwn} data-group={group.key}>
  {#each group.messages as m, i (m.id)}
    {@const tick = tickFor(m, conv)}
    {@const doc = parsedDoc(m)}
    {@const reacted = !m.deleted && (m.reactions?.length ?? 0) > 0}
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <div
      class="msg"
      class:reacted
      role="article"
      tabindex="-1"
      data-seq={m.seq}
      oncontextmenu={(e) => openAt(e, m)}
      onkeydown={(e) => onMsgKey(e, m)}
    >
      {#if reactable(m)}
        <button
          type="button"
          class="react-btn"
          title="Добавить реакцию"
          aria-label="Добавить реакцию"
          aria-haspopup="true"
          onclick={(e) => (reactPop = { id: m.id, btn: e.currentTarget as HTMLElement })}
          ><Icon name="smile" size={18} /><span class="plus" aria-hidden="true">+</span></button
        >
      {/if}
      {#if replyable(m)}
        <button
          type="button"
          class="reply-btn"
          title="Ответить"
          aria-label="Ответить"
          onclick={() => reply(m)}><Icon name="reply" size={18} /></button
        >
      {/if}
      <span class="av">
        {#if i === 0 && !group.continued && group.authorUserId !== null}
          <AvatarButton
            kind="person"
            {name}
            id={avatarId}
            size={32}
            presence={group.authorUserId != null}
            photo={group.authorUserId != null}
          />
        {/if}
      </span>
      <div class="main">
        {#if i === 0 && !group.continued && group.showAuthor}
          <div class="author" class:nobody={group.authorUserId === null}>{name}</div>
        {/if}
        {#if i === 0 && !group.continued && group.movedFromRequestId !== null}
          <div class="moved">
            <Icon name="merge" size={12} />из заявки №{group.movedFromRequestId}
          </div>
        {/if}
        {#if m.deleted}
          {#if foreign}
            <!-- Чужая лента (D-04): содержимое удалённого на подложке, без зачёркивания и прозрачности. -->
            <div class="del-label">
              <Icon name="trash" size={12} /><span class="del-w">Удалено</span><span
                >{` · ${deletedStamp(m.deletedAtUtc ?? m.createdAtUtc)}`}{m.deletedByAdmin
                  ? ' · удалил администратор'
                  : ''}</span
              >
            </div>
            <div class="del-box">{@render live(m, doc, reacted, tick)}</div>
          {:else}
            <div class="text">
              <span class="body deleted">Сообщение удалено</span><span class="meta">
                <time
                  datetime={new Date(m.createdAtUtc * 1000).toISOString()}
                  title={fullDateTitle(m.createdAtUtc)}>{timeHHmm(m.createdAtUtc)}</time
                >
              </span>
            </div>
          {/if}
        {:else}
          {@render live(m, doc, reacted, tick)}
        {/if}
        {#if absentNames(m)}
          <div class="absent">
            <span>Не в беседе, упоминание не получат: {absentNames(m)?.join(', ')}</span>
            <button
              type="button"
              class="absent-hide"
              aria-label="Скрыть пометку об упоминаниях"
              onclick={(e) => hideNotice(e.currentTarget, m.id)}>Скрыть</button
            >
          </div>
        {/if}
      </div>
    </div>
  {/each}
</div>

{#if menu && menuMsg}
  <MessageContextMenu
    x={menu.x}
    y={menu.y}
    message={menuMsg}
    readOnly={!writable}
    {canPin}
    pinned={isPinned(conv, menuMsg.id)}
    hasTable={menuTable !== null}
    {canForward}
    handlers={menuHandlers}
    {foreign}
    {foreignDisabled}
    onReact={foreign ? undefined : reactTo}
    onClose={closeMenu}
  />
{/if}

{#if reactPop && popMsg}
  <!-- Облачко от кнопки «☺+» - сигнал «выбирает стикер», пока оно на экране (D-15). -->
  <span hidden use:holdReactionSignal={popMsg.conversationId}></span>
  <ReactionPopover
    anchor={() => reactPop?.btn.getBoundingClientRect() ?? null}
    reactions={popMsg.reactions}
    onPick={(emoji) => {
      if (popMsg) reactTo(popMsg, emoji);
      closeReactPop();
    }}
    onClose={closeReactPop}
  />
{/if}

{#if deleting && !foreign}
  <DeleteMessageModal
    open={true}
    conversationId={deleting.conversationId}
    messageId={deleting.id}
    filesNote={(deleting.attachments ?? []).some((a) => a.deleted !== true)
      ? deleteFilesNote
      : null}
    onClose={() => (deleting = null)}
  />
{/if}

<style>
  .group {
    padding: 0 16px;
    margin-top: 12px;
  }

  .msg {
    position: relative;
    display: grid;
    grid-template-columns: 32px minmax(0, 1fr);
    column-gap: 12px;
    padding: 2px 8px;
    margin: 0 -8px;
    border-radius: var(--lk-radius-md);
  }

  .msg:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus);
  }

  /* Кнопка «Ответить» при наведении (D-19): сдвинута левее колонки времени, чтобы не перекрывать время предыдущего сообщения (G-8). */
  .reply-btn {
    position: absolute;
    top: -16px;
    right: 80px;
    z-index: 1;
    width: 32px;
    height: 32px;
    display: grid;
    place-items: center;
    padding: 0;
    border: 1px solid var(--lk-border);
    border-radius: var(--lk-radius-md);
    background: var(--lk-surface);
    color: var(--lk-text-2);
    box-shadow: var(--lk-shadow-1);
    cursor: pointer;
    opacity: 0;
    pointer-events: none;
  }

  /* «☺+» (D-13, расширение макета §7.9): слева от «Ответить», по тому же правилу наведения. */
  .react-btn {
    position: absolute;
    top: -16px;
    right: 120px;
    z-index: 1;
    width: 40px;
    height: 32px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 1px;
    padding: 0;
    border: 1px solid var(--lk-border);
    border-radius: var(--lk-radius-md);
    background: var(--lk-surface);
    color: var(--lk-text-2);
    box-shadow: var(--lk-shadow-1);
    cursor: pointer;
    opacity: 0;
    pointer-events: none;
  }

  .react-btn .plus {
    font-size: 12px;
    line-height: 1;
  }

  /* UAT 50: панель держится только наведением и фокусом С КЛАВИАТУРЫ. Прежний :focus-within
     оставлял её висеть после щелчка мышью: облачко реакций и меню возвращают фокус на кнопку
     или сообщение, и в WebView2 он остаётся там, пока пользователь не щёлкнет в другом месте. */
  .msg:hover .react-btn,
  .msg:focus-visible .react-btn,
  .msg:has(:focus-visible) .react-btn {
    opacity: 1;
    pointer-events: auto;
  }

  .react-btn:hover {
    background: var(--lk-sunken);
    color: var(--lk-text);
  }

  .react-btn:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus);
  }

  .msg:hover .reply-btn,
  .msg:focus-visible .reply-btn,
  .msg:has(:focus-visible) .reply-btn {
    opacity: 1;
    pointer-events: auto;
  }

  .reply-btn:hover {
    background: var(--lk-sunken);
    color: var(--lk-text);
  }

  .reply-btn:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus);
  }

  .msg:first-child {
    padding-top: 4px;
  }

  /* Отступ над текстом и под чипами на глаз одинаков: у строки текста сверху свой запас ~5px. */
  .msg.reacted {
    padding-top: 4px;
    padding-bottom: 8px;
  }

  .foot {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    margin-top: 4px;
  }

  .foot .meta {
    flex: none;
    float: none;
    margin-top: 0;
    margin-bottom: 4px;
  }

  /* Подсветка 2 с после перехода по цитате (ставит и снимает Feed). */
  .msg:global([data-hl]) {
    background: var(--lk-accent-soft);
  }

  .msg:hover {
    background: color-mix(in srgb, var(--lk-sunken) 55%, transparent);
  }

  .av {
    display: inline-flex;
    align-items: flex-start;
  }

  /* Текст на всю ширину строки: время у правого края строки, а не посреди ленты. */
  .main {
    min-width: 0;
  }

  .author {
    color: var(--lk-text);
    font-size: 14px;
    font-weight: 600;
  }

  .author.nobody {
    color: var(--lk-text-2);
  }

  /* «из заявки №N» (D-29): не ссылка. */
  .moved {
    display: flex;
    align-items: center;
    gap: 4px;
    color: var(--lk-text-2);
    font-size: 12px;
    font-weight: 600;
    line-height: 16px;
  }

  .fwd {
    color: var(--lk-text-2);
    font-size: var(--lk-fs-caption);
    font-weight: 600;
    overflow-wrap: anywhere;
  }

  .text {
    margin: 0;
    color: var(--lk-text);
    font-size: 14px;
    line-height: 20px;
    overflow-wrap: anywhere;
  }

  .body {
    white-space: pre-wrap;
  }

  .body.doc {
    display: block;
    white-space: normal;
  }

  /* Пометка об отсутствующих упомянутых (G2): не шире сообщения, длинный список переносится. */
  .absent {
    clear: both;
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 4px 8px;
    width: fit-content;
    max-width: 100%;
    margin-top: 4px;
    padding: 4px 8px;
    border-radius: var(--lk-radius-md);
    background: var(--lk-warning-soft);
    color: var(--lk-warning-text);
    font-size: 12px;
    line-height: 16px;
    overflow-wrap: anywhere;
  }

  .absent > span {
    min-width: 0;
  }

  .absent-hide {
    padding: 0;
    border: 0;
    background: transparent;
    color: inherit;
    font: inherit;
    font-weight: 600;
    text-decoration: underline;
    cursor: pointer;
  }

  .absent-hide:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus);
    border-radius: var(--lk-radius-sm);
  }

  /* Мета справа внизу: плавает у конца текста, последняя строка не наезжает на неё. */
  .meta {
    float: right;
    margin: 4px 0 0 12px;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    color: var(--lk-text-3);
    font-size: 12px;
    line-height: 16px;
    font-variant-numeric: tabular-nums;
  }

  .tick {
    display: inline-flex;
  }

  /* «Сообщение удалено» (UI-SPEC §7.6): курсив, вторичный цвет, без галочек и реакций. */
  .body.deleted {
    color: var(--lk-text-3);
    font-style: italic;
  }

  /* Удалённое в чужой ленте (D-04, §5.4): метка над содержимым и подложка; текст читается. */
  .del-label {
    display: flex;
    align-items: center;
    gap: 4px;
    margin-bottom: 4px;
    color: var(--lk-text-2);
    font-size: 12px;
    line-height: 16px;
  }

  .del-w {
    font-weight: 600;
  }

  .del-box {
    padding: 8px 12px;
    border-radius: var(--lk-radius-md);
    background: var(--lk-sunken);
  }

  .edited {
    display: inline-flex;
    align-items: center;
    gap: 2px;
  }

  .tick.read {
    color: var(--lk-accent-text);
  }

  /* Свои: черта слева на всю группу во всех направлениях. Подложки нет: наведение на ней
     выглядело вырезом (замечание с Windows 2026-12-18, пересмотр D-12). */
  .group.own {
    border-left: 2px solid var(--lk-own-bar);
    padding-left: 14px;
  }
</style>
