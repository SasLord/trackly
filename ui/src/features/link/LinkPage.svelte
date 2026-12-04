<script lang="ts">
  // Раздел «Link» (фаза 44, план 18; D-05, D-12, D-13): активные входы, запрещённые
  // компьютеры, коды приглашения. Только администратор (сайдбар + карта маршрутов +
  // серверная роль). Модалки — НА УРОВНЕ СТРАНИЦЫ (не внутри <td>: Modal наследует
  // white-space/text-align ячейки). Обновление на лету по WsEvent link_changed, без тоста.
  import { onMount } from 'svelte';
  import Button from '@trackly/kit/components/Button.svelte';
  import Modal from '@trackly/kit/components/Modal.svelte';
  import Tabs from '@trackly/kit/components/Tabs.svelte';
  import { saveFile } from '@trackly/kit/utils/saveFile';
  import { pushToast } from '@trackly/kit/stores/toast.svelte';
  import { apiCall } from '@trackly/transport/client';
  import { connectWs, onWsEvent, onWsResync } from '@trackly/transport/ws';
  import PageHeader from '$lib/components/PageHeader.svelte';
  import PageBody from '$lib/components/PageBody.svelte';
  import type {
    BannedDeviceDto,
    InviteRowDto,
    LinkBuildDto,
    LinkDeviceRowDto,
    LinkLoginRowDto,
    LinkTestMemberDto,
    UserListResponse,
  } from '../../bindings';
  import { linkApi } from './linkApi';
  import LoginsTab from './LoginsTab.svelte';
  import ComputersTab from './ComputersTab.svelte';
  import InvitesTab from './InvitesTab.svelte';
  import InviteModal from './InviteModal.svelte';
  import BuildsTab from './BuildsTab.svelte';
  import UploadBuildModal from './UploadBuildModal.svelte';
  import AssignBuildModal from './AssignBuildModal.svelte';
  import { downloadBuild } from './linkBuildsTransport';

  type TabKey = 'logins' | 'computers' | 'builds' | 'codes';

  function tabFromHash(): TabKey {
    const h = window.location.hash;
    if (/[?&]tab=codes\b/.test(h)) return 'codes';
    if (/[?&]tab=builds\b/.test(h)) return 'builds';
    return /[?&]tab=computers\b/.test(h) ? 'computers' : 'logins';
  }

  let tab = $state<TabKey>(tabFromHash());
  let logins = $state<LinkLoginRowDto[]>([]);
  let banned = $state<BannedDeviceDto[]>([]);
  let invites = $state<InviteRowDto[]>([]);
  let computers = $state<LinkDeviceRowDto[]>([]);
  let computersError = $state(false);
  let builds = $state<LinkBuildDto[]>([]);
  let members = $state<LinkTestMemberDto[]>([]);
  let buildsError = $state(false);
  let uploadOpen = $state(false);
  let assignTarget = $state<{ channel: 'stable' | 'test'; preselect: number | null } | null>(null);
  let pinningId = $state<string | null>(null);
  let focusDeviceId = $state<string | null>(null);
  let banTarget = $state<{ deviceId: string; hostname: string } | null>(null);
  let banning = $state(false);
  let loading = $state(true);
  let loginsError = $state(false);
  let invitesError = $state(false);

  let inviteOpen = $state(false);
  let revokeTarget = $state<LinkLoginRowDto | null>(null);
  let revoking = $state(false);
  let allowingId = $state<string | null>(null);

  const loginsSorted = $derived([...logins].sort((a, b) => b.createdAt - a.createdAt));
  const tabs = $derived([
    { key: 'logins', label: 'Входы', count: logins.length },
    { key: 'computers', label: 'Компьютеры', count: computers.length },
    { key: 'builds', label: 'Сборки' },
    { key: 'codes', label: 'Коды приглашения' },
  ]);

  let seq = 0;

  async function loadAll(announceErrors: boolean) {
    const my = ++seq;
    const [l, b, i, c, bl, mm] = await Promise.allSettled([
      linkApi.loginsList(),
      linkApi.devicesList(),
      linkApi.invitesList(),
      linkApi.devicesAll(),
      linkApi.buildsList(),
      linkApi.testMembers(),
    ]);
    if (my !== seq) return;
    if (l.status === 'fulfilled') logins = l.value;
    if (b.status === 'fulfilled') banned = b.value;
    if (i.status === 'fulfilled') invites = i.value;
    if (c.status === 'fulfilled') computers = c.value;
    if (bl.status === 'fulfilled') builds = bl.value;
    if (mm.status === 'fulfilled') members = mm.value;
    const lErr = l.status === 'rejected' || b.status === 'rejected';
    const iErr = i.status === 'rejected';
    if (announceErrors) {
      if (lErr && !loginsError)
        pushToast('error', 'Не удалось загрузить входы Link. Обновите страницу.');
      if (iErr && !invitesError)
        pushToast('error', 'Не удалось загрузить коды приглашения. Обновите страницу.');
    }
    loginsError = lErr;
    invitesError = iErr;
    const cErr = c.status === 'rejected';
    if (announceErrors && cErr && !computersError)
      pushToast('error', 'Не удалось загрузить компьютеры Link. Обновите страницу.');
    computersError = cErr;
    const bErr = bl.status === 'rejected' || mm.status === 'rejected';
    if (announceErrors && bErr && !buildsError)
      pushToast('error', 'Не удалось загрузить сборки Link. Обновите страницу.');
    buildsError = bErr;
    loading = false;
  }

  /** Серверный поиск кандидатов в участники тестового канала (WR-06): по вводу, с лимитом. */
  async function searchUsers(query: string, limit: number) {
    try {
      const r = await apiCall<UserListResponse>('users_list', {
        filter: { search: query === '' ? null : query },
        pagination: { offset: 0, limit },
      });
      return r.items.map((u) => ({ id: u.id, fullName: u.full_name, login: u.login }));
    } catch {
      pushToast('error', 'Не удалось найти пользователей. Повторите ввод.');
      return [];
    }
  }

  function onTabChange(key: string) {
    const next: TabKey =
      key === 'codes'
        ? 'codes'
        : key === 'builds'
          ? 'builds'
          : key === 'computers'
            ? 'computers'
            : 'logins';
    tab = next;
    if (next !== 'computers') focusDeviceId = null;
    window.history.replaceState(null, '', next === 'logins' ? '#/link' : `#/link?tab=${next}`);
  }

  async function confirmRevoke() {
    if (!revokeTarget) return;
    revoking = true;
    try {
      await linkApi.loginsRevoke(revokeTarget.loginId);
      revokeTarget = null;
      pushToast('success', 'Вход отозван');
      await loadAll(false);
    } catch {
      pushToast('error', 'Не удалось отозвать вход. Повторите.');
    } finally {
      revoking = false;
    }
  }

  function goToComputer(deviceId: string) {
    focusDeviceId = deviceId;
    tab = 'computers';
    window.history.replaceState(null, '', '#/link?tab=computers');
  }

  async function confirmBan() {
    if (!banTarget) return;
    banning = true;
    try {
      await linkApi.devicesBan(banTarget.deviceId);
      pushToast('success', `Компьютер ${banTarget.hostname} запрещён`);
      banTarget = null;
      await loadAll(false);
    } catch {
      pushToast('error', 'Не удалось запретить компьютер. Повторите.');
    } finally {
      banning = false;
    }
  }

  async function allow(device: BannedDeviceDto) {
    await allowById(device.deviceId, device.hostname);
  }

  async function allowDeviceId(deviceId: string, hostname: string) {
    await allowById(deviceId, hostname);
  }

  async function allowById(deviceId: string, hostname: string) {
    allowingId = deviceId;
    try {
      await linkApi.devicesAllow(deviceId);
      pushToast('success', `Компьютер ${hostname} снова может входить в Link`);
      await loadAll(false);
    } catch {
      pushToast('error', 'Не удалось разрешить компьютер. Повторите.');
    } finally {
      allowingId = null;
    }
  }

  async function assignBuild(channel: 'stable' | 'test', buildId: number) {
    try {
      await linkApi.buildsAssign(channel, buildId);
    } catch (e) {
      pushToast('error', 'Не удалось назначить сборку. Повторите.');
      throw e;
    }
    const version = builds.find((b) => b.id === buildId)?.version ?? '';
    pushToast(
      'success',
      `${channel === 'stable' ? 'Стабильный' : 'Тестовый'} канал: сборка ${version}`,
    );
    assignTarget = null;
    await loadAll(false);
  }

  async function unassignTest() {
    try {
      await linkApi.buildsAssign('test', null);
      pushToast('success', 'Тестовый канал получает стабильную сборку');
      await loadAll(false);
    } catch {
      pushToast('error', 'Не удалось назначить сборку. Повторите.');
    }
  }

  async function download(buildId: number | null) {
    try {
      const target =
        buildId === null ? builds.find((b) => b.isStable) : builds.find((b) => b.id === buildId);
      const { bytes, fileName } = await downloadBuild(buildId, target?.fileName);
      await saveFile(new Uint8Array(bytes), fileName, 'application/octet-stream');
    } catch {
      pushToast('error', 'Не удалось скачать установщик. Повторите.');
    }
  }

  async function addMember(kind: 'device' | 'user', subjectId: string, name: string) {
    try {
      await linkApi.memberAdd(kind, subjectId);
      pushToast('success', `${name} добавлен в тестовый канал`);
      await loadAll(false);
    } catch {
      pushToast('error', 'Не удалось добавить в тестовый канал. Повторите.');
    }
  }

  async function removeMember(m: LinkTestMemberDto) {
    try {
      await linkApi.memberRemove(m.kind === 'user' ? 'user' : 'device', m.subjectId);
      pushToast('success', `${m.displayName} выведен из тестового канала`);
      await loadAll(false);
    } catch {
      pushToast('error', 'Не удалось убрать из тестового канала. Повторите.');
    }
  }

  async function pin(deviceId: string, name: string, pinned: boolean) {
    if (pinningId === deviceId) return;
    pinningId = deviceId;
    try {
      await linkApi.devicePin(deviceId, pinned);
      pushToast(
        'success',
        pinned ? `${name} закреплён за стабильным каналом` : `Закрепление ${name} снято`,
      );
      await loadAll(false);
    } catch {
      pushToast(
        'error',
        pinned
          ? 'Не удалось закрепить компьютер. Повторите.'
          : 'Не удалось снять закрепление. Повторите.',
      );
    } finally {
      pinningId = null;
    }
  }

  onMount(() => {
    void loadAll(true);
    let disposed = false;
    let release: (() => void) | undefined;
    connectWs()
      .then((fn) => {
        if (disposed) fn();
        else release = fn;
      })
      .catch(() => {
        // WS необязателен: списки перечитываются после каждого действия.
      });
    const unsub = onWsEvent((e) => {
      if (e.type === 'link_changed') void loadAll(false);
    });
    const unsubResync = onWsResync(() => {
      void loadAll(false);
    });
    return () => {
      disposed = true;
      unsub();
      unsubResync();
      release?.();
    };
  });
</script>

<div class="link-page">
  <PageHeader title="Link">
    {#snippet actions()}
      {#if tab === 'builds'}
        <Button variant="primary" onclick={() => (uploadOpen = true)}>Загрузить сборку</Button>
      {:else}
        <Button variant="primary" onclick={() => (inviteOpen = true)}
          >Выпустить код приглашения</Button
        >
      {/if}
    {/snippet}
  </PageHeader>

  <PageBody scroll="self">
    <div class="tabs">
      <Tabs
        variant="underline"
        ariaLabel="Разделы Link"
        {tabs}
        active={tab}
        onchange={onTabChange}
      />
    </div>

    {#if tab === 'logins'}
      <LoginsTab
        logins={loginsSorted}
        {banned}
        {loading}
        error={loginsError}
        {allowingId}
        onRevoke={(row) => (revokeTarget = row)}
        onAllow={allow}
      />
    {:else if tab === 'computers'}
      <ComputersTab
        {computers}
        {loading}
        error={computersError}
        {focusDeviceId}
        {allowingId}
        onBan={(deviceId, hostname) => (banTarget = { deviceId, hostname })}
        onAllow={allowDeviceId}
        onPin={pin}
      />
    {:else if tab === 'builds'}
      <BuildsTab
        {builds}
        {members}
        {computers}
        {searchUsers}
        {loading}
        error={buildsError}
        onAssign={(channel, preselect) => (assignTarget = { channel, preselect })}
        onUnassignTest={unassignTest}
        onDownload={download}
        onAddMember={addMember}
        onRemoveMember={removeMember}
      />
    {:else}
      <InvitesTab
        {invites}
        {loading}
        error={invitesError}
        onIssue={() => (inviteOpen = true)}
        onChanged={() => loadAll(false)}
        onBanComputer={(deviceId, hostname) => (banTarget = { deviceId, hostname })}
        onGoToComputer={goToComputer}
      />
    {/if}
  </PageBody>
</div>

{#if uploadOpen}
  <UploadBuildModal
    onClose={() => (uploadOpen = false)}
    onUploaded={(version, created) => {
      pushToast(
        'success',
        created ? `Сборка ${version} загружена` : `Сборка ${version} уже загружена`,
      );
      uploadOpen = false;
      void loadAll(false);
    }}
  />
{/if}

{#if assignTarget}
  {@const target = assignTarget}
  <AssignBuildModal
    channel={target.channel}
    {builds}
    currentBuildId={builds.find((b) => (target.channel === 'stable' ? b.isStable : b.isTest))?.id ??
      null}
    preselectBuildId={target.preselect}
    onClose={() => (assignTarget = null)}
    onAssign={(buildId) => assignBuild(target.channel, buildId)}
  />
{/if}

{#if inviteOpen}
  <InviteModal
    onClose={() => (inviteOpen = false)}
    onIssued={() => {
      void loadAll(false);
    }}
  />
{/if}

<Modal
  open={revokeTarget !== null}
  title="Отозвать вход?"
  size="md"
  initialFocus=".revoke-cancel button"
  onClose={() => {
    if (!revoking) revokeTarget = null;
  }}
>
  {#if revokeTarget}
    <p class="revoke-body">
      <strong>{revokeTarget.fullName}</strong> на компьютере
      <strong>{revokeTarget.hostname}</strong>
      будет сразу отключён от Link. Компьютер будет запрещён: войти с него не получится ни паролем, ни
      автоматически, пока вы его не разрешите.
    </p>
  {/if}
  {#snippet footer()}
    <span class="revoke-cancel">
      <Button variant="secondary" disabled={revoking} onclick={() => (revokeTarget = null)}>
        Отмена
      </Button>
    </span>
    <Button variant="destructive" loading={revoking} onclick={confirmRevoke}>Отозвать вход</Button>
  {/snippet}
</Modal>

<Modal
  open={banTarget !== null}
  title="Запретить компьютер?"
  size="md"
  initialFocus=".ban-cancel button"
  onClose={() => {
    if (!banning) banTarget = null;
  }}
>
  {#if banTarget}
    <p class="revoke-body">
      Компьютер «<strong>{banTarget.hostname}</strong>» не сможет входить в Link, а текущий вход
      будет прекращён.
    </p>
  {/if}
  {#snippet footer()}
    <span class="ban-cancel">
      <Button variant="secondary" disabled={banning} onclick={() => (banTarget = null)}>
        Отмена
      </Button>
    </span>
    <Button variant="destructive" loading={banning} onclick={confirmBan}>Запретить компьютер</Button
    >
  {/snippet}
</Modal>

<style lang="scss">
  .link-page {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
  }

  .tabs {
    margin-bottom: var(--tr-space-md);
  }

  .revoke-body {
    margin: 0;
    font-size: var(--tr-font-size-body);
    color: var(--tr-text-primary);
    line-height: 1.5;
  }
</style>
