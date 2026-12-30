<script lang="ts" generics="T extends string">
  // Группа кнопок «одно из нескольких» ДС Link (Фаза 57, UI-SPEC §2.1, §4.1): кнопки равной
  // ширины, ровно одна нажата. Значение хранит вызывающий. Клавиатура - обычные кнопки.
  let {
    options,
    value,
    onchange,
    ariaLabel,
    tone,
    disabled = false,
  }: {
    options: { value: T; label: string }[];
    value: T;
    onchange: (value: T) => void;
    ariaLabel: string;
    /** panel - на боковой панели (`--lk-side`), surface - в окне и карточке. */
    tone: 'panel' | 'surface';
    disabled?: boolean;
  } = $props();

  function pick(v: T): void {
    if (v !== value) onchange(v);
  }
</script>

<div class="seg {tone}" role="group" aria-label={ariaLabel}>
  {#each options as o (o.value)}
    <button type="button" aria-pressed={o.value === value} {disabled} onclick={() => pick(o.value)}>
      {o.label}
    </button>
  {/each}
</div>

<style>
  .seg {
    display: flex;
    overflow: hidden;
    border: 1px solid var(--lk-border);
    border-radius: var(--lk-radius-md);
  }

  button {
    flex: 1 1 0;
    min-width: 0;
    height: 30px;
    padding: 0 var(--lk-space-1);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    border: 0;
    background: transparent;
    font: inherit;
    font-size: var(--lk-fs-body);
    cursor: pointer;
  }

  .panel button {
    color: var(--lk-side-text-2);
  }

  .panel button:hover:not(:disabled) {
    background: var(--lk-side-hover);
  }

  .panel button[aria-pressed='true'] {
    background: var(--lk-side-selected);
    color: var(--lk-side-text);
    font-weight: 600;
  }

  .surface button {
    color: var(--lk-text-2);
  }

  .surface button:hover:not(:disabled) {
    background: var(--lk-sunken);
  }

  .surface button[aria-pressed='true'] {
    background: var(--lk-sunken);
    color: var(--lk-text);
    font-weight: 600;
  }

  /* Кольцо внутрь: overflow группы срезал бы внешнее. */
  .seg button:focus-visible {
    outline: none;
    box-shadow: inset 0 0 0 2px var(--lk-focus);
  }

  .panel button:focus-visible {
    box-shadow: inset 0 0 0 2px var(--lk-focus-side);
  }

  button:disabled {
    opacity: 0.45;
    cursor: default;
  }
</style>
