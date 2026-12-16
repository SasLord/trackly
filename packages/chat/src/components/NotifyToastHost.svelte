<script lang="ts">
  import type { NotifyItem } from '../policies/notifyCards';
  import NotifyStack from './NotifyStack.svelte';

  // Хост внутренних тостов уведомлений (Phase 51, UI-SPEC §4.1): правый нижний угол области
  // содержимого, выше тостов ошибок. Кнопки «Прочитано» у внутреннего тоста нет (onRead не
  // передаётся), «Открыть» у сводки остаётся. Приложение само подаёт колбэки.
  let {
    view,
    onOpen,
    onClose,
    onMore,
  }: {
    view: {
      visible: NotifyItem[];
      moreCount: number;
      moreLabel: string;
      mode: 'timed' | 'sticky';
    };
    onOpen: (item: NotifyItem) => void;
    onClose: (item: NotifyItem) => void;
    onMore?: () => void;
  } = $props();
</script>

<div class="host" aria-live="polite" role="status">
  {#if view.visible.length > 0}
    <NotifyStack {view} {onOpen} {onClose} {onMore} />
  {/if}
</div>

<style>
  .host {
    position: fixed;
    right: var(--lk-space-4);
    /* Выше стопки тостов ошибок (ChatToastHost) — та занимает нижний угол. */
    bottom: calc(var(--lk-space-4) + 72px);
    z-index: 60;
    pointer-events: none;
  }

  .host :global(.stack) {
    pointer-events: auto;
  }
</style>
