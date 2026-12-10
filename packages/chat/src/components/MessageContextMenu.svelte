<script lang="ts">
  import LkMenu from '@trackly/link-design/LkMenu.svelte';
  import type { ImMessage } from '../types';

  // Контекстное меню сообщения (UI-SPEC §7.9, D-19). В Фазе 49 в нём ровно один пункт «Ответить»;
  // остальные пункты (Переслать, Копировать текст, Закрепить, Информация, Изменить, Удалить)
  // добавляет Фаза 50 (MOP-04) в массив items ЭТОГО компонента. Каркас — LkMenu: позиция у точки
  // клика с переворотом у краёв окна, Esc, клик вне, фокус на первом пункте и возврат на сообщение,
  // role="menu" и role=menuitem у пунктов. Меню не открывается у системных строк и у
  // неотправленного сообщения: решает вызывающий (replyPolicy.canReply).
  let {
    x,
    y,
    message,
    onReply,
    onClose,
  }: {
    x: number;
    y: number;
    message: ImMessage;
    onReply: (m: ImMessage) => void;
    onClose: () => void;
  } = $props();

  const items = [{ id: 'reply', label: 'Ответить', icon: 'reply' as const }];

  function onselect(id: string): void {
    if (id === 'reply') onReply(message);
    onClose();
  }
</script>

<LkMenu
  {items}
  anchor={{ x, y }}
  {onselect}
  onclose={onClose}
  label="Действия с сообщением"
  minWidth={220}
/>
