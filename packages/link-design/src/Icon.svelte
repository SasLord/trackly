<script lang="ts">
  import { ICONS, type IconName } from './icons';

  // Иконка ДС Link: 20x20, штрих 1.5, цвет currentColor. Декоративная, если нет title.
  let {
    name,
    size = 20,
    title,
    strokeWidth,
  }: { name: IconName; size?: number; title?: string; strokeWidth?: number } = $props();

  const nodes = $derived(ICONS[name]);
</script>

<svg
  class="lk-icon"
  width={size}
  height={size}
  viewBox="0 0 20 20"
  fill="none"
  stroke="currentColor"
  stroke-width={strokeWidth ?? (name === 'more' ? 2 : 1.5)}
  stroke-linecap="round"
  stroke-linejoin="round"
  role={title ? 'img' : undefined}
  aria-label={title}
  aria-hidden={title ? undefined : 'true'}
  focusable="false"
>
  {#each nodes as n, i (i)}
    {#if n.t === 'path'}
      <path
        d={n.d}
        fill={'fill' in n ? 'currentColor' : undefined}
        stroke={'fill' in n ? 'none' : undefined}
      />
    {:else if n.t === 'circle'}
      <circle cx={n.cx} cy={n.cy} r={n.r} />
    {:else}
      <rect x={n.x} y={n.y} width={n.w} height={n.h} rx={n.rx} />
    {/if}
  {/each}
</svg>

<style>
  .lk-icon {
    flex: none;
    display: block;
  }
</style>
