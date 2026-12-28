<script lang="ts">
  // Переключатель темы в шапке по прототипу «Рубеж 2» (55.4 D-16): три кнопки-значка в порядке
  // «как в системе», «светлая», «тёмная». Само значение хранит вызывающий.
  import Icon from '@trackly/link-design/Icon.svelte';
  import type { IconName } from '@trackly/link-design/icons';

  type Theme = 'system' | 'light' | 'dark';

  const { value, onpick }: { value: Theme; onpick: (theme: Theme) => void } = $props();

  const OPTIONS: { key: Theme; icon: IconName; label: string }[] = [
    { key: 'system', icon: 'theme-system', label: 'Тема как в системе' },
    { key: 'light', icon: 'sun', label: 'Светлая тема' },
    { key: 'dark', icon: 'moon', label: 'Тёмная тема' },
  ];
</script>

<div class="seg" role="group" aria-label="Тема оформления">
  {#each OPTIONS as o (o.key)}
    <button
      type="button"
      aria-label={o.label}
      title={o.label}
      aria-pressed={value === o.key}
      onclick={() => onpick(o.key)}
    >
      <Icon name={o.icon} size={18} />
    </button>
  {/each}
</div>

<style lang="scss">
  .seg {
    flex: none;
    display: inline-flex;
    overflow: hidden;
    border: 1px solid var(--lk-border);
    border-radius: var(--lk-radius-md);
  }

  button {
    display: grid;
    place-items: center;
    width: 32px;
    height: 30px;
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--lk-side-text-2);
    cursor: pointer;

    &:hover {
      background: var(--lk-side-hover);
    }

    &[aria-pressed='true'] {
      background: var(--lk-sunken);
      color: var(--lk-text);
    }

    // Рамка внутрь: overflow группы срезал бы внешнюю.
    &:focus-visible {
      outline: 2px solid var(--lk-focus-side);
      outline-offset: -2px;
    }
  }
</style>
