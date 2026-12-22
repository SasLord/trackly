<script lang="ts">
  // IconEye — глаз (баннер режима расследования). Цвет наследуется (currentColor).
  interface Props {
    size?: number;
  }
  const { size = 18 }: Props = $props();
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-width="1.8"
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
>
  <path d="M2 12s3.6-7 10-7 10 7 10 7-3.6 7-10 7S2 12 2 12z" />
  <circle cx="12" cy="12" r="3" />
</svg>
