<script lang="ts">
  import Icon from '@trackly/link-design/Icon.svelte';
  import { iconName } from '@trackly/link-design/icons';
  import LkCallout from '@trackly/link-design/LkCallout.svelte';
  import { getChatHost } from '@trackly/chat/host';
  import { fullDateTitle, happenedAt } from '@trackly/chat/policies/dates';
  import { statusView } from '@trackly/requests/chat/stateBar';
  import { requestsFeed } from '@trackly/requests/feed.svelte';
  import { isActiveStatus, requestStatusLabel, requestStatusTone } from '@trackly/requests/labels';
  import type { RequestDto } from '@trackly/requests/types';
  import { requestCard } from '../../lib/requestCard.svelte';

  // «Информация» (Фаза 57, D-23, D-24, UI-SPEC §3.3, §3.4). Все значения - текстовые узлы.
  let { request }: { request: RequestDto } = $props();

  const type = $derived(request.requestType);
  const repair = $derived(requestCard.repair);
  const hasDevice = $derived(type === 'repair' && request.printerDeviceId !== null);
  const device = $derived.by(() => {
    if (!hasDevice) return 'Не указано';
    const name = repair?.deviceName ?? request.printerName;
    if (!name) return '—';
    const inv = repair?.deviceInventoryNo;
    const extra = [inv ? `инв. № ${inv}` : null, repair?.deviceTypeName].filter(Boolean);
    return extra.length > 0 ? `${name} (${extra.join(', ')})` : name;
  });
  const processed = $derived(request.status === 'completed' || request.status === 'rejected');
</script>

{#snippet field(label: string, value: string | null | undefined, wide = false)}
  {#if value?.trim()}
    <div class:wide>
      <dt>{label}</dt>
      <dd>{value.trim()}</dd>
    </div>
  {/if}
{/snippet}

<div class="scroll">
  <div class="content">
    {#if requestsFeed.role !== 'employee' && isActiveStatus(request.status)}
      <LkCallout tone="info">Обработка заявки пока в Trackly</LkCallout>
    {/if}

    <dl>
      <div>
        <dt>Статус</dt>
        <dd class="status {requestStatusTone(request.status)}">
          <Icon name={iconName(statusView(request.status).icon)} size={16} />
          {requestStatusLabel(request.status)}
        </dd>
      </div>
      {@render field('Автор', request.requesterName?.trim() || '—')}
      <div>
        <dt>Создана</dt>
        <dd title={fullDateTitle(request.createdAtUtc)}>
          {happenedAt(request.createdAtUtc, getChatHost().now())}
        </dd>
      </div>
      {#if type === 'cartridge_replace'}
        {@render field('Принтер', request.printerName?.trim() || '—')}
        {@render field('Комментарий', request.description, true)}
      {:else}
        {#if type === 'repair'}
          {@render field('Устройство', device)}
          {#if hasDevice}
            {@render field('Статус устройства', repair?.deviceStatusName)}
            {@render field('Место', repair?.currentPlacePath)}
          {/if}
        {/if}
        {@render field('Категория', request.categoryName)}
        {@render field('Описание', request.description, true)}
      {/if}
      {#if processed}
        {@render field('Комментарий специалиста', request.resolutionNotes, true)}
      {/if}
    </dl>
  </div>
</div>

<style lang="scss">
  .scroll {
    flex: 1;
    min-height: 0;
    overflow: auto;
    scrollbar-width: thin;
    padding: var(--lk-space-4);
    container-type: inline-size;
  }

  .content {
    display: grid;
    gap: var(--lk-space-5);
    /* 760px вместе с полями. */
    max-width: 728px;
  }

  dl {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--lk-space-4);
    margin: 0;
  }

  @container (min-width: 560px) {
    dl {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }

    .wide {
      grid-column: 1 / -1;
    }
  }

  dt {
    font-size: var(--lk-fs-caption);
    line-height: 16px;
    color: var(--lk-text-2);
  }

  dd {
    margin: 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .status {
    display: flex;
    align-items: center;
    gap: var(--lk-space-1);
    font-weight: 600;
    white-space: normal;
  }

  .info {
    color: var(--lk-info-text);
  }

  .warning {
    color: var(--lk-warning-text);
  }

  .success {
    color: var(--lk-success-text);
  }

  .danger {
    color: var(--lk-danger-text);
  }

  .muted {
    color: var(--lk-text-2);
  }
</style>
