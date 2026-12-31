<script lang="ts">
  import { tick } from 'svelte';
  import Icon from '@trackly/link-design/Icon.svelte';
  import { iconName } from '@trackly/link-design/icons';
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import LkCallout from '@trackly/link-design/LkCallout.svelte';
  import LkConfirm from '@trackly/link-design/LkConfirm.svelte';
  import { getChatHost } from '@trackly/chat/host';
  import { fullDateTitle, happenedAt } from '@trackly/chat/policies/dates';
  import { repairs, requests } from '@trackly/requests/api';
  import { canCancelRequest } from '@trackly/requests/cancelPolicy';
  import { statusView } from '@trackly/requests/chat/stateBar';
  import { requestsFeed } from '@trackly/requests/feed.svelte';
  import { getRequestsHost } from '@trackly/requests/host';
  import { isActiveStatus, requestStatusLabel, requestStatusTone } from '@trackly/requests/labels';
  import type { RepairVisitDto, RequestDto } from '@trackly/requests/types';
  import { parseAppError } from '@trackly/transport/errors';
  import { linkStore } from '../../lib/linkState';
  import { linkUserId } from '../../lib/linkUser.svelte';
  import { requestCard, rereadRequest, takeRequest } from '../../lib/requestCard.svelte';
  import { currentTab } from '../../lib/requestsNav.svelte';
  import LkAttachments from './LkAttachments.svelte';
  import RequestHistory from './RequestHistory.svelte';

  // «Информация» (Фаза 57, D-23, D-24, UI-SPEC §3.3, §3.4). Все значения - текстовые узлы.
  let { request }: { request: RequestDto } = $props();

  let files = $state<LkAttachments>();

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
  const offline = $derived($linkStore.state.kind === 'offline');
  const handledInTrackly = $derived(
    requestsFeed.role !== 'employee' && isActiveStatus(request.status),
  );
  const canCancel = $derived(
    canCancelRequest({ request, repairState: repair, userId: linkUserId() }),
  );
  const processed = $derived(request.status === 'completed' || request.status === 'rejected');
  /** Новые сверху. */
  const visits = $derived([...(repair?.visits ?? [])].sort((a, b) => b.seq - a.seq));

  /** Дата захода хранится полуночью UTC: местное время сдвинуло бы её на сутки. */
  function visitDate(utcSec: number | null): string {
    if (utcSec === null) return '—';
    const [y, m, d] = new Date(utcSec * 1000).toISOString().slice(0, 10).split('-');
    return `${d}.${m}.${y}`;
  }
  const visitLine = (v: RepairVisitDto): string =>
    `${v.servicePlacePath ?? '—'} · ушло ${visitDate(v.sentAtUtc)} · вернулось ${visitDate(v.returnedAtUtc)}`;

  /** Отказы, после которых у заявки уже другое состояние: сервер проверяет статус раньше версии. */
  const CHANGED = ['OPTIMISTIC_LOCK_MISMATCH', 'CONFLICT', 'VALIDATION'];
  /** Заявка, какой её видели, нажимая кнопку: изменённую за это время сервер не отменит. */
  let asked = $state.raw<RequestDto | null>(null);
  let box = $state<HTMLElement | null>(null);

  async function cancelRequest(): Promise<void> {
    if (asked === null) return;
    const { id, version, requestType } = asked;
    const me = linkUserId();
    let failure: string | null = null;
    try {
      if (requestType === 'repair') {
        const result = await repairs.cancelByAuthor({ requestId: id, version });
        if (linkUserId() === me) takeRequest(result.request, result.state);
      } else {
        const result = await requests.cancel(id, version);
        if (linkUserId() === me) takeRequest(result, null);
      }
    } catch (e) {
      failure = CHANGED.includes(parseAppError(e).code)
        ? 'Заявка уже изменилась. Проверьте её состояние и повторите.'
        : 'Не удалось отменить заявку. Повторите попытку.';
    }
    if (linkUserId() !== me) return;
    asked = null;
    getRequestsHost().toast(failure === null ? 'success' : 'error', failure ?? 'Заявка отменена');
    if (failure !== null) await rereadRequest();
    await tick();
    // Кнопки больше нет: фокус остаётся в карточке.
    if (box !== null && document.activeElement === document.body)
      document.getElementById('request-tab-info')?.focus();
  }
</script>

{#snippet field(label: string, value: string | null | undefined, wide = false)}
  {#if value?.trim()}
    <div class:wide>
      <dt>{label}</dt>
      <dd>{value.trim()}</dd>
    </div>
  {/if}
{/snippet}

<div class="scroll" bind:this={box}>
  <div class="content">
    {#if handledInTrackly || canCancel}
      <div class="acts">
        {#if handledInTrackly}
          <LkCallout tone="info" align="center">Обработка заявки пока в Trackly</LkCallout>
        {/if}
        {#if canCancel}
          <div class="cancel">
            <LkButton
              disabled={offline}
              title={offline ? 'Нет связи с сервером' : undefined}
              onclick={() => (asked = request)}>Отменить заявку</LkButton
            >
          </div>
        {/if}
      </div>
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

    {#if visits.length > 0}
      <section>
        <h3>Заходы в сервис{visits.length > 1 ? ` (${visits.length})` : ''}</h3>
        {#each visits as visit (visit.id)}
          {@const back = visit.returnedAtUtc !== null}
          <article aria-label="Заход {visit.seq}">
            <header>
              <span>Заход {visit.seq} · Акт № {visit.actNumber}</span>
              <span class="where {back ? 'success' : 'warning'}">
                {back ? 'Возвращён' : 'В сервисе'}
              </span>
            </header>
            <div class="route">{visitLine(visit)}</div>
            <dl>
              {@render field('Неисправность', visit.faultDescription)}
              {@render field('Выполнено', visit.worksDone)}
              {@render field('Стоимость', visit.costDisplay)}
              <div>
                <dt>Скан результатов</dt>
                <dd>
                  {#if visit.scanCount > 0}
                    <button type="button" onclick={() => files?.reveal()}>
                      есть ({visit.scanCount})
                    </button>
                  {:else}нет{/if}
                </dd>
              </div>
            </dl>
          </article>
        {/each}
      </section>
    {/if}

    <LkAttachments requestId={request.id} bind:this={files} />
    <RequestHistory onfile={(id) => files?.open(id)} />
  </div>
</div>

{#if asked}
  <LkConfirm
    open={currentTab() === 'requests'}
    title="Отменить заявку?"
    text="Заявка будет отменена. Чтобы продолжить работу с этим запросом, потребуется создать новую заявку."
    confirmLabel="Отменить заявку"
    cancelLabel="Не отменять"
    danger
    onconfirm={cancelRequest}
    oncancel={() => (asked = null)}
  />
{/if}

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

  .acts {
    display: grid;
    gap: var(--lk-space-2);
  }

  .cancel {
    display: flex;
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

  section {
    display: grid;
    gap: var(--lk-space-2);
  }

  h3 {
    margin: 0;
    font-size: var(--lk-fs-body);
    font-weight: 600;
  }

  article {
    display: grid;
    gap: var(--lk-space-2);
    padding: var(--lk-space-4);
    border: 1px solid var(--lk-border);
    border-radius: var(--lk-radius-md);
  }

  header {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--lk-space-2);
    font-weight: 600;
    overflow-wrap: anywhere;
  }

  .where {
    flex: none;
    font-size: var(--lk-fs-caption);
  }

  button {
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--lk-accent-text);
    font: inherit;
    cursor: pointer;

    &:hover {
      text-decoration: underline;
    }

    &:focus-visible {
      outline: 2px solid var(--lk-focus);
      outline-offset: 1px;
      border-radius: var(--lk-radius-sm);
    }
  }

  .route {
    font-size: var(--lk-fs-caption);
    line-height: 16px;
    color: var(--lk-text-2);
    overflow-wrap: anywhere;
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
