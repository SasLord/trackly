<script lang="ts">
  // Многострочное поле ДС Link (Фаза 57): облик LkInput, растёт от 3 строк (72px) до 8, дальше
  // прокрутка. Подпись - внешний <label for={id}>.
  let {
    value = $bindable(''),
    oninput,
    id,
    placeholder = '',
    error,
    disabled = false,
    maxlength,
    describedby,
  }: {
    value?: string;
    oninput?: (value: string) => void;
    id: string;
    placeholder?: string;
    error?: string;
    disabled?: boolean;
    maxlength?: number;
    /** id подсказки вызывающего; к нему добавляется текст ошибки. */
    describedby?: string;
  } = $props();

  let el = $state<HTMLTextAreaElement | null>(null);
  const errId = $derived(`${id}-error`);
  const described = $derived(
    [describedby, error ? errId : ''].filter(Boolean).join(' ') || undefined,
  );

  // Высота по тексту; пределы держит CSS. 2px - рамка, её в scrollHeight нет.
  $effect(() => {
    void value;
    if (!el) return;
    el.style.height = 'auto';
    el.style.height = `${el.scrollHeight + 2}px`;
  });
</script>

<div class="lk-field">
  <textarea
    {id}
    {placeholder}
    {disabled}
    {maxlength}
    {value}
    class:invalid={!!error}
    aria-invalid={error ? 'true' : undefined}
    aria-describedby={described}
    bind:this={el}
    oninput={(e) => {
      value = e.currentTarget.value;
      oninput?.(value);
    }}
  ></textarea>
  {#if error}<p class="err" id={errId} role="alert">{error}</p>{/if}
</div>

<style>
  .lk-field {
    display: flex;
    flex-direction: column;
    gap: var(--lk-space-1);
  }

  textarea {
    display: block;
    box-sizing: border-box;
    width: 100%;
    /* 3 и 8 строк по 20px, поля 10px, рамка 2px. */
    min-height: 72px;
    max-height: 172px;
    padding: 5px 10px;
    resize: none;
    overflow-y: auto;
    border: 1px solid var(--lk-border-strong);
    border-radius: var(--lk-radius-md);
    background: var(--lk-bg);
    color: var(--lk-text);
    font: inherit;
    font-size: var(--lk-fs-body);
    line-height: 20px;
  }

  textarea::placeholder {
    color: var(--lk-text-3);
    opacity: 1;
  }

  textarea:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus);
  }

  textarea.invalid {
    border-color: var(--lk-danger-text);
  }

  textarea:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .err {
    margin: 0;
    font-size: var(--lk-fs-caption);
    line-height: 16px;
    color: var(--lk-danger-text);
  }
</style>
