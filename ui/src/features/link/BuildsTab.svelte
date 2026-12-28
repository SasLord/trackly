<script lang="ts">
  // Вкладка «Сборки» (фаза 45-15, D-16, UI-SPEC §6-§9, §11): каналы, загруженные
  // сборки, участники тестового канала. Modal здесь нет: назначение и загрузку
  // рендерит LinkPage (Modal наследует стили ячейки таблицы), вкладка только зовёт колбэки.
  import ActionMenu from '@trackly/kit/components/ActionMenu.svelte';
  import Badge from '@trackly/kit/components/Badge.svelte';
  import Button from '@trackly/kit/components/Button.svelte';
  import Spinner from '@trackly/kit/components/Spinner.svelte';
  import TableRow from '@trackly/kit/components/TableRow.svelte';
  import { formatDateTimeShort } from '@trackly/kit/utils/date';
  import { formatFileSize } from '@trackly/kit/utils/formatFileSize';
  import Table from '$lib/components/Table.svelte';
  import type { LinkBuildDto, LinkDeviceRowDto, LinkTestMemberDto } from '../../bindings';
  import TestMembers from './TestMembers.svelte';

  interface UserOption {
    id: number;
    fullName: string;
    login: string;
  }

  interface Props {
    builds: LinkBuildDto[];
    members: LinkTestMemberDto[];
    computers: LinkDeviceRowDto[];
    searchUsers: (query: string, limit: number) => Promise<UserOption[]>;
    loading: boolean;
    error: boolean;
    onAssign: (channel: 'stable' | 'test', preselectBuildId: number | null) => void;
    onUnassignTest: () => void;
    onDownload: (buildId: number | null) => void;
    onDelete: (build: LinkBuildDto) => void;
    onAddMember: (kind: 'device' | 'user', subjectId: string, name: string) => void | Promise<void>;
    onRemoveMember: (member: LinkTestMemberDto) => void | Promise<void>;
  }

  const {
    builds,
    members,
    computers,
    searchUsers,
    loading,
    error,
    onAssign,
    onUnassignTest,
    onDownload,
    onDelete,
    onAddMember,
    onRemoveMember,
  }: Props = $props();

  function versionParts(v: string): number[] {
    return v.split('.').map((p) => Number.parseInt(p, 10) || 0);
  }

  function compareVersions(a: string, b: string): number {
    const pa = versionParts(a);
    const pb = versionParts(b);
    for (let i = 0; i < Math.max(pa.length, pb.length); i++) {
      const d = (pa[i] ?? 0) - (pb[i] ?? 0);
      if (d !== 0) return d;
    }
    return 0;
  }

  const sorted = $derived([...builds].sort((a, b) => compareVersions(b.version, a.version)));
  const stable = $derived(builds.find((b) => b.isStable) ?? null);
  const test = $derived(builds.find((b) => b.isTest) ?? null);

  const windows = $derived(computers.filter((c) => c.os.toLowerCase().includes('windows')));
  const stableClients = $derived(windows.filter((c) => c.channel === 'stable'));
  const testClients = $derived(windows.filter((c) => c.channel === 'test'));
  const stableOnVersion = $derived(
    stable ? stableClients.filter((c) => c.clientVersion === stable.version).length : 0,
  );
  const testUsers = $derived(members.filter((m) => m.kind === 'user').length);
  const testDevices = $derived(members.filter((m) => m.kind === 'device').length);
</script>

{#snippet head()}
  <th>Версия</th>
  <th>Каналы</th>
  <th>Загружена</th>
  <th>Загрузил</th>
  <th>Размер</th>
  <th>SHA-256</th>
  <th class="th-actions"></th>
{/snippet}

<div class="builds-tab">
  {#if loading}
    <div class="center"><Spinner /></div>
  {:else if error}
    <p class="error-text" role="alert">Не удалось загрузить сборки Link. Обновите страницу.</p>
  {:else}
    <section>
      <h2 class="section-title">Каналы</h2>
      <div class="channels">
        <div class="card">
          <div class="card-title">Стабильный</div>
          {#if stable}
            <div class="tr-mono">{stable.version}</div>
            <div class="caption">Загружена {formatDateTimeShort(stable.uploadedAt)}</div>
          {:else}
            <div class="muted">Сборка не назначена</div>
            <div class="caption">Клиенты не обновляются, пока вы не назначите сборку.</div>
          {/if}
          <div class="caption">
            Клиентов: {stableClients.length} · на этой версии: {stableOnVersion}
          </div>
          <div class="card-actions">
            <Button
              variant="secondary"
              size="sm"
              disabled={builds.length === 0}
              title={builds.length === 0 ? 'Сначала загрузите сборку' : undefined}
              onclick={() => onAssign('stable', stable?.id ?? null)}
            >
              Назначить сборку…
            </Button>
            {#if stable}
              <Button variant="secondary" size="sm" onclick={() => onDownload(null)}>
                Скачать установщик
              </Button>
            {/if}
          </div>
        </div>

        <div class="card">
          <div class="card-title">Тестовый</div>
          {#if test}
            <div class="tr-mono">{test.version}</div>
            <div class="caption">Загружена {formatDateTimeShort(test.uploadedAt)}</div>
          {:else}
            <div class="muted">Сборка не назначена</div>
            <div class="caption">
              {#if stable}
                Участники получают стабильную сборку ({stable.version}).
              {:else}
                Участники получают стабильную сборку, когда она будет назначена.
              {/if}
            </div>
          {/if}
          <div class="caption">
            Участников: {testUsers} пользователей, {testDevices} компьютеров · клиентов: {testClients.length}
          </div>
          <div class="card-actions">
            <Button
              variant="secondary"
              size="sm"
              disabled={builds.length === 0}
              title={builds.length === 0 ? 'Сначала загрузите сборку' : undefined}
              onclick={() => onAssign('test', test?.id ?? null)}
            >
              Назначить сборку…
            </Button>
            {#if test}
              <Button variant="ghost" size="sm" onclick={() => onUnassignTest()}>
                Снять сборку
              </Button>
            {/if}
          </div>
        </div>
      </div>
    </section>

    <section>
      <h2 class="section-title">Загруженные сборки</h2>
      {#if sorted.length === 0}
        <div class="empty">
          <p class="empty-title">Сборок пока нет</p>
          <p class="empty-text">
            Скачайте установщик, файл описания и подпись из релиза Link на GitHub и нажмите
            «Загрузить сборку».
          </p>
        </div>
      {:else}
        <Table columns={7} {head}>
          {#each sorted as b (b.id)}
            <TableRow>
              <td><span class="tr-mono">{b.version}</span></td>
              <td>
                {#if b.isStable || b.isTest}
                  <span class="badges">
                    {#if b.isStable}<Badge variant="success">Стабильный</Badge>{/if}
                    {#if b.isTest}<Badge variant="warning">Тестовый</Badge>{/if}
                  </span>
                {:else}
                  <span class="tertiary">—</span>
                {/if}
              </td>
              <td>{formatDateTimeShort(b.uploadedAt)}</td>
              <td>{b.uploadedByName ?? '—'}</td>
              <td>{formatFileSize(b.size)}</td>
              <td>
                <span class="tr-mono hash" title={b.sha256}>{b.sha256.slice(0, 12)}</span>
              </td>
              <td class="actions">
                <ActionMenu variant="ghost-sm" label={`Действия со сборкой ${b.version}`}>
                  {#if !b.isStable}
                    <button type="button" role="menuitem" onclick={() => onAssign('stable', b.id)}>
                      Назначить стабильному…
                    </button>
                  {/if}
                  {#if !b.isTest}
                    <button type="button" role="menuitem" onclick={() => onAssign('test', b.id)}>
                      Назначить тестовому…
                    </button>
                  {/if}
                  <button type="button" role="menuitem" onclick={() => onDownload(b.id)}>
                    Скачать установщик
                  </button>
                  <!-- Назначенную каналу сборку удалить нельзя (55.4 D-09): причина видна сразу. -->
                  <button
                    type="button"
                    role="menuitem"
                    disabled={b.isStable || b.isTest}
                    onclick={() => onDelete(b)}
                  >
                    {b.isStable || b.isTest
                      ? 'Удалить нельзя: назначена каналу'
                      : 'Удалить сборку…'}
                  </button>
                </ActionMenu>
              </td>
            </TableRow>
          {/each}
        </Table>
      {/if}
    </section>

    <section>
      <h2 class="section-title">Участники тестового канала</h2>
      <TestMembers
        {members}
        {computers}
        {searchUsers}
        onAdd={onAddMember}
        onRemove={onRemoveMember}
      />
    </section>
  {/if}
</div>

<style lang="scss">
  .builds-tab {
    display: flex;
    flex-direction: column;
    gap: var(--tr-space-2xl);
  }

  .center {
    display: flex;
    justify-content: center;
    padding: var(--tr-space-2xl);
  }

  .section-title {
    margin: 0 0 var(--tr-space-sm);
    font-size: var(--tr-font-size-body-strong);
    font-weight: var(--tr-font-weight-body-strong);
    color: var(--tr-text-primary);
  }

  .channels {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--tr-space-md);
  }

  @media (max-width: 720px) {
    .channels {
      grid-template-columns: 1fr;
    }
  }

  .card {
    display: flex;
    flex-direction: column;
    gap: var(--tr-space-2xs);
    padding: var(--tr-space-md);
    background: var(--tr-surface);
    border: 1px solid var(--tr-border);
    border-radius: var(--tr-radius-md);
    font-size: var(--tr-font-size-body);
    color: var(--tr-text-primary);
  }

  .card-title {
    font-size: var(--tr-font-size-body-strong);
    font-weight: var(--tr-font-weight-body-strong);
  }

  .card-actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--tr-space-xs);
    margin-top: var(--tr-space-xs);
  }

  .caption {
    font-size: var(--tr-font-size-caption);
    color: var(--tr-text-secondary);
  }

  .muted {
    color: var(--tr-text-secondary);
  }

  .tertiary {
    color: var(--tr-text-tertiary);
  }

  .badges {
    display: inline-flex;
    gap: var(--tr-space-2xs);
  }

  .hash {
    font-size: var(--tr-font-size-caption);
    user-select: text;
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

  .actions {
    text-align: right;
    white-space: nowrap;
  }
</style>
