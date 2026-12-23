<script lang="ts">
  // UI-SPEC §13.5: баннер режима расследования в ряду плашек Link. Крестика и отсчёта нет.
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import LkCallout from '@trackly/link-design/LkCallout.svelte';
  import { showChatToast } from '@trackly/chat/toast.svelte';
  import { setEnabled } from '@trackly/chatmod/modeStore.svelte';
  import {
    MODE_BANNER_OFF_BUTTON,
    MODE_BANNER_TEXT,
    TOAST_DISABLE_FAILED,
  } from '@trackly/chatmod/texts';
  import { moderation } from '../../lib/moderation.svelte';

  let loading = $state(false);

  async function switchOff() {
    if (loading) return;
    loading = true;
    try {
      await setEnabled(false);
    } catch {
      showChatToast('error', TOAST_DISABLE_FAILED);
    } finally {
      loading = false;
    }
  }
</script>

<div class="banner">
  <LkCallout tone="warning" align="center" icon="eye">
    <span class="row">
      <span class="text">{MODE_BANNER_TEXT}</span>
      <LkButton variant="secondary" {loading} disabled={moderation.offline} onclick={switchOff}
        >{MODE_BANNER_OFF_BUTTON}</LkButton
      >
    </span>
  </LkCallout>
</div>

<style>
  .banner {
    grid-column: 1 / -1;
  }

  /* Текст и кнопка занимают всю ширину плашки, кнопка остаётся справа при переносе. */
  .banner :global(.lk-callout .body) {
    flex: 1;
  }

  .row {
    display: flex;
    align-items: center;
    gap: var(--lk-space-2);
    min-height: 40px;
  }

  .text {
    flex: 1;
    min-width: 0;
    font-weight: 600;
  }
</style>
