<script lang="ts">
  // Вкладка «Компьютеры» (фаза 44-30, перепись 45.1-14): реестр компьютеров Link, действия строки
  // в меню «⋮» (и по правому клику). Modal подтверждений живёт в LinkPage (не внутри <td>: Modal
  // наследует white-space/text-align ячейки); здесь только колбэки. Решения (состав меню, строка
  // состояния, сортировка, счётчики) принимает computersView.ts; формулы недоступности
  // «Обновить сейчас» здесь нет, читается updateNowBlock сервера.
  import ActionMenu from '@trackly/kit/components/ActionMenu.svelte';
  import Badge from '@trackly/kit/components/Badge.svelte';
  import Button from '@trackly/kit/components/Button.svelte';
  import Checkbox from '@trackly/kit/components/Checkbox.svelte';
  import Spinner from '@trackly/kit/components/Spinner.svelte';
  import TableRow from '@trackly/kit/components/TableRow.svelte';
  import { formatDateTimeShort } from '@trackly/kit/utils/date';
  import Table from '$lib/components/Table.svelte';
  import type { LinkDeviceRowDto } from '../../bindings';
  import {
    laggingTargets,
    menuModel,
    REASON,
    sortRows,
    staleTargets,
    statusLine,
    versionTooltip,
    type MenuItem,
  } from './computersView';

  interface Props {
    computers: LinkDeviceRowDto[];
    loading: boolean;
    error: boolean;
    focusDeviceId: string | null;
    onBan: (deviceId: string, hostname: string) => void;
    onAllow: (deviceId: string, hostname: string) => void;
    /** Колбэки ниже подключает LinkPage (план 12); без колбэка пункт меню не показывается. */
    onPin?: (deviceId: string, hostname: string, pinned: boolean) => void | Promise<void>;
    onUpdateNow?: (deviceId: string, hostname: string) => void | Promise<void>;
    onUpdateLagging?: (targets: LinkDeviceRowDto[]) => void;
    onHide?: (deviceId: string, hostname: string) => void | Promise<void>;
    onShow?: (deviceId: string, hostname: string) => void | Promise<void>;
    onDelete?: (deviceId: string, hostname: string) => void;
    onDeleteStale?: (targets: LinkDeviceRowDto[]) => void;
    onMemberToggle?: (deviceId: string, hostname: string, inTest: boolean) => void | Promise<void>;
  }

  const {
    computers,
    loading,
    error,
    focusDeviceId,
    onBan,
    onAllow,
    onPin,
    onUpdateNow,
    onUpdateLagging,
    onHide,
    onShow,
    onDelete,
    onDeleteStale,
    onMemberToggle,
  }: Props = $props();

  let onlyPending = $state(false);
  let showHidden = $state(false);

  const isWindows = (r: LinkDeviceRowDto) => r.os.toLowerCase().includes('windows');
  const isPending = (r: LinkDeviceRowDto) =>
    isWindows(r) && !!r.targetVersion && r.clientVersion !== r.targetVersion;
  const nameOf = (r: LinkDeviceRowDto) => r.hostname || r.deviceId;

  const notHidden = $derived(computers.filter((r) => !r.hidden));
  const hiddenCount = $derived(computers.length - notHidden.length);
  const pendingCount = $derived(notHidden.filter((r) => !r.banned && isPending(r)).length);
  const lagging = $derived(laggingTargets(computers));
  const stale = $derived(staleTargets(computers));
  const visible = $derived.by(() => {
    let rows = showHidden ? computers : notHidden;
    if (onlyPending) rows = rows.filter((r) => !r.banned && isPending(r));
    return sortRows(rows);
  });

  let root = $state<HTMLElement | null>(null);
  const menus: Record<string, ReturnType<typeof ActionMenu> | undefined> = {};

  // Переход к скрытой строке включает «Показывать скрытые» и выключает «Только ожидающие».
  $effect(() => {
    if (!focusDeviceId) return;
    const target = computers.find((r) => r.deviceId === focusDeviceId);
    if (!target) return;
    if (target.hidden) showHidden = true;
    onlyPending = false;
  });

  $effect(() => {
    if (!focusDeviceId || !root || visible.length === 0) return;
    const el = [...root.querySelectorAll<HTMLElement>('[data-device-id]')].find(
      (n) => n.dataset.deviceId === focusDeviceId,
    );
    el?.closest('tr')?.scrollIntoView({ block: 'nearest' });
  });

  function run(row: LinkDeviceRowDto, item: MenuItem) {
    if (item.disabledReason) return;
    const id = row.deviceId;
    const name = nameOf(row);
    switch (item.key) {
      case 'update_now':
        void onUpdateNow?.(id, name);
        break;
      case 'pin_stable':
        void onPin?.(id, name, true);
        break;
      case 'unpin':
        void onPin?.(id, name, false);
        break;
      case 'test_add':
        void onMemberToggle?.(id, name, true);
        break;
      case 'test_remove':
        void onMemberToggle?.(id, name, false);
        break;
      case 'hide':
        void onHide?.(id, name);
        break;
      case 'show':
        void onShow?.(id, name);
        break;
      case 'ban':
        onBan(id, name);
        break;
      case 'allow':
        onAllow(id, name);
        break;
      case 'delete':
        onDelete?.(id, name);
        break;
    }
  }

  /** Пункт показывается, только если подключён его колбэк. */
  function hasHandler(item: MenuItem): boolean {
    switch (item.key) {
      case 'update_now':
        return !!onUpdateNow;
      case 'pin_stable':
      case 'unpin':
        return !!onPin;
      case 'test_add':
      case 'test_remove':
        return !!onMemberToggle;
      case 'hide':
        return !!onHide;
      case 'show':
        return !!onShow;
      case 'delete':
        return !!onDelete;
      default:
        return true;
    }
  }

  function items(row: LinkDeviceRowDto): MenuItem[] {
    const list = menuModel(row).filter(hasHandler);
    // Разделитель у первого пункта не нужен, если пропущенные группы стояли перед ним.
    return list.map((it, i) => ({ ...it, separatorBefore: i > 0 && it.separatorBefore }));
  }

  function onRowContextMenu(e: MouseEvent, id: string) {
    e.preventDefault();
    menus[id]?.openAt(e.clientX, e.clientY);
  }

  function regTitle(r: LinkDeviceRowDto): string {
    const via =
      r.enrolledViaInviteId !== null
        ? `Подключён по коду № ${r.enrolledViaInviteId}`
        : 'Подключён без кода';
    return `${via}\nЗарегистрирован ${formatDateTimeShort(r.firstSeenAt)}`;
  }
</script>

{#snippet head()}
  <th>Компьютер</th>
  <th>Канал</th>
  <th>Версия</th>
  <th>Последний пользователь</th>
  <th>Был в сети</th>
  <th>Статус</th>
  <th class="th-actions"></th>
{/snippet}

<div bind:this={root}>
  {#if loading && computers.length === 0}
    <div class="center"><Spinner /></div>
  {:else if error && computers.length === 0}
    <p class="error-text" role="alert">Не удалось загрузить компьютеры Link. Обновите страницу.</p>
  {:else if computers.length === 0}
    <div class="empty">
      <p class="empty-title">Компьютеров пока нет</p>
      <p class="empty-text">Они появятся после ввода кода приглашения.</p>
    </div>
  {:else}
    <div class="panel">
      <div class="panel-left">
        <Checkbox bind:checked={onlyPending}>
          Только ожидающие обновления ({pendingCount})
        </Checkbox>
        {#if hiddenCount > 0}
          <Checkbox bind:checked={showHidden}>Показывать скрытые ({hiddenCount})</Checkbox>
        {/if}
      </div>
      <div class="panel-right">
        {#if onUpdateLagging}
          <Button
            variant="secondary"
            size="sm"
            disabled={lagging.length === 0}
            title={lagging.length === 0 ? REASON.laggingNone : undefined}
            onclick={() => onUpdateLagging?.(lagging)}
          >
            Обновить все отстающие ({lagging.length})
          </Button>
        {/if}
        {#if onDeleteStale && stale.length > 0}
          <span class="danger-action">
            <Button variant="ghost" size="sm" onclick={() => onDeleteStale?.(stale)}>
              Удалить устаревшие ({stale.length})
            </Button>
          </span>
        {/if}
      </div>
    </div>
    {#if visible.length === 0}
      <p class="empty-text">
        {#if onlyPending}
          Все компьютеры на назначенных версиях.
        {:else}
          Все компьютеры скрыты. Включите «Показывать скрытые», чтобы их увидеть.
        {/if}
      </p>
    {:else}
      <Table columns={7} {head}>
        {#each visible as row (row.deviceId)}
          {@const muted = row.stale || row.hidden}
          {@const line = statusLine(row)}
          {@const menuItemsList = items(row)}
          <TableRow
            selected={row.deviceId === focusDeviceId}
            oncontextmenu={(e: MouseEvent) => onRowContextMenu(e, row.deviceId)}
          >
            <td data-device-id={row.deviceId} class:muted title={regTitle(row)}>
              {#if row.hostname}
                <span class="tr-mono">{row.hostname}</span>
              {:else}
                <span class="caption tr-mono">{row.deviceId}</span>
              {/if}
              <div class="caption">{row.os} {row.arch}</div>
            </td>
            <td class:muted>
              {#if row.channel === 'test'}
                <div class="channel-test">Тестовый</div>
              {:else if row.channel === 'stable'}
                <div class="channel-stable">Стабильный</div>
              {:else}
                —
              {/if}
              {#if row.channel && row.channelSource}
                <div class="caption">
                  {row.channelSource === 'device' ? 'по компьютеру' : 'по пользователю'}
                </div>
              {/if}
            </td>
            <td class:muted>
              <div title={versionTooltip(row, formatDateTimeShort)}>
                {#if !isWindows(row)}
                  <div>{row.clientVersion || '—'}</div>
                  <div class="caption">обновляется вручную</div>
                {:else if !row.clientVersion}
                  —
                {:else if row.targetVersion && row.targetVersion !== row.clientVersion}
                  <span class="tr-mono"
                    >{row.clientVersion}
                    <span class="behind">→ {row.targetVersion}</span></span
                  >
                {:else}
                  <span class="tr-mono">{row.clientVersion}</span>
                {/if}
                {#if line}
                  <div class="caption" class:state-error={line.tone === 'danger'}>{line.text}</div>
                {/if}
              </div>
            </td>
            <td class:muted>{row.lastUserFullName ?? '—'}</td>
            <td class:muted>
              {#if row.online}
                <span class="presence"
                  ><span class="presence-dot" aria-hidden="true"></span>в сети</span
                >
              {:else if row.lastSeenAt}
                {formatDateTimeShort(row.lastSeenAt)}
              {:else}
                —
              {/if}
            </td>
            <td>
              <div class="badges">
                {#if row.banned}
                  <Badge variant="destructive">Запрещён</Badge>
                {:else if row.hasActiveLogin}
                  <Badge variant="success">Есть вход</Badge>
                {:else}
                  <Badge variant="default">Нет входа</Badge>
                {/if}
                {#if row.stale}
                  <span title="Есть более новая установка с тем же именем компьютера">
                    <Badge variant="warning">Устарела</Badge>
                  </span>
                {/if}
                {#if row.hidden}
                  <Badge variant="default">Скрыт</Badge>
                {/if}
              </div>
            </td>
            <td class="actions">
              <ActionMenu
                variant="ghost-sm"
                label={'Действия с компьютером ' + nameOf(row)}
                bind:this={menus[row.deviceId]}
              >
                {#each menuItemsList as item (item.key)}
                  {#if item.separatorBefore}<hr />{/if}
                  <button
                    type="button"
                    role="menuitem"
                    class:menu-danger={item.danger}
                    aria-disabled={item.disabledReason ? 'true' : undefined}
                    title={item.disabledReason ?? undefined}
                    onclick={() => run(row, item)}
                  >
                    {item.label}
                  </button>
                {/each}
              </ActionMenu>
            </td>
          </TableRow>
        {/each}
      </Table>
    {/if}
  {/if}
</div>

<style lang="scss">
  .center {
    display: flex;
    justify-content: center;
    padding: var(--tr-space-2xl);
  }

  .caption {
    font-size: var(--tr-font-size-caption);
    color: var(--tr-text-secondary);
  }

  .error-text {
    margin: 0;
    font-size: var(--tr-font-size-body);
    color: var(--tr-danger-text);
  }

  .empty-title {
    margin: 0 0 var(--tr-space-2xs);
    font-size: var(--tr-font-size-body-strong);
    font-weight: var(--tr-font-weight-body-strong);
    color: var(--tr-text-primary);
  }

  .empty-text {
    margin: 0;
    font-size: var(--tr-font-size-body);
    color: var(--tr-text-secondary);
  }

  .panel {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--tr-space-sm) var(--tr-space-md);
    margin-bottom: var(--tr-space-sm);
  }

  .panel-left {
    display: flex;
    flex-wrap: wrap;
    gap: var(--tr-space-md);
  }

  .panel-right {
    display: flex;
    flex-wrap: wrap;
    gap: var(--tr-space-xs);
  }

  .channel-stable {
    color: var(--tr-text-secondary);
  }

  .channel-test,
  .behind {
    color: var(--tr-warning-text);
  }

  .state-error {
    color: var(--tr-danger-text);
  }

  .presence {
    display: inline-flex;
    align-items: center;
    gap: var(--tr-space-2xs);
    color: var(--tr-success-text);
  }

  .presence-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--tr-success);
  }

  .badges {
    display: flex;
    flex-wrap: wrap;
    gap: var(--tr-space-2xs);
  }

  // Приглушение устаревших и скрытых строк цветом текста (не opacity, не класс на <tr>).
  td.muted {
    color: var(--tr-text-secondary);

    .caption {
      color: var(--tr-text-tertiary);
    }
  }

  .actions {
    text-align: right;
    white-space: nowrap;
  }

  .danger-action :global(.btn) {
    color: var(--tr-danger-text);
  }
</style>
