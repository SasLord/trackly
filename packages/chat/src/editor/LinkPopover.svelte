<script lang="ts">
  import { onMount } from 'svelte';
  import type { Editor } from '@tiptap/core';
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import LkInput from '@trackly/link-design/LkInput.svelte';
  import { mountInIsland } from '@trackly/link-design/portal';
  import { getSurface } from '@trackly/link-design/surface';
  import { linkError } from '../policies/toolbarModel';

  // Поповер ссылки (UI-SPEC §9.4, D-11): «Адрес», «Текст», «Сохранить ссылку», «Отмена»,
  // у существующей ссылки ещё «Убрать ссылку». Адрес проверяет linkError (isAllowedHref):
  // небезопасная схема даёт ошибку под полем, ссылка не ставится. Адрес только trim, схему
  // молча не дописываем. Поля — обычный текст, вывод экранирует Svelte (без {@html}).
  let {
    editor,
    range,
    initialHref,
    initialText,
    existing,
    anchor,
    onClose,
  }: {
    editor: Editor;
    /** Диапазон, к которому применяется ссылка (выделение или вся существующая ссылка). */
    range: { from: number; to: number };
    initialHref: string;
    initialText: string;
    existing: boolean;
    /** Левый и нижний край выделения в координатах окна. */
    anchor: { left: number; bottom: number };
    onClose: () => void;
  } = $props();

  const W = 320;
  // Начальные значения полей берём один раз при открытии: поповер пересоздаётся на каждое открытие.
  // svelte-ignore state_referenced_locally
  let href = $state(initialHref);
  // svelte-ignore state_referenced_locally
  let text = $state(initialText);
  let error: string | undefined = $state();
  const onScreen = getSurface();
  let root: HTMLDivElement | undefined = $state();

  const left = $derived(Math.max(8, Math.min(anchor.left, window.innerWidth - W - 8)));
  const top = $derived(Math.min(anchor.bottom + 6, window.innerHeight - 220));

  onMount(() => {
    root?.querySelector<HTMLInputElement>('input')?.focus();
  });

  function close(): void {
    onClose();
    if (!editor.isDestroyed) editor.commands.focus();
  }

  function save(): void {
    const value = href.trim();
    const err = linkError(value);
    if (err !== null) {
      error = err;
      return;
    }
    error = undefined;
    const label = text.trim();
    const hasRange = range.to > range.from;
    if (hasRange && (label === '' || label === initialText.trim())) {
      editor.chain().focus().setTextSelection(range).setLink({ href: value }).run();
    } else {
      editor
        .chain()
        .focus()
        .insertContentAt(range, {
          type: 'text',
          text: label === '' ? value : label,
          marks: [{ type: 'link', attrs: { href: value } }],
        })
        .run();
    }
    onClose();
  }

  function remove(): void {
    editor.chain().focus().setTextSelection(range).unsetLink().run();
    onClose();
  }

  function onKey(e: KeyboardEvent): void {
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      close();
    } else if (e.key === 'Enter') {
      e.preventDefault();
      save();
    }
  }

  $effect(() => {
    if (!onScreen()) onClose();
  });

  function onDocDown(e: MouseEvent): void {
    if (root && !root.contains(e.target as Node)) onClose();
  }

  $effect(() => {
    document.addEventListener('mousedown', onDocDown, true);
    return () => document.removeEventListener('mousedown', onDocDown, true);
  });
</script>

<div
  class="pop"
  role="dialog"
  aria-label="Ссылка"
  tabindex="-1"
  bind:this={root}
  use:mountInIsland
  style:left="{left}px"
  style:top="{top}px"
  style:width="{W}px"
  onkeydown={onKey}
>
  <label class="f">
    <span class="lab">Адрес</span>
    <LkInput label="Адрес" placeholder="https://…" bind:value={href} {error} />
  </label>
  <label class="f">
    <span class="lab">Текст</span>
    <LkInput label="Текст" bind:value={text} />
  </label>
  <div class="actions">
    {#if existing}
      <LkButton variant="link" onclick={remove}>Убрать ссылку</LkButton>
    {/if}
    <span class="grow"></span>
    <LkButton variant="secondary" onclick={close}>Отмена</LkButton>
    <LkButton variant="primary" onclick={save}>Сохранить ссылку</LkButton>
  </div>
</div>

<style>
  .pop {
    position: fixed;
    z-index: 60;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    gap: var(--lk-space-3);
    padding: var(--lk-space-3);
    background: var(--lk-surface);
    color: var(--lk-text);
    border: 1px solid var(--lk-border);
    border-radius: var(--lk-radius-md);
    box-shadow: var(--lk-shadow-2);
  }

  .pop:focus {
    outline: none;
    box-shadow: none;
  }

  .f {
    display: flex;
    flex-direction: column;
    gap: var(--lk-space-1);
  }

  .lab {
    font-size: var(--lk-fs-caption);
    color: var(--lk-text-2);
  }

  .actions {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: var(--lk-space-2);
  }

  .grow {
    flex: 1;
  }
</style>
