<script lang="ts">
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import LkModal from '@trackly/link-design/LkModal.svelte';
  import { getChatHost } from '../host';
  import { classifyHref } from '../policies/linkPolicy';
  import { copyText } from './copyText';

  // Подтверждение перед открытием ссылки (D-12, IN-01): всегда показывает полный адрес.
  // UNC/file:// никогда не получают href: в браузере предлагается скопировать путь,
  // в Link (если хост умеет) показать в Проводнике. Ничего не запускается.
  let { href, onClose }: { href: string | null; onClose: () => void } = $props();

  const kind = $derived(href === null ? 'bad' : classifyHref(href));
  const isPath = $derived(kind === 'unc' || kind === 'file');
  const host = $derived(getChatHost());
  let copied = $state(false);

  async function copy(e: MouseEvent) {
    if (href === null) return;
    copied = await copyText(href, e.currentTarget as HTMLElement);
  }

  function openWeb() {
    if (href === null) return;
    const h = getChatHost();
    if (h.openExternal) h.openExternal(href);
    else window.open(href, '_blank', 'noopener,noreferrer');
    onClose();
  }

  function openPath() {
    if (href === null || !isPath) return;
    getChatHost().openPath?.(href);
    onClose();
  }
</script>

<LkModal
  open={href !== null}
  title={isPath ? 'Открыть путь?' : 'Открыть ссылку?'}
  onClose={() => {
    copied = false;
    onClose();
  }}
>
  <p class="lead">
    {#if isPath}Эта ссылка указывает на сетевую папку или файл. Адрес:{:else}Ссылка ведёт по адресу:{/if}
  </p>
  <p class="addr">{href}</p>
  {#snippet footer()}
    <LkButton variant="secondary" onclick={onClose}>Отмена</LkButton>
    {#if isPath}
      <LkButton variant="secondary" onclick={copy}
        >{copied ? 'Скопировано' : 'Скопировать путь'}</LkButton
      >
      {#if host.openPath}
        <LkButton variant="primary" onclick={openPath}
          >{host.openPathLabel ?? 'Открыть в Проводнике'}</LkButton
        >
      {/if}
    {:else if kind !== 'bad'}
      <LkButton variant="primary" onclick={openWeb}>Открыть</LkButton>
    {/if}
  {/snippet}
</LkModal>

<style>
  .lead {
    margin: 0 0 8px;
    color: var(--lk-text-2);
    font-size: 14px;
  }

  .addr {
    margin: 0;
    padding: 8px 12px;
    background: var(--lk-sunken);
    border-radius: var(--lk-radius-md);
    color: var(--lk-text);
    font-size: 14px;
    overflow-wrap: anywhere;
    user-select: all;
  }
</style>
