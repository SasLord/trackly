<script lang="ts">
  import LkMenu from '@trackly/link-design/LkMenu.svelte';
  import { messageMenuItems, type MessageMenuId } from '../policies/messageMenu';
  import { canReact } from '../policies/reactionPolicy';
  import { holdReactionSignal } from '../stores/typingSender';
  import type { ImMessage } from '../types';
  import ReactionPopover from './ReactionPopover.svelte';

  // Контекстное меню сообщения (UI-SPEC §7.9, D-19, MOP-04). Состав и порядок пунктов даёт
  // политика messageMenuItems; здесь рисуются только пункты, для которых передан обработчик
  // в handlers. Остальные подключают следующие планы Фазы 50 (правка, закреп, пересылка,
  // информация). Над меню встаёт облачко реакций (MOP-03, D-12), если в беседе можно реагировать
  // (D-11). Каркас — LkMenu: позиция у точки клика с переворотом у краёв окна,
  // Esc, клик вне, фокус на первом пункте и возврат на сообщение, role="menu".
  let {
    x,
    y,
    message,
    readOnly,
    canPin,
    pinned,
    hasTable = false,
    canForward = true,
    handlers,
    foreign = false,
    foreignDisabled = false,
    onReact,
    onClose,
  }: {
    x: number;
    y: number;
    message: ImMessage;
    readOnly: boolean;
    canPin: boolean;
    pinned: boolean;
    /** Меню открыто по таблице: есть пункт «Копировать таблицу». */
    hasTable?: boolean;
    /** Есть ли пересылка у хоста: false убирает «Переслать». */
    canForward?: boolean;
    handlers: Partial<Record<MessageMenuId, (m: ImMessage) => void>>;
    /** Чужая лента (Фаза 52): состав меню §5.5, облачка реакций нет. */
    foreign?: boolean;
    /** Чужая лента без связи: всё, кроме копирования текста и таблицы, неактивно. */
    foreignDisabled?: boolean;
    /** Поставить реакцию из облачка (present=true). */
    onReact?: (m: ImMessage, emoji: string) => void;
    onClose: () => void;
  } = $props();

  const items = $derived(
    messageMenuItems({
      isOwn: message.isOwn,
      kind: message.kind,
      deleted: message.deleted === true,
      pending: false,
      readOnly,
      canPin,
      pinned,
      hasText: message.bodyText.trim() !== '',
      forwarded: message.forwardedFrom != null,
      bodyJson: message.bodyJson,
      foreign,
      edited: message.editedAtUtc != null,
      hasTable,
      canForward,
      authorless: message.authorUserId === null,
    })
      .filter((i) => handlers[i.id] !== undefined)
      .map((i) => ({
        ...i,
        disabled: foreign && foreignDisabled && i.id !== 'copy' && i.id !== 'copyTable',
      })),
  );

  const reactable = $derived(
    !foreign &&
      onReact !== undefined &&
      canReact({
        readOnly,
        deleted: message.deleted === true,
        kind: message.kind,
        pending: false,
      }),
  );
  let fullEmoji = $state(false);

  $effect(() => {
    if (items.length === 0 && !reactable) onClose();
  });

  function menuRect(): { left: number; top: number; bottom: number } | null {
    return (
      document
        .querySelector('.lk-menu[aria-label="Действия с сообщением"]')
        ?.getBoundingClientRect() ?? null
    );
  }

  function onselect(id: string): void {
    handlers[id as MessageMenuId]?.(message);
    onClose();
  }
</script>

{#if items.length > 0 && !fullEmoji}
  <LkMenu
    {items}
    anchor={{ x, y }}
    {onselect}
    onclose={onClose}
    label="Действия с сообщением"
    minWidth={220}
  />
{/if}

{#if reactable && fullEmoji}
  <!-- Само меню по правому клику сигнала не даёт, только полное окно эмодзи (D-15). -->
  <span hidden use:holdReactionSignal={message.conversationId}></span>
{/if}

{#if reactable}
  <ReactionPopover
    anchor={menuRect}
    reactions={message.reactions}
    shield
    onFull={() => (fullEmoji = true)}
    onPick={(emoji) => {
      onReact?.(message, emoji);
      onClose();
    }}
    {onClose}
  />
{/if}
