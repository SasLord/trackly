<script lang="ts">
  // Секция «Участники тестового канала» (фаза 45-15, D-16, UI-SPEC §11): добавление
  // поиском через кастомный Dropdown combobox, «Убрать» без подтверждения.
  import Button from '@trackly/kit/components/Button.svelte';
  import Dropdown from '@trackly/kit/components/Dropdown.svelte';
  import TableRow from '@trackly/kit/components/TableRow.svelte';
  import { formatDateTimeShort } from '@trackly/kit/utils/date';
  import Table from '$lib/components/Table.svelte';
  import type { LinkDeviceRowDto, LinkTestMemberDto } from '../../bindings';

  interface UserOption {
    id: number;
    fullName: string;
    login: string;
  }

  interface Props {
    members: LinkTestMemberDto[];
    computers: LinkDeviceRowDto[];
    users: UserOption[];
    onAdd: (kind: 'device' | 'user', subjectId: string, name: string) => void | Promise<void>;
    onRemove: (m: LinkTestMemberDto) => void | Promise<void>;
  }

  const { members, computers, users, onAdd, onRemove }: Props = $props();

  let userQuery = $state('');
  let deviceQuery = $state('');

  const userMembers = $derived(members.filter((m) => m.kind === 'user'));
  const deviceMembers = $derived(members.filter((m) => m.kind === 'device'));

  const availableUsers = $derived.by(() => {
    const taken = new Set(userMembers.map((m) => m.subjectId));
    const q = userQuery.trim().toLowerCase();
    return users.filter(
      (u) =>
        !taken.has(String(u.id)) &&
        (q === '' || u.fullName.toLowerCase().includes(q) || u.login.toLowerCase().includes(q)),
    );
  });

  const availableComputers = $derived.by(() => {
    const taken = new Set(deviceMembers.map((m) => m.subjectId));
    const q = deviceQuery.trim().toLowerCase();
    return computers.filter(
      (c) =>
        !taken.has(c.deviceId) &&
        (q === '' ||
          c.hostname.toLowerCase().includes(q) ||
          (c.lastUserFullName ?? '').toLowerCase().includes(q)),
    );
  });

  const noMembers = () => [];
  const dateOnly = (s: number) => formatDateTimeShort(s).slice(0, 10);

  function pickUser(u: UserOption) {
    userQuery = '';
    void onAdd('user', String(u.id), u.fullName);
  }

  function pickComputer(c: LinkDeviceRowDto) {
    deviceQuery = '';
    void onAdd('device', c.deviceId, c.hostname || c.deviceId);
  }
</script>

{#snippet headUsers()}
  <th>Пользователь</th>
  <th>Добавлен</th>
  <th class="th-actions"></th>
{/snippet}

{#snippet headDevices()}
  <th>Компьютер</th>
  <th>Добавлен</th>
  <th class="th-actions"></th>
{/snippet}

<div class="members">
  <div class="col">
    <div class="col-title">Пользователи ({userMembers.length})</div>
    <div class="add-row">
      <Dropdown
        variant="combobox"
        flat={true}
        value={userQuery}
        placeholder="Найти пользователя…"
        loading={false}
        groups={availableUsers}
        getGroupId={(u: UserOption) => u.id}
        getGroupName={(u: UserOption) => u.fullName}
        getGroupMeta={(u: UserOption) => u.login}
        getGroupCount={() => 0}
        isGroupExpandable={() => false}
        onExpandGroup={noMembers}
        getMemberId={(u: UserOption) => u.id}
        getMemberName={(u: UserOption) => u.fullName}
        onSearch={() => {}}
        onQueryInput={(v) => (userQuery = v)}
        onPickGroup={pickUser}
        onPickMember={() => {}}
      />
    </div>
    {#if userMembers.length === 0}
      <p class="empty-text">Пользователей в тестовом канале нет.</p>
    {:else}
      <Table columns={3} head={headUsers}>
        {#each userMembers as m (m.subjectId)}
          <TableRow>
            <td>
              <div>{m.displayName}</div>
              {#if m.secondary}<div class="caption">{m.secondary}</div>{/if}
            </td>
            <td>{dateOnly(m.addedAt)}</td>
            <td class="actions">
              <span class="quiet-action">
                <Button
                  variant="ghost"
                  size="sm"
                  ariaLabel={`Убрать ${m.displayName} из тестового канала`}
                  onclick={() => void onRemove(m)}
                >
                  Убрать
                </Button>
              </span>
            </td>
          </TableRow>
        {/each}
      </Table>
    {/if}
  </div>

  <div class="col">
    <div class="col-title">Компьютеры ({deviceMembers.length})</div>
    <div class="add-row">
      <Dropdown
        variant="combobox"
        flat={true}
        value={deviceQuery}
        placeholder="Найти компьютер…"
        loading={false}
        groups={availableComputers}
        getGroupId={(c: LinkDeviceRowDto) => c.deviceId}
        getGroupName={(c: LinkDeviceRowDto) => c.hostname || c.deviceId}
        getGroupMeta={(c: LinkDeviceRowDto) => c.lastUserFullName ?? undefined}
        getGroupCount={() => 0}
        isGroupExpandable={() => false}
        onExpandGroup={noMembers}
        getMemberId={(c: LinkDeviceRowDto) => c.deviceId}
        getMemberName={(c: LinkDeviceRowDto) => c.hostname || c.deviceId}
        onSearch={() => {}}
        onQueryInput={(v) => (deviceQuery = v)}
        onPickGroup={pickComputer}
        onPickMember={() => {}}
      />
    </div>
    {#if deviceMembers.length === 0}
      <p class="empty-text">Компьютеров в тестовом канале нет.</p>
    {:else}
      <Table columns={3} head={headDevices}>
        {#each deviceMembers as m (m.subjectId)}
          <TableRow>
            <td><span class="tr-mono">{m.displayName}</span></td>
            <td>{dateOnly(m.addedAt)}</td>
            <td class="actions">
              <span class="quiet-action">
                <Button
                  variant="ghost"
                  size="sm"
                  ariaLabel={`Убрать ${m.displayName} из тестового канала`}
                  onclick={() => void onRemove(m)}
                >
                  Убрать
                </Button>
              </span>
            </td>
          </TableRow>
        {/each}
      </Table>
    {/if}
  </div>
</div>

<p class="hint">
  Если компьютер стоит в тестовом канале, на нём тестовая сборка у всех пользователей, включая
  RDS-сервер. Пользователь из списка получает тестовую сборку на компьютерах, где вошёл последним.
</p>

<style lang="scss">
  .members {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--tr-space-xl);
    align-items: start;
  }

  @media (max-width: 720px) {
    .members {
      grid-template-columns: 1fr;
    }
  }

  .col {
    min-width: 0;
  }

  .col-title {
    margin-bottom: var(--tr-space-xs);
    font-size: var(--tr-font-size-caption);
    color: var(--tr-text-secondary);
  }

  .add-row {
    margin-bottom: var(--tr-space-xs);
  }

  .caption {
    font-size: var(--tr-font-size-caption);
    color: var(--tr-text-secondary);
  }

  .empty-text {
    margin: 0;
    font-size: var(--tr-font-size-body);
    color: var(--tr-text-secondary);
  }

  .hint {
    margin: var(--tr-space-md) 0 0;
    font-size: var(--tr-font-size-caption);
    color: var(--tr-text-secondary);
  }

  .actions {
    text-align: right;
    white-space: nowrap;
  }

  .quiet-action :global(.btn) {
    color: var(--tr-text-secondary);
  }
</style>
