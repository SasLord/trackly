<script lang="ts">
  import { onMount } from 'svelte';
  import Icon from '@trackly/link-design/Icon.svelte';
  import { canSend, composerKeyAction, COMPOSER_MAX_CHARS } from '../policies/composerKeys';
  import { chatDrafts, setText } from '../stores/drafts.svelte';
  import { send } from '../stores/pending.svelte';

  // Простое поле ввода (UI-SPEC §9.1, §15; CHT-09, CHT-10). Вся граница ввода — этот файл:
  // Фаза 49 заменит поле на редактор, остальной экран не меняется. Значение — из черновика
  // (chatDrafts.editorValue), правка уходит в setText (сохранение через 500 мс). Отправка —
  // send(id): очистка поля СИНХРОННО внутри beginSend, поэтому повторный Enter видит пустое поле,
  // а при ошибке текст в поле не возвращается (D-11, D-02). Записей в сторы из $effect нет.
  let {
    conversationId,
    disabled = false,
    roomTitle = null,
  }: {
    conversationId: number;
    disabled?: boolean;
    /** Название комнаты для плейсхолдера; null — диалог. */
    roomTitle?: string | null;
  } = $props();

  const MAX_HEIGHT_RATIO = 0.4;
  /** Счётчик знаков появляется, когда до лимита остаётся 10%. */
  const COUNTER_FROM = Math.floor(COMPOSER_MAX_CHARS * 0.9);

  let el: HTMLTextAreaElement | undefined = $state();

  const value = $derived(
    chatDrafts.conversationId === conversationId ? chatDrafts.editorValue : '',
  );
  const length = $derived([...value].length);
  const sendable = $derived(!disabled && canSend(value));
  const placeholder = $derived(
    roomTitle !== null && roomTitle !== '' ? `Написать в «${roomTitle}»…` : 'Написать сообщение…',
  );

  function submit(): void {
    if (!sendable) return;
    send(conversationId);
    el?.focus();
  }

  function onkeydown(e: KeyboardEvent): void {
    if (composerKeyAction(e) !== 'send') return;
    e.preventDefault();
    submit();
  }

  function oninput(e: Event): void {
    setText(conversationId, (e.currentTarget as HTMLTextAreaElement).value);
  }

  // Рост по тексту до 40% высоты области беседы; только DOM, в сторы не пишет.
  $effect(() => {
    void value;
    const t = el;
    if (!t) return;
    const area = t.closest('[data-chat-area]');
    const max =
      (area instanceof HTMLElement ? area.clientHeight : window.innerHeight) * MAX_HEIGHT_RATIO;
    t.style.height = 'auto';
    const h = Math.min(t.scrollHeight, Math.max(max, 0));
    t.style.height = `${h}px`;
    t.style.overflowY = t.scrollHeight > h ? 'auto' : 'hidden';
  });

  onMount(() => {
    if (!disabled) el?.focus();
  });
</script>

<div class="composer">
  <div class="box" class:off={disabled}>
    <textarea
      bind:this={el}
      class="field"
      rows="1"
      {value}
      {placeholder}
      aria-label={placeholder}
      {disabled}
      {oninput}
      {onkeydown}
    ></textarea>
    <button
      type="button"
      class="send"
      class:ready={sendable}
      aria-label="Отправить"
      title="Отправить"
      disabled={!sendable}
      onclick={submit}
    >
      <Icon name="send" size={16} />
    </button>
  </div>
  <div class="foot">
    <span class="hint">Enter — отправить, Shift+Enter — новая строка</span>
    {#if length >= COUNTER_FROM}
      <span class="count" class:over={length > COMPOSER_MAX_CHARS} role="status">
        {length} / {COMPOSER_MAX_CHARS}
      </span>
    {/if}
  </div>
</div>

<style>
  .composer {
    flex: none;
    /* Верхний отступ — место кольцу фокуса: область ленты с overflow его срезает. */
    padding: var(--lk-space-1) var(--lk-space-4) var(--lk-space-3);
  }

  .box {
    display: flex;
    align-items: flex-end;
    gap: var(--lk-space-2);
    min-height: 44px;
    padding: 8px 12px;
    box-sizing: border-box;
    border: 1px solid var(--lk-border-strong);
    border-radius: var(--lk-radius-lg);
    background: var(--lk-bg);
  }

  .box:focus-within {
    border-color: var(--lk-accent);
    box-shadow: 0 0 0 2px var(--lk-focus);
  }

  .box.off {
    background: var(--lk-sunken);
  }

  .field {
    flex: 1;
    min-width: 0;
    min-height: 32px;
    margin: 0;
    border: 0;
    /* Кольцо фокуса рисует рамка .box (focus-within), у самого поля своего нет. */
    outline: none;
    box-shadow: none;
    resize: none;
    background: transparent;
    color: var(--lk-text);
    font: inherit;
    line-height: 24px;
    /* Высота поля = высоте кнопки (32): одна строка стоит посередине рамки,
       а не прижата к низу при align-items: flex-end. */
    padding: 4px 0;
  }

  /* Как в LkInput: общее `.lk-root *:focus-visible` не должно рисовать второе кольцо. */
  .field:focus-visible {
    outline: none;
    box-shadow: none;
  }

  .field::placeholder {
    color: var(--lk-text-3);
  }

  .send {
    flex: none;
    width: 32px;
    height: 32px;
    display: grid;
    place-items: center;
    border: 0;
    border-radius: var(--lk-radius-md);
    background: transparent;
    color: var(--lk-text-3);
    cursor: default;
  }

  .send.ready {
    background: var(--lk-accent);
    color: var(--lk-on-accent);
    cursor: pointer;
  }

  .send.ready:hover {
    background: var(--lk-accent-hover);
  }

  .send:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus);
  }

  .foot {
    display: flex;
    justify-content: space-between;
    gap: var(--lk-space-2);
    margin-top: 4px;
    font-size: var(--lk-fs-caption);
    color: var(--lk-text-3);
  }

  .count.over {
    color: var(--lk-danger-text);
    font-weight: 600;
  }
</style>
