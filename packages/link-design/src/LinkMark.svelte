<script lang="ts">
  // Три значка Link (ДС §8): 1 «Звено», 2 «Две реплики», 3 «l в облачке» (по умолчанию).
  // Цвет знака задаёт контекст через currentColor (--lk-accent и т. п.).
  let {
    variant = 3,
    size = 24,
    title,
  }: { variant?: 1 | 2 | 3; size?: number; title?: string } = $props();

  const maskId = `lk-mark-cut-${Math.random().toString(36).slice(2)}`;
  const v = $derived(variant === 1 || variant === 2 ? variant : 3);
</script>

<svg
  class="lk-mark"
  width={size}
  height={size}
  viewBox="0 0 24 24"
  role={title ? 'img' : undefined}
  aria-label={title}
  aria-hidden={title ? undefined : 'true'}
  focusable="false"
>
  {#if v === 1}
    <g
      fill="none"
      stroke="currentColor"
      stroke-width="3"
      stroke-linecap="round"
      stroke-linejoin="round"
      transform="rotate(-45 12 12)"
    >
      <path d="M9.5 16H8a4 4 0 0 1 0-8h8a4 4 0 0 1 0 8" />
    </g>
  {:else if v === 2}
    <path
      fill="currentColor"
      fill-rule="evenodd"
      d="M7 2.5H11A5 5 0 0 1 16 7.5V8.5A5 5 0 0 1 11 13.5H8L3.5 17.5L4.4 12.3A5 5 0 0 1 2 8.5V7.5A5 5 0 0 1 7 2.5ZM13.5 8H17A5 5 0 0 1 22 13A5 5 0 0 1 20.3 16.8L21 21.8L16.2 18H13.5A5 5 0 0 1 8.5 13A5 5 0 0 1 13.5 8Z"
    />
  {:else}
    <mask id={maskId} maskUnits="userSpaceOnUse" x="0" y="0" width="24" height="24">
      <rect width="24" height="24" fill="#fff" />
      <path
        d="M10.5 6.5V14Q10.5 16.3 12.7 16.3Q14.7 16.3 15.3 14.6"
        fill="none"
        stroke="#000"
        stroke-width="3"
        stroke-linecap="round"
        stroke-linejoin="round"
      />
    </mask>
    <path
      mask="url(#{maskId})"
      fill="currentColor"
      d="M7 2H17A5 5 0 0 1 22 7V14A5 5 0 0 1 17 19H10L4 22.5L4.8 18.3A5 5 0 0 1 2 14V7A5 5 0 0 1 7 2Z"
    />
  {/if}
</svg>

<style>
  .lk-mark {
    flex: none;
    display: block;
  }
</style>
