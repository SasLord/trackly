<script lang="ts">
  // Вкладка «Компьютеры» (фаза 44-30, G-3): реестр всех компьютеров Link с запретом и
  // разрешением в любой момент. Modal подтверждения запрета живёт в LinkPage (не внутри
  // <td>: Modal наследует white-space/text-align ячейки); здесь только колбэки.
  import Badge from '@trackly/kit/components/Badge.svelte';
  import Button from '@trackly/kit/components/Button.svelte';
  import Checkbox from '@trackly/kit/components/Checkbox.svelte';
  import Spinner from '@trackly/kit/components/Spinner.svelte';
  import TableRow from '@trackly/kit/components/TableRow.svelte';
  import { formatDateTimeShort } from '@trackly/kit/utils/date';
  import Table from '$lib/components/Table.svelte';
  import type { LinkDeviceRowDto } from '../../bindings';

  interface Props {
    computers: LinkDeviceRowDto[];
    loading: boolean;
    error: boolean;
    focusDeviceId: string | null;
    allowingId: string | null;
    onBan: (deviceId: string, hostname: string) => void;
    onAllow: (deviceId: string, hostname: string) => void;
    /** Подключается в LinkPage планом 45-16; без колбэка действие закрепления скрыто. */
    onPin?: (deviceId: string, hostname: string, pinned: boolean) => void | Promise<void>;
  }

  const { computers, loading, error, focusDeviceId, allowingId, onBan, onAllow, onPin }: Props =
    $props();

  let onlyPending = $state(false);

  const isWindows = (r: LinkDeviceRowDto) => r.os.toLowerCase().includes('windows');
  const isPending = (r: LinkDeviceRowDto) =>
    isWindows(r) && !!r.targetVersion && r.clientVersion !== r.targetVersion;
  const pendingCount = $derived(computers.filter(isPending).length);
  const visible = $derived(onlyPending ? computers.filter(isPending) : computers);

  let root = $state<HTMLElement | null>(null);

  $effect(() => {
    if (!focusDeviceId || !root || computers.length === 0) return;
    const el = [...root.querySelectorAll<HTMLElement>('[data-device-id]')].find(
      (n) => n.dataset.deviceId === focusDeviceId,
    );
    el?.closest('tr')?.scrollIntoView({ block: 'nearest' });
  });
</script>

{#snippet head()}
  <th>Компьютер</th>
  <th>Система</th>
  <th>Канал</th>
  <th>Версия</th>
  <th>Последний пользователь</th>
  <th>Был в сети</th>
  <th>Подключён по коду</th>
  <th>Зарегистрирован</th>
  <th>Статус</th>
  <th class="th-actions"></th>
{/snippet}

<div bind:this={root}>
  {#if loading}
    <div class="center"><Spinner /></div>
  {:else if error}
    <p class="error-text" role="alert">Не удалось загрузить компьютеры Link. Обновите страницу.</p>
  {:else if computers.length === 0}
    <div class="empty">
      <p class="empty-title">Компьютеров пока нет</p>
      <p class="empty-text">Компьютеров пока нет. Они появятся после ввода кода приглашения.</p>
    </div>
  {:else}
    <div class="filter">
      <Checkbox bind:checked={onlyPending}>
        Только ожидающие обновления ({pendingCount})
      </Checkbox>
    </div>
    {#if visible.length === 0}
      <p class="empty-text">Все компьютеры на назначенных версиях.</p>
    {:else}
      <Table columns={10} {head}>
        {#each visible as row (row.deviceId)}
          <TableRow selected={row.deviceId === focusDeviceId}>
            <td data-device-id={row.deviceId}>
              {#if row.hostname}
                <span class="tr-mono">{row.hostname}</span>
              {:else}
                <span class="caption tr-mono">{row.deviceId}</span>
              {/if}
            </td>
            <td>{row.os} {row.arch}</td>
            <td>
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
            <td>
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
            </td>
            <td>{row.lastUserFullName ?? '—'}</td>
            <td>{row.lastSeenAt ? formatDateTimeShort(row.lastSeenAt) : '—'}</td>
            <td>{row.enrolledViaInviteId !== null ? `№ ${row.enrolledViaInviteId}` : '—'}</td>
            <td>{formatDateTimeShort(row.firstSeenAt)}</td>
            <td>
              {#if row.banned}
                <Badge variant="destructive">Запрещён</Badge>
              {:else if row.hasActiveLogin}
                <Badge variant="success">Есть вход</Badge>
              {:else}
                <Badge variant="default">Нет входа</Badge>
              {/if}
            </td>
            <td class="actions">
              {#if row.banned}
                <Button
                  variant="secondary"
                  size="sm"
                  loading={allowingId === row.deviceId}
                  onclick={() => onAllow(row.deviceId, row.hostname || row.deviceId)}
                >
                  Разрешить
                </Button>
              {:else}
                {#if isWindows(row)}
                  {@const name = row.hostname || row.deviceId}
                  {@const pinned = row.channel === 'stable' && row.channelSource === 'device'}
                  <Button
                    variant="ghost"
                    size="sm"
                    ariaLabel={pinned
                      ? `Снять закрепление ${name}`
                      : `Закрепить ${name} за стабильным каналом`}
                    onclick={() => void onPin?.(row.deviceId, name, !pinned)}
                  >
                    {pinned ? 'Снять закрепление' : 'Закрепить за стабильным'}
                  </Button>
                {/if}
                <span class="danger-action">
                  <Button
                    variant="ghost"
                    size="sm"
                    onclick={() => onBan(row.deviceId, row.hostname || row.deviceId)}
                  >
                    Запретить
                  </Button>
                </span>
              {/if}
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

  .filter {
    margin-bottom: var(--tr-space-sm);
  }

  .channel-stable {
    color: var(--tr-text-secondary);
  }

  .channel-test,
  .behind {
    color: var(--tr-warning-text);
  }

  .actions {
    text-align: right;
    white-space: nowrap;
  }

  .danger-action {
    margin-left: var(--tr-space-xs);
  }

  .danger-action :global(.btn) {
    color: var(--tr-danger-text);
  }
</style>
