<script lang="ts">
  import LkInput from '@trackly/link-design/LkInput.svelte';

  // Поле служебного экрана: видимая подпись, подсказка и ошибка под полем (UI-SPEC §12).
  let {
    id,
    label,
    hint,
    error,
    value = $bindable(''),
    type = 'text',
    disabled = false,
    mono = false,
    autocomplete,
    spellcheck,
  }: {
    id: string;
    label: string;
    hint?: string;
    error?: string | null;
    value?: string;
    type?: string;
    disabled?: boolean;
    mono?: boolean;
    autocomplete?: string;
    spellcheck?: boolean;
  } = $props();
</script>

<div class="field">
  <label class="label" for={id}>{label}</label>
  <LkInput
    {id}
    {label}
    {type}
    {disabled}
    {autocomplete}
    {spellcheck}
    error={error ?? undefined}
    bind:value
    class={mono ? 'mono' : undefined}
    aria-describedby={hint ? `${id}-hint` : undefined}
  />
  {#if hint}<p class="hint" id="{id}-hint">{hint}</p>{/if}
</div>

<style lang="scss">
  .field {
    display: flex;
    flex-direction: column;
    gap: var(--lk-space-1);
  }

  .label {
    font-size: var(--lk-fs-caption);
    font-weight: 600;
    color: var(--lk-text-2);
  }

  .hint {
    margin: 0;
    font-size: var(--lk-fs-caption);
    color: var(--lk-text-3);
  }

  .field :global(input.mono) {
    font-family: var(--lk-mono);
  }
</style>
