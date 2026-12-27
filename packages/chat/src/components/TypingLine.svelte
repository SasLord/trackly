<script lang="ts">
  import type { TypingLine } from '../policies/typingLine';

  // Строка набора (Фаза 55.2, UI-SPEC §3.3, §3.4; D-18). Имена обрезаются, глагол и точки видны
  // всегда; цвет и размер берутся от родителя. Живым регионом строка не объявляется (§6).
  let { line }: { line: TypingLine } = $props();
</script>

<span class="typing-line">
  {#if line.who}<span class="who">{line.who}</span>{/if}
  <span class="verb"
    >{line.verb}<span class="dot" aria-hidden="true">.</span><span class="dot" aria-hidden="true"
      >.</span
    ><span class="dot" aria-hidden="true">.</span></span
  >
</span>

<style>
  .typing-line {
    display: flex;
    gap: 0.25em;
    min-width: 0;
    white-space: nowrap;
  }

  .who {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .verb {
    flex: none;
  }

  .dot {
    animation: typing-dot 1.2s ease-in-out infinite;
  }

  .dot:nth-child(2) {
    animation-delay: 0.2s;
  }

  .dot:nth-child(3) {
    animation-delay: 0.4s;
  }

  @keyframes typing-dot {
    0%,
    100% {
      opacity: 0.25;
    }
    50% {
      opacity: 1;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .dot {
      animation: none;
      opacity: 1;
    }
  }
</style>
