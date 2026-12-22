<script lang="ts">
  import type { Snippet } from 'svelte';

  interface Props {
    /**
     * 'contain' (по умолчанию): внутренние панели прокручиваются сами, тело — нет.
     * 'self': страница прокручивается целиком.
     */
    scroll?: 'contain' | 'self';
    gap?: 'sm';
    /** Без полей: содержимое занимает всю область (открытая чужая лента Link, фаза 52). */
    flush?: boolean;
    children: Snippet;
  }

  const { scroll = 'contain', gap, flush = false, children }: Props = $props();
</script>

<div class="page-body" class:self={scroll === 'self'} class:gap-sm={gap === 'sm'} class:flush>
  {@render children()}
</div>

<style lang="scss">
  // Единый стандарт отступа тела страницы. Оболочка (.content) — overflow:hidden,
  // страница height:100%, тело min-height:0 и прокручивает свой внутренний регион.
  .page-body {
    flex: 1 1 auto;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow-x: auto;
    overflow-y: hidden;
    padding: var(--tr-space-xl) var(--tr-space-2xl);

    @media (max-width: 767px) {
      padding: var(--tr-space-md);
    }
  }

  .page-body.self {
    display: block;
    overflow: auto;
  }

  .page-body.flush {
    padding: 0;
  }

  .page-body.gap-sm {
    gap: var(--tr-space-sm);
  }
</style>
