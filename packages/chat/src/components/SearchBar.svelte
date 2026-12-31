<script lang="ts">
  import Icon from '@trackly/link-design/Icon.svelte';

  // Строка поиска сайдбара (UI-SPEC §6.2): 32px, лупа слева, крестик справа, Esc очищает.
  // Облик по прототипу S-02 (.lk-search на --lk-sunken), а не по LkInput: у сайдбара свой фон.
  let {
    value = $bindable(''),
    ariaLabel = 'Поиск',
    maxlength,
    oninput,
    onclear,
    ondown,
  }: {
    value?: string;
    ariaLabel?: string;
    maxlength?: number;
    oninput?: (v: string) => void;
    onclear?: () => void;
    /** ↓ в поле: перейти к находкам. */
    ondown?: () => void;
  } = $props();

  function clear(): void {
    value = '';
    onclear?.();
  }
</script>

<div class="wrap">
  <span class="si"><Icon name="search" size={16} /></span>
  <input
    type="text"
    class="search"
    placeholder="Поиск"
    aria-label={ariaLabel}
    autocomplete="off"
    {maxlength}
    bind:value
    oninput={() => oninput?.(value)}
    onkeydown={(e) => {
      if (e.key === 'Escape' && value !== '') {
        e.preventDefault();
        clear();
      } else if (e.key === 'ArrowDown' && ondown) {
        e.preventDefault();
        ondown();
      }
    }}
  />
  {#if value !== ''}
    <button type="button" class="sx" title="Очистить" aria-label="Очистить" onclick={clear}>
      <Icon name="close" size={16} />
    </button>
  {/if}
</div>

<style>
  .wrap {
    position: relative;
    flex: 1;
    min-width: 0;
  }

  .search {
    width: 100%;
    height: 32px;
    padding: 0 30px;
    border: 1px solid var(--lk-border);
    border-radius: var(--lk-radius-md);
    background: var(--lk-sunken);
    color: var(--lk-text);
    font: inherit;
    box-sizing: border-box;
  }

  .search::placeholder {
    color: var(--lk-text-3);
    opacity: 1;
  }

  .search:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus-side);
  }

  .si {
    position: absolute;
    left: 8px;
    top: 8px;
    display: inline-flex;
    color: var(--lk-text-3);
    pointer-events: none;
  }

  .sx {
    position: absolute;
    right: 0;
    top: 0;
    width: 32px;
    height: 32px;
    display: grid;
    place-items: center;
    border: 0;
    border-radius: var(--lk-radius-sm);
    background: transparent;
    color: var(--lk-text-2);
    cursor: pointer;
  }

  .sx:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus-side);
  }
</style>
