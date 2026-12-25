<script lang="ts">
  // Раздел «О программе» (DBT-03, D-07): версия и атрибуция Twemoji (CC-BY 4.0).
  // Атрибуцию защищает гейт scripts/check-about-attribution.mjs (D-09).
  import { onMount } from 'svelte';
  import { pushToast } from '@trackly/kit/stores/toast.svelte';
  import { apiCall } from '@trackly/transport/client';
  import { onExternalLinkClick } from '../requests/chat/openExternal';
  import type { HealthDto } from '../../bindings';

  const LICENSE_URL = 'https://creativecommons.org/licenses/by/4.0/';

  let version = $state<string | null>(null);

  onMount(async () => {
    try {
      version = (await apiCall<HealthDto>('health', {})).version;
    } catch (e: unknown) {
      const msg =
        e && typeof e === 'object' && 'message' in e
          ? String((e as { message: unknown }).message)
          : 'Не удалось загрузить версию';
      pushToast('error', msg);
    }
  });
</script>

<section class="settings-section">
  <h2 class="section-title">О программе</h2>
  <p class="app-name">Trackly</p>
  <p class="app-version">Версия {version ?? '—'}</p>

  <h3 class="block-title">Сторонние компоненты</h3>
  <p class="attribution">
    Эмодзи: Twemoji (CC-BY 4.0, jdecked/twemoji). Текст лицензии:
    <a
      href={LICENSE_URL}
      target="_blank"
      rel="noopener noreferrer"
      onclick={(e) => onExternalLinkClick(e, LICENSE_URL)}
    >
      creativecommons.org/licenses/by/4.0
    </a>
  </p>
</section>

<style lang="scss">
  .settings-section {
    background: var(--tr-surface);
    border: 1px solid var(--tr-border);
    border-radius: var(--tr-radius-md);
    padding: var(--tr-space-xl);
    max-width: 640px;
  }

  .section-title {
    margin: 0 0 var(--tr-space-md);
    font-size: var(--tr-font-size-h3);
    font-weight: var(--tr-font-weight-semibold);
    color: var(--tr-text-primary);
  }

  .app-name {
    margin: 0;
    font-size: var(--tr-font-size-body);
    font-weight: var(--tr-font-weight-medium);
    color: var(--tr-text-primary);
  }

  .app-version {
    margin: var(--tr-space-xs) 0 var(--tr-space-lg);
    font-size: var(--tr-font-size-body);
    color: var(--tr-text-secondary);
    user-select: text;
  }

  .block-title {
    margin: 0 0 var(--tr-space-xs);
    font-size: var(--tr-font-size-label);
    font-weight: var(--tr-font-weight-medium);
    color: var(--tr-text-secondary);
  }

  .attribution {
    margin: 0;
    font-size: var(--tr-font-size-label);
    color: var(--tr-text-tertiary);
    line-height: 1.5;
    overflow-wrap: anywhere;
    user-select: text;
  }
</style>
