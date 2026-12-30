<script lang="ts">
  import Icon from '@trackly/link-design/Icon.svelte';

  // Кнопка создания рядом с поиском панели: «Написать» в «Чате», «Создать заявку» в «Заявках»
  // (57 DSN-04). `title` - и подсказка, и имя для скринридера.
  let {
    title,
    disabled = false,
    onclick,
  }: {
    title: string;
    disabled?: boolean;
    onclick: () => void;
  } = $props();
</script>

<button type="button" class="compose" {title} aria-label={title} {disabled} {onclick}>
  <Icon name="compose" size={16} />
</button>

<style>
  .compose {
    flex: none;
    width: 32px;
    height: 32px;
    display: grid;
    place-items: center;
    border: 0;
    border-radius: var(--lk-radius-md);
    background: var(--lk-accent);
    color: var(--lk-on-accent);
    cursor: pointer;
  }

  .compose:hover:not(:disabled) {
    background: var(--lk-accent-hover);
  }

  .compose:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus-side);
  }

  .compose:disabled {
    opacity: 0.45;
    cursor: default;
  }
</style>
