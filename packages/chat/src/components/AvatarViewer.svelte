<script lang="ts">
  import type { AvatarUrls } from '@trackly/link-design/avatarSource';
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import LkModal from '@trackly/link-design/LkModal.svelte';
  import LkSpinner from '@trackly/link-design/LkSpinner.svelte';
  import { AVATAR_TEXTS } from '../avatar/texts';

  // Просмотр фото крупно (UI-SPEC §5, D-15, DSN-10): только вырезанный кадр в круге, загруженный
  // файл целиком не запрашивается (T-55.3-36). Владелец монтирует окно, пока фото есть.
  let { name, urls, onclose }: { name: string; urls: AvatarUrls; onclose: () => void } = $props();

  let circleEl = $state<HTMLElement | null>(null);
  let loadedSrc = $state<string | null>(null);
  /** Сбой привязан к объекту: после ресинка источник отдаёт новый, и загрузка повторяется сама. */
  let failed = $state.raw<AvatarUrls | null>(null);
  const loaded = $derived(loadedSrc === urls.large);
  const broken = $derived(failed === urls);

  function retry() {
    // Кнопка сейчас исчезнет: без фокуса внутри окно не получит Esc и Tab.
    circleEl?.closest<HTMLElement>('[role="dialog"]')?.focus();
    failed = null;
  }
</script>

<LkModal open title={name} width={560} onClose={onclose}>
  <div class="circle" class:loaded={loaded && !broken} bind:this={circleEl}>
    {#if broken}
      <p role="alert">{AVATAR_TEXTS.viewerError}</p>
      <LkButton onclick={retry}>{AVATAR_TEXTS.buttons.retry}</LkButton>
    {:else}
      {#each [urls.large] as src (src)}
        <img
          {src}
          alt={name}
          draggable="false"
          onload={() => (loadedSrc = src)}
          onerror={() => {
            if (src === urls.large) failed = urls;
          }}
        />
      {/each}
      {#if !loaded}<LkSpinner size={24} />{/if}
    {/if}
  </div>
</LkModal>

<style>
  .circle {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--lk-space-3);
    width: min(512px, 100%, calc(100vh - 128px));
    aspect-ratio: 1;
    margin: 0 auto;
    overflow: hidden;
    border-radius: 50%;
    background: var(--lk-sunken);
  }

  p {
    margin: 0;
    padding: 0 var(--lk-space-5);
    text-align: center;
  }

  img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    opacity: 0;
  }

  .loaded img {
    opacity: 1;
  }

  .loaded::after {
    content: '';
    position: absolute;
    inset: 0;
    border-radius: 50%;
    box-shadow: inset 0 0 0 1px var(--lk-avatar-ring);
    pointer-events: none;
  }
</style>
