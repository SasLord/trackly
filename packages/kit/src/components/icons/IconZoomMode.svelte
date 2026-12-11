<script lang="ts">
  // Иконки четырёх режимов масштаба окна просмотра (Фаза 49, план 27, G-10).
  // Стиль как у IconInsertTemplate: stroke currentColor 1.5, round caps. Без <text>:
  // «1:1» нарисовано контуром, чтобы не зависеть от шрифта.
  interface Props {
    mode: 'fit' | 'width' | 'height' | 'actual';
    size?: number;
  }

  const { mode, size = 20 }: Props = $props();
</script>

<svg width={size} height={size} viewBox="0 0 20 20" fill="none" aria-hidden="true">
  {#if mode === 'fit'}
    <path
      d="M3 7V3h4M13 3h4v4M17 13v4h-4M7 17H3v-4"
      stroke="currentColor"
      stroke-width="1.5"
      stroke-linecap="round"
      stroke-linejoin="round"
    />
    <rect x="7" y="7" width="6" height="6" rx="1" stroke="currentColor" stroke-width="1.5" />
  {:else if mode === 'width'}
    <rect x="3" y="4" width="14" height="12" rx="1.5" stroke="currentColor" stroke-width="1.5" />
    <path
      d="M6 10h8M8 8l-2 2 2 2M12 8l2 2-2 2"
      stroke="currentColor"
      stroke-width="1.5"
      stroke-linecap="round"
      stroke-linejoin="round"
    />
  {:else if mode === 'height'}
    <rect x="4" y="3" width="12" height="14" rx="1.5" stroke="currentColor" stroke-width="1.5" />
    <path
      d="M10 6v8M8 8l2-2 2 2M8 12l2 2 2-2"
      stroke="currentColor"
      stroke-width="1.5"
      stroke-linecap="round"
      stroke-linejoin="round"
    />
  {:else}
    <path
      d="M4 7.5l1.5-1V14M9.5 8.5v.01M9.5 11.5v.01M13 7.5l1.5-1V14"
      stroke="currentColor"
      stroke-width="1.5"
      stroke-linecap="round"
      stroke-linejoin="round"
    />
  {/if}
</svg>
