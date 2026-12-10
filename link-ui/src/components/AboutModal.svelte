<script lang="ts">
  // UI-SPEC §11.2: окно «О программе». Диагностика копируется только по явной кнопке.
  import { onDestroy } from 'svelte';
  import LkModal from '@trackly/link-design/LkModal.svelte';
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import LinkMark from '@trackly/link-design/LinkMark.svelte';
  import { DEFAULT_ICON } from '@trackly/link-design/prefs';
  import { formatDiagnostics, loadLinkInfo, type LinkInfo } from '../lib/linkInfo';

  interface Props {
    open: boolean;
    server: string | null;
    onClose: () => void;
  }

  const { open, server, onClose }: Props = $props();

  let info = $state<LinkInfo | null>(null);
  let copied = $state(false);
  let timer: ReturnType<typeof setTimeout> | null = null;

  $effect(() => {
    if (!open) return;
    let alive = true;
    void loadLinkInfo().then((i) => {
      if (alive) info = i;
    });
    return () => {
      alive = false;
    };
  });

  const dash = (v: string | null | undefined) => (v && v.trim() ? v : '—');

  async function copy() {
    try {
      await navigator.clipboard.writeText(formatDiagnostics(info, server));
    } catch {
      // Буфер обмена недоступен: молча, без ошибки.
      return;
    }
    copied = true;
    if (timer) clearTimeout(timer);
    timer = setTimeout(() => (copied = false), 2000);
  }

  onDestroy(() => {
    if (timer) clearTimeout(timer);
  });
</script>

<LkModal {open} title="О программе" {onClose}>
  <div class="about">
    <div class="brand">
      <span class="mark"><LinkMark variant={DEFAULT_ICON} size={32} /></span>
      <span class="name">Trackly Link</span>
    </div>
    <dl>
      <dt>Версия</dt>
      <dd>{dash(info?.version)}</dd>
      {#if info?.webview}
        <dt>WebView2</dt>
        <dd>{info.webview}</dd>
      {/if}
      <dt>Папка программы</dt>
      <dd>{dash(info?.install_path)}</dd>
      <dt>Сервер</dt>
      <dd>{dash(server)}</dd>
      <dt>Компьютер</dt>
      <dd>{dash(info?.computer)}</dd>
    </dl>
    <p class="attr">
      Эмодзи: Twemoji (CC-BY 4.0, jdecked/twemoji). Текст лицензии:
      creativecommons.org/licenses/by/4.0
    </p>
  </div>
  {#snippet footer()}
    <LkButton variant="secondary" onclick={copy}>
      {copied ? 'Скопировано' : 'Скопировать диагностику'}
    </LkButton>
    <LkButton variant="primary" onclick={onClose}>Закрыть</LkButton>
  {/snippet}
</LkModal>

<style>
  .about {
    display: flex;
    flex-direction: column;
    gap: var(--lk-space-4);
  }

  .brand {
    display: flex;
    align-items: center;
    gap: var(--lk-space-2);
  }

  .mark {
    color: var(--lk-accent);
    display: inline-flex;
  }

  .name {
    font-size: var(--lk-fs-heading);
    font-weight: 600;
  }

  dl {
    display: grid;
    grid-template-columns: max-content minmax(0, 1fr);
    gap: var(--lk-space-1) var(--lk-space-4);
    margin: 0;
  }

  dt {
    color: var(--lk-text-2);
  }

  dd {
    margin: 0;
    overflow-wrap: anywhere;
    user-select: text;
  }

  .attr {
    margin: 0;
    color: var(--lk-text-3);
    font-size: var(--lk-fs-caption);
    overflow-wrap: anywhere;
    user-select: text;
  }
</style>
