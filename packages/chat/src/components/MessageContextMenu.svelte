<script lang="ts">
  import LkMenu from '@trackly/link-design/LkMenu.svelte';
  import { messageMenuItems, type MessageMenuId } from '../policies/messageMenu';
  import type { ImMessage } from '../types';

  // Контекстное меню сообщения (UI-SPEC §7.9, D-19, MOP-04). Состав и порядок пунктов даёт
  // политика messageMenuItems; здесь рисуются только пункты, для которых передан обработчик
  // в handlers. Остальные подключают следующие планы Фазы 50 (правка, закреп, пересылка,
  // информация, реакции). Каркас — LkMenu: позиция у точки клика с переворотом у краёв окна,
  // Esc, клик вне, фокус на первом пункте и возврат на сообщение, role="menu".
  let {
    x,
    y,
    message,
    readOnly,
    canPin,
    pinned,
    handlers,
    onClose,
  }: {
    x: number;
    y: number;
    message: ImMessage;
    readOnly: boolean;
    canPin: boolean;
    pinned: boolean;
    handlers: Partial<Record<MessageMenuId, (m: ImMessage) => void>>;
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
    }).filter((i) => handlers[i.id] !== undefined),
  );

  $effect(() => {
    if (items.length === 0) onClose();
  });

  function onselect(id: string): void {
    handlers[id as MessageMenuId]?.(message);
    onClose();
  }
</script>

{#if items.length > 0}
  <LkMenu
    {items}
    anchor={{ x, y }}
    {onselect}
    onclose={onClose}
    label="Действия с сообщением"
    minWidth={220}
  />
{/if}
