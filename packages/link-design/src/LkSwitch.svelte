<script lang="ts">
  // Переключатель ДС Link: role="switch", подпись и необязательная подсказка.
  // Фокус-кольцо --lk-focus на :focus-visible; :focus-within не используется.
  let {
    checked,
    label,
    hint,
    disabled = false,
    onchange,
  }: {
    checked: boolean;
    label: string;
    hint?: string;
    disabled?: boolean;
    onchange?: (next: boolean) => void;
  } = $props();

  const hintId = `lk-switch-hint-${Math.random().toString(36).slice(2)}`;
</script>

<div class="row" class:disabled>
  <button
    type="button"
    class="track"
    class:on={checked}
    role="switch"
    aria-checked={checked}
    aria-label={label}
    aria-describedby={hint ? hintId : undefined}
    {disabled}
    onclick={() => onchange?.(!checked)}
  >
    <span class="thumb" aria-hidden="true"></span>
  </button>
  <span class="text">
    <span class="label">{label}</span>
    {#if hint}<span class="hint" id={hintId}>{hint}</span>{/if}
  </span>
</div>

<style>
  .row {
    display: flex;
    align-items: flex-start;
    gap: var(--lk-space-3);
  }

  .row.disabled {
    opacity: 0.45;
  }

  .track {
    flex: none;
    position: relative;
    width: 36px;
    height: 20px;
    margin-top: 2px;
    padding: 0;
    border: 1px solid var(--lk-border);
    border-radius: 10px;
    background: var(--lk-sunken);
    cursor: pointer;
  }

  .track:disabled {
    cursor: default;
  }

  .track.on {
    background: var(--lk-accent);
    border-color: var(--lk-accent);
  }

  .track:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus);
  }

  .thumb {
    position: absolute;
    top: 1px;
    left: 1px;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: var(--lk-surface);
    box-shadow: var(--lk-shadow-1);
  }

  .track.on .thumb {
    left: 17px;
    background: var(--lk-on-accent);
  }

  .text {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .label {
    font-size: var(--lk-fs-body);
    font-weight: 600;
    color: var(--lk-text);
  }

  .hint {
    font-size: var(--lk-fs-caption);
    color: var(--lk-text-2);
  }
</style>
