<script lang="ts">
  import Icon from './Icon.svelte';
  import type { IconName } from './icons';

  // Поле ДС Link (§10.1): h32, иконка слева, кнопка очистки, ошибка под полем.
  let {
    value = $bindable(''),
    label,
    placeholder = '',
    icon,
    clearable = false,
    error,
    disabled = false,
    type = 'text',
    oninput,
    onkeydown,
    ...rest
  }: {
    value?: string;
    label: string;
    placeholder?: string;
    icon?: IconName;
    clearable?: boolean;
    error?: string;
    disabled?: boolean;
    type?: string;
    oninput?: (e: Event) => void;
    onkeydown?: (e: KeyboardEvent) => void;
    [key: string]: unknown;
  } = $props();

  const errId = `lk-err-${Math.random().toString(36).slice(2)}`;
</script>

<div class="lk-field">
  <div class="box" class:invalid={!!error} class:disabled>
    {#if icon}<span class="lead"><Icon name={icon} size={16} /></span>{/if}
    <input
      {...rest}
      {type}
      {placeholder}
      {disabled}
      bind:value
      aria-label={label}
      aria-invalid={error ? 'true' : undefined}
      aria-describedby={error ? errId : undefined}
      {oninput}
      {onkeydown}
    />
    {#if clearable && value && !disabled}
      <button
        type="button"
        class="clear"
        title="Очистить"
        aria-label="Очистить"
        onclick={() => (value = '')}
      >
        <Icon name="close" size={16} />
      </button>
    {/if}
  </div>
  {#if error}<p class="err" id={errId}>{error}</p>{/if}
</div>

<style>
  .lk-field {
    display: flex;
    flex-direction: column;
    gap: var(--lk-space-1);
  }

  .box {
    display: flex;
    align-items: center;
    min-height: 32px;
    padding: 0 10px;
    gap: var(--lk-space-2);
    background: var(--lk-bg);
    border: 1px solid var(--lk-border-strong);
    border-radius: var(--lk-radius-md);
    color: var(--lk-text);
  }

  .box:focus-within {
    box-shadow: 0 0 0 2px var(--lk-focus);
  }

  .box.invalid {
    border-color: var(--lk-danger-text);
  }

  .box.disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .lead {
    display: inline-flex;
    color: var(--lk-text-2);
  }

  input {
    flex: 1;
    min-width: 0;
    height: 30px;
    border: 0;
    background: transparent;
    color: inherit;
    font: inherit;
    outline: none;
    box-shadow: none; /* кольцо фокуса рисует обёртка .box:focus-within */
  }

  /* Общее `.lk-root *:focus-visible` специфичнее `input` — без этого кольцо рисуется
     второй раз, внутри рамки (двойная обводка). */
  input:focus-visible {
    outline: none;
    box-shadow: none;
  }

  input::placeholder {
    color: var(--lk-text-3);
  }

  .clear {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    margin-right: -10px;
    border: 0;
    border-radius: var(--lk-radius-sm);
    background: transparent;
    color: var(--lk-text-2);
    cursor: pointer;
  }

  .clear:hover {
    background: var(--lk-sunken);
  }

  .clear:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus);
  }

  .err {
    margin: 0;
    font-size: var(--lk-fs-caption);
    color: var(--lk-danger-text);
  }
</style>
