<script lang="ts">
  // Индикатор загрузки ДС Link. Вращение отключается при prefers-reduced-motion.
  let { size = 16, label = 'Загрузка' }: { size?: number; label?: string } = $props();
</script>

<span class="lk-spinner" style:--lk-sp-size="{size}px" role="status" aria-label={label}></span>

<style>
  .lk-spinner {
    display: inline-block;
    flex: none;
    width: var(--lk-sp-size);
    height: var(--lk-sp-size);
    border: 2px solid var(--lk-border);
    border-top-color: var(--lk-accent);
    border-radius: 50%;
    animation: lk-spin 0.8s linear infinite;
  }

  @keyframes lk-spin {
    to {
      transform: rotate(360deg);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .lk-spinner {
      animation-duration: 3s;
    }
  }
</style>
