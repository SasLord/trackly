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
  import { pluralizeRu } from '@trackly/kit/utils/pluralize';
  import { formatDateTimeShort } from '@trackly/kit/utils/date';
  import { linkApi } from './linkApi';
  import LoginsTab from './LoginsTab.svelte';
  import ComputersTab from './ComputersTab.svelte';
  import InvitesTab from './InvitesTab.svelte';
  import InviteModal from './InviteModal.svelte';
  import BuildsTab from './BuildsTab.svelte';
  import ModerationTab from './moderation/ModerationTab.svelte';
  import { foreignFeedUi } from '@trackly/chatmod/foreignFeedStore.svelte';
  import UploadBuildModal from './UploadBuildModal.svelte';
  import AssignBuildModal from './AssignBuildModal.svelte';
  import { downloadBuild } from './linkBuildsTransport';

  type TabKey = 'logins' | 'computers' | 'builds' | 'codes' | 'moderation';

  function tabFromHash(): TabKey {
    const h = window.location.hash;
    if (/[?&]tab=moderation\b/.test(h)) return 'moderation';
    if (/[?&]tab=codes\b/.test(h)) return 'codes';
    if (/[?&]tab=builds\b/.test(h)) return 'builds';
    return /[?&]tab=computers\b/.test(h) ? 'computers' : 'logins';
  }

  let tab = $state<TabKey>(tabFromHash());
  // Открытая чужая лента (Модерация · Расследование): вкладки и поля страницы скрыты.
  const foreignOpen = $derived(tab === 'moderation' && foreignFeedUi.open);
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

  // Фаза 45.1-12: действия вкладки «Компьютеры».
  let deleteTarget = $state<{ deviceId: string; hostname: string } | null>(null);
  let deleting = $state(false);
  let staleTargets = $state<LinkDeviceRowDto[] | null>(null);
  let deletingStale = $state(false);
  let laggingTargets = $state<LinkDeviceRowDto[] | null>(null);
  let updatingLagging = $state(false);
  let updatingNowId = $state<string | null>(null);
  let actingId = $state<string | null>(null);
  // Фаза 55.4 (D-10): удаление ненужной сборки.
  let deleteBuildTarget = $state<LinkBuildDto | null>(null);
  let deletingBuild = $state(false);
  const STALE_SHOWN = 10;
  const staleList = $derived(staleTargets ?? []);
  const laggingOffline = $derived((laggingTargets ?? []).filter((r) => r.online === false).length);

  const loginsSorted = $derived([...logins].sort((a, b) => b.createdAt - a.createdAt));
  const tabs = $derived([
    { key: 'logins', label: 'Входы', count: logins.length },
    { key: 'computers', label: 'Компьютеры', count: computers.length },
    { key: 'builds', label: 'Сборки' },
    { key: 'codes', label: 'Коды приглашения' },
    { key: 'moderation', label: 'Модерация' },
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
      key === 'moderation'
        ? 'moderation'
        : key === 'codes'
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

  async function confirmDeleteBuild() {
    const target = deleteBuildTarget;
    if (!target) return;
    deletingBuild = true;
    try {
      await linkApi.buildsDelete(target.id);
      pushToast('success', `Сборка ${target.version} удалена`);
    } catch {
      // Сборку могли назначить каналу или удалить в другом окне: список ниже перечитывается.
      pushToast('error', 'Не удалось удалить сборку. Проверьте, что она не назначена каналу.');
    } finally {
      deletingBuild = false;
      deleteBuildTarget = null;
    }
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

  async function updateNow(deviceId: string, hostname: string) {
    if (updatingNowId === deviceId) return;
    updatingNowId = deviceId;
    try {
      const res = await linkApi.devicesUpdateNow(deviceId);
      pushToast(
        'success',
        res.delivered
          ? `${hostname}: проверка обновления запущена`
          : `${hostname} обновится при следующем подключении`,
      );
      await loadAll(false);
    } catch {
      pushToast('error', 'Не удалось запустить обновление. Повторите.');
    } finally {
      updatingNowId = null;
    }
  }

  async function hide(deviceId: string, hostname: string) {
    if (actingId === deviceId) return;
    actingId = deviceId;
    try {
      await linkApi.devicesHide(deviceId);
      pushToast('success', `${hostname} скрыт`);
      await loadAll(false);
    } catch {
      pushToast('error', 'Не удалось скрыть компьютер. Повторите.');
    } finally {
      actingId = null;
    }
  }

  async function show(deviceId: string, hostname: string) {
    if (actingId === deviceId) return;
    actingId = deviceId;
    try {
      await linkApi.devicesShow(deviceId);
      pushToast('success', `${hostname} снова в списке`);
      await loadAll(false);
    } catch {
      pushToast('error', 'Не удалось вернуть компьютер в список. Повторите.');
    } finally {
      actingId = null;
    }
  }

  async function confirmDelete() {
    if (!deleteTarget) return;
    const { deviceId, hostname } = deleteTarget;
    deleting = true;
    try {
      const res = await linkApi.devicesDelete([deviceId]);
      if (res.skippedOnline > 0) {
        pushToast(
          'error',
          `${hostname} подключился к серверу — удалить можно только отключённый компьютер.`,
        );
      } else {
        pushToast('success', `${hostname} удалён`);
      }
      deleteTarget = null;
      await loadAll(false);
    } catch {
      pushToast('error', 'Не удалось удалить компьютер. Повторите.');
    } finally {
      deleting = false;
    }
  }

  async function confirmDeleteStale() {
    if (!staleTargets) return;
    const ids = staleTargets.map((r) => r.deviceId);
    deletingStale = true;
    try {
      const res = await linkApi.devicesDelete(ids);
      pushToast('success', `Удалено устаревших записей: ${res.deleted}`);
      staleTargets = null;
      await loadAll(false);
    } catch {
      pushToast('error', 'Не удалось удалить устаревшие записи. Повторите.');
    } finally {
      deletingStale = false;
    }
  }

  async function confirmUpdateLagging() {
    if (!laggingTargets) return;
    const ids = laggingTargets.map((r) => r.deviceId);
    updatingLagging = true;
    try {
      const res = await linkApi.devicesUpdateLagging(ids);
      const n = res.signaled + res.queued;
      pushToast(
        'success',
        `Сигнал отправлен ${n} ${pluralizeRu(n, ['компьютеру', 'компьютерам', 'компьютерам'])}`,
      );
      laggingTargets = null;
      await loadAll(false);
    } catch {
      pushToast('error', 'Не удалось запустить обновление. Повторите.');
    } finally {
      updatingLagging = false;
    }
  }

  async function toggleTestMember(deviceId: string, hostname: string, inTest: boolean) {
    if (actingId === deviceId) return;
    actingId = deviceId;
    try {
      if (inTest) await linkApi.memberRemove('device', deviceId);
      else await linkApi.memberAdd('device', deviceId);
      pushToast(
        'success',
        inTest
          ? `${hostname} убран из тестового состава`
          : `${hostname} добавлен в тестовый состав`,
      );
      await loadAll(false);
    } catch {
      pushToast('error', 'Не удалось изменить тестовый состав. Повторите.');
    } finally {
      actingId = null;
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
    // Трейлинг-дебаунс: серия событий даёт одну фоновую перезагрузку (D-12).
    let reloadTimer: ReturnType<typeof setTimeout> | undefined;
    const unsub = onWsEvent((e) => {
      if (e.type !== 'link_changed') return;
      clearTimeout(reloadTimer);
      reloadTimer = setTimeout(() => {
        reloadTimer = undefined;
        void loadAll(false);
      }, 400);
    });
    const unsubResync = onWsResync(() => {
      void loadAll(false);
    });
    return () => {
      disposed = true;
      clearTimeout(reloadTimer);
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
      {:else if tab !== 'moderation'}
        <Button variant="primary" onclick={() => (inviteOpen = true)}
          >Выпустить код приглашения</Button
        >
      {/if}
    {/snippet}
  </PageHeader>

  <PageBody scroll={tab === 'moderation' ? 'contain' : 'self'} flush={foreignOpen}>
    {#if !foreignOpen}
      <div class="tabs">
        <Tabs
          variant="underline"
          ariaLabel="Разделы Link"
          {tabs}
          active={tab}
          onchange={onTabChange}
        />
      </div>
    {/if}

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
        onBan={(deviceId, hostname) => (banTarget = { deviceId, hostname })}
        onAllow={allowDeviceId}
        onPin={pin}
        onUpdateNow={updateNow}
        onUpdateLagging={(targets) => (laggingTargets = targets)}
        onHide={hide}
        onShow={show}
        onDelete={(deviceId, hostname) => (deleteTarget = { deviceId, hostname })}
        onDeleteStale={(targets) => (staleTargets = targets)}
        onMemberToggle={toggleTestMember}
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
        onDelete={(build) => (deleteBuildTarget = build)}
        onAddMember={addMember}
        onRemoveMember={removeMember}
      />
    {:else if tab === 'moderation'}
      <ModerationTab />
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
    onUploaded={(version, created, replaced) => {
      pushToast(
        'success',
        created
          ? `Сборка ${version} загружена`
          : replaced
            ? `Сборка ${version} заменена`
            : `Сборка ${version} уже загружена`,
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
  open={deleteBuildTarget !== null}
  title="Удалить сборку?"
  size="md"
  initialFocus=".delete-build-cancel button"
  onClose={() => {
    if (!deletingBuild) deleteBuildTarget = null;
  }}
>
  {#if deleteBuildTarget}
    <p class="revoke-body">
      Сборка <strong>{deleteBuildTarget.version}</strong> и её установщик будут удалены с сервера. Компьютеры,
      где она уже стоит, продолжат работать. Если сборка понадобится снова, её придётся загрузить заново.
    </p>
  {/if}
  {#snippet footer()}
    <span class="delete-build-cancel">
      <Button
        variant="secondary"
        disabled={deletingBuild}
        onclick={() => (deleteBuildTarget = null)}
      >
        Отмена
      </Button>
    </span>
    <Button variant="destructive" loading={deletingBuild} onclick={confirmDeleteBuild}>
      Удалить сборку
    </Button>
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

<Modal
  open={deleteTarget !== null}
  title="Удалить компьютер?"
  size="md"
  initialFocus=".delete-cancel button"
  onClose={() => {
    if (!deleting) deleteTarget = null;
  }}
>
  {#if deleteTarget}
    <p class="revoke-body">
      Запись компьютера «<strong>{deleteTarget.hostname}</strong>» и история его входов будут
      удалены. Закрепление и участие в тестовом составе снимутся. Если Link на этом компьютере снова
      подключится, его нужно будет зарегистрировать заново по коду приглашения.
    </p>
  {/if}
  {#snippet footer()}
    <span class="delete-cancel">
      <Button variant="secondary" disabled={deleting} onclick={() => (deleteTarget = null)}>
        Отмена
      </Button>
    </span>
    <Button variant="destructive" loading={deleting} onclick={confirmDelete}
      >Удалить компьютер</Button
    >
  {/snippet}
</Modal>

<Modal
  open={staleTargets !== null}
  title="Удалить устаревшие записи?"
  size="md"
  initialFocus=".stale-cancel button"
  onClose={() => {
    if (!deletingStale) staleTargets = null;
  }}
>
  {#if staleTargets}
    <p class="revoke-body">
      Будут удалены {staleList.length}
      {pluralizeRu(staleList.length, ['запись', 'записи', 'записей'])} компьютеров, для которых есть более
      новая установка с тем же именем. Подключённые сейчас не удаляются.
    </p>
    <ul class="stale-list">
      {#each staleList.slice(0, STALE_SHOWN) as r (r.deviceId)}
        <li class="tr-mono">
          {r.hostname || r.deviceId}
          <span class="stale-caption"
            >· зарегистрирован {formatDateTimeShort(r.firstSeenAt).slice(0, 10)}</span
          >
        </li>
      {/each}
      {#if staleList.length > STALE_SHOWN}
        <li class="stale-caption">и ещё {staleList.length - STALE_SHOWN}</li>
      {/if}
    </ul>
  {/if}
  {#snippet footer()}
    <span class="stale-cancel">
      <Button variant="secondary" disabled={deletingStale} onclick={() => (staleTargets = null)}>
        Отмена
      </Button>
    </span>
    <Button variant="destructive" loading={deletingStale} onclick={confirmDeleteStale}
      >Удалить {staleList.length}
      {pluralizeRu(staleList.length, ['запись', 'записи', 'записей'])}</Button
    >
  {/snippet}
</Modal>

<Modal
  open={laggingTargets !== null}
  title="Обновить отстающие компьютеры?"
  size="md"
  initialFocus=".lagging-cancel button"
  onClose={() => {
    if (!updatingLagging) laggingTargets = null;
  }}
>
  {#if laggingTargets}
    <p class="revoke-body">
      Сигнал получат {laggingTargets.length}
      {pluralizeRu(laggingTargets.length, ['компьютер', 'компьютера', 'компьютеров'])}. Link скачает
      новую версию в течение двух минут и установит её, когда сотрудник не работает в Link.
    </p>
    {#if laggingOffline > 0}
      <p class="revoke-body secondary">
        {laggingOffline} из них сейчас не в сети — обновятся при следующем подключении.
      </p>
    {/if}
  {/if}
  {#snippet footer()}
    <span class="lagging-cancel">
      <Button
        variant="secondary"
        disabled={updatingLagging}
        onclick={() => (laggingTargets = null)}
      >
        Отмена
      </Button>
    </span>
    <Button variant="primary" loading={updatingLagging} onclick={confirmUpdateLagging}
      >Обновить {laggingTargets?.length ?? 0}</Button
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

  .revoke-body.secondary {
    margin-top: var(--tr-space-xs);
    color: var(--tr-text-secondary);
  }

  .stale-list {
    list-style: none;
    margin: var(--tr-space-xs) 0 0;
    padding: var(--tr-space-xs);
    background: var(--tr-surface-sunken);
    border-radius: var(--tr-radius-sm);
    font-size: var(--tr-font-size-body);
    color: var(--tr-text-primary);
  }

  .stale-caption {
    font-size: var(--tr-font-size-caption);
    color: var(--tr-text-secondary);
  }

  .revoke-body {
    margin: 0;
    font-size: var(--tr-font-size-body);
    color: var(--tr-text-primary);
    line-height: 1.5;
  }
</style>
