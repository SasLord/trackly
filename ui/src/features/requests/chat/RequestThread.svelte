<script lang="ts">
  // Вкладка «Чат» заявки: остров ДС Link во всю область (Фаза 56, D-02; UI-SPEC §1, §7, §8).
  // Данные ведёт requestThreadStore, ленту и поле ввода - Thread из пакета чата.
  import { onMount, untrack } from 'svelte';
  import { push } from 'svelte-spa-router';
  import { pushToast } from '@trackly/kit/stores/toast.svelte';
  import { themeStore } from '@trackly/kit/stores/theme.svelte';
  import { apiCall } from '@trackly/transport/client';
  import { isTauri } from '@trackly/transport/transport.svelte';
  import AttachmentViewer from '@trackly/attachments/AttachmentViewer.svelte';
  import { AttachmentFetchError, attachments, downloadAttachment } from '@trackly/attachments/api';
  import type { AttachmentDto } from '@trackly/attachments/types';
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import LkRoot from '@trackly/link-design/LkRoot.svelte';
  import LkSpinner from '@trackly/link-design/LkSpinner.svelte';
  import { setPresenceSource } from '@trackly/link-design/presence';
  import { DEFAULT_PREFS, normalizePrefs, type LinkPrefs } from '@trackly/link-design/prefs';
  import StateBar from '@trackly/chat/components/StateBar.svelte';
  import Thread from '@trackly/chat/components/Thread.svelte';
  import type { PeopleSource } from '@trackly/chat/policies/mentionList';
  import type { ThreadTexts } from '@trackly/chat/policies/threadModels';
  import { onPrefsSignal } from '@trackly/chat/stores/conversations.svelte';
  import { isEditing } from '@trackly/chat/stores/edit.svelte';
  import { presenceOf } from '@trackly/chat/stores/presence.svelte';
  import { authStore } from '$lib/stores/auth.svelte';
  import { requestOpenConversation } from '../../chat/chatNotify.svelte';
  import { openRequestTarget } from '../requestTarget';
  import RequestChatNotice from './RequestChatNotice.svelte';
  import { requestChat } from '@trackly/requests/chat/requestChatApi';
  import {
    closeRequestThread,
    eventsReader,
    openRequestThread,
    requestThread,
    resumeReopen,
    retryRequestThread,
  } from '@trackly/requests/chat/requestThreadStore.svelte';
  import { buildStateBar, type StateBarInput } from '@trackly/requests/chat/stateBar';
  import { toThreadEvents } from '@trackly/requests/chat/threadEvent';

  let {
    request,
    repair,
    isAdmin,
    jumpSeq = null,
  }: {
    request: StateBarInput['request'];
    /** Состояние ремонта из карточки; null - не пришло или заявка не ремонтная. */
    repair: StateBarInput['repair'];
    isAdmin: boolean;
    /** Открыть на этом сообщении; чтобы перейти к тому же снова, сначала передать null. */
    jumpSeq?: number | null;
  } = $props();

  const LOADING = 'Загрузка переписки…';
  const LOAD_ERROR = 'Не удалось загрузить переписку.';
  const FILE_MISSING = 'Файл не найден на диске.';
  const FILE_ERROR = 'Не удалось открыть файл. Попробуйте ещё раз.';
  const CLOCK_MS = 60_000;

  setPresenceSource(presenceOf);

  let prefs = $state<LinkPrefs>(DEFAULT_PREFS);
  let nowSec = $state(Math.floor(Date.now() / 1000));
  let viewer = $state.raw<{ requestId: number; file: AttachmentDto } | null>(null);
  let alive = true;
  let prefsSeq = 0;
  let fileSeq = 0;

  const id = $derived(request.id);
  // До эффекта, открывающего новую заявку, в сторе ещё прежняя: её данные сюда не попадают.
  const mine = $derived(requestThread.requestId === id);
  const phase = $derived(mine ? requestThread.phase : 'loading');
  const rawEvents = $derived(mine ? requestThread.events : []);
  const conversation = $derived(mine ? requestThread.conversation : null);
  const summary = $derived(mine ? requestThread.summary : null);
  const events = $derived(toThreadEvents(rawEvents, { meId: authStore.user?.id ?? null }));
  const stateBar = $derived(buildStateBar({ request, repair, events: rawEvents, nowSec }));
  const mergedInto = $derived(mine ? requestThread.mergedIntoRequestId : null);
  const file = $derived(viewer?.requestId === id ? viewer.file : null);

  const texts = $derived<ThreadTexts>({
    feedLabel: 'Переписка по заявке',
    divider: 'Новое',
    placeholder: 'Написать сообщение…',
    emptyTitle:
      mergedInto === null ? 'Сообщений пока нет' : `Сообщения перенесены в заявку №${mergedInto}`,
    emptyBody:
      mergedInto === null
        ? 'Напишите, если нужно что-то уточнить по заявке. Можно приложить фото или файл.'
        : null,
    forwardNote: 'Получатели увидят сообщение, даже если у них нет доступа к заявке.',
    deleteFilesNote: 'Файлы останутся во «Вложениях» заявки.',
    removedFileHint: 'Убранный файл исчезнет и из «Вложений» заявки.',
    loading: LOADING,
    loadError: LOAD_ERROR,
    closedDraft: 'Заявка закрыта. Черновик удалён.',
    closedEdit: 'Заявка закрыта. Правка не сохранена.',
    closedPending: 'Заявка закрыта — сообщение не отправлено',
  });

  // Номер из ссылки относится к ленте, при которой пришёл: после объединения номера сообщений другие,
  // и лента, открытая заново, перешла бы не туда.
  let jump = $state.raw<{ seq: number | null; epoch: number }>({ seq: null, epoch: 0 });
  $effect.pre(() => {
    void id;
    const seq = jumpSeq;
    untrack(() => (jump = { seq, epoch: requestThread.epoch }));
  });

  const onreadevents = $derived(eventsReader(id));
  const peopleSource = $derived.by<PeopleSource>(() => {
    const own = id;
    return {
      load: () => requestChat.people(own),
      emptyText: 'Никого не найдено среди тех, у кого есть доступ к заявке',
      groups: ['Участвуют в заявке', 'Другие специалисты'],
    };
  });

  $effect(() => {
    const own = id;
    untrack(() => openRequestThread(own));
    return () => untrack(closeRequestThread);
  });

  const editing = $derived(conversation !== null && isEditing(conversation.id));
  $effect(() => {
    if (!editing) untrack(resumeReopen);
  });

  async function loadPrefs(): Promise<void> {
    const n = ++prefsSeq;
    try {
      const res = await apiCall<unknown>('link_prefs_get', {});
      if (alive && n === prefsSeq) prefs = normalizePrefs(res);
    } catch {
      // ошибка чтения: остаётся направление по умолчанию, без сообщения
    }
  }

  onMount(() => {
    void loadPrefs();
    const off = onPrefsSignal(() => void loadPrefs());
    // «сегодня» и «вчера» в полосе состояния устаревают после полуночи.
    const clock = setInterval(() => (nowSec = Math.floor(Date.now() / 1000)), CLOCK_MS);
    return () => {
      alive = false;
      off();
      clearInterval(clock);
    };
  });

  /** Файл из события: просмотр, а непросматриваемый скачивается (§2.4). */
  async function openFile(fileId: number): Promise<void> {
    const own = id;
    const n = ++fileSeq;
    const gone = (): boolean => !alive || n !== fileSeq || own !== id;
    try {
      const { items } = await attachments.list('request', own);
      if (gone()) return;
      const found = items.find((a) => a.id === fileId);
      if (!found || found.missing) pushToast('error', FILE_MISSING);
      else if (found.viewable) viewer = { requestId: own, file: found };
      else await downloadAttachment(found);
    } catch (e) {
      if (gone()) return;
      const missing = e instanceof AttachmentFetchError && e.status === 404;
      pushToast('error', missing ? FILE_MISSING : FILE_ERROR);
    }
  }

  function openRequest(requestId: number): void {
    openRequestTarget(requestId, 'info');
  }

  /** Беседа, куда переслали: раздел «Чат» есть только в браузере, там же и пересылка (D-15). */
  function openConversation(conversationId: number): void {
    requestOpenConversation(conversationId);
    void push('/chat');
  }
</script>

<div class="request-thread">
  <LkRoot dir={prefs.direction} theme={themeStore.resolved}>
    {#if phase === 'ready' && conversation && summary}
      {#key `${id}:${requestThread.epoch}`}
        <Thread
          {conversation}
          {summary}
          draft={requestThread.draft}
          {events}
          readAuditId={requestThread.readAuditId}
          {onreadevents}
          {stateBar}
          onrelated={openRequest}
          onfile={(fileId) => void openFile(fileId)}
          onrequest={openRequest}
          {peopleSource}
          canForward={!isTauri}
          onopenconv={openConversation}
          jumpSeq={jump.epoch === requestThread.epoch ? jump.seq : null}
          {texts}
        />
      {/key}
    {:else}
      <div class="screen">
        {#if phase !== 'denied'}
          <!-- Ленты нет, переходить некуда: полоса без перехода к событию. -->
          <StateBar model={{ ...stateBar, targetKey: null }} onrelated={openRequest} />
        {/if}
        <div class="center">
          {#if phase === 'not_migrated'}
            <RequestChatNotice {isAdmin} />
          {:else if phase === 'denied'}
            <p>Нет доступа к переписке этой заявки.</p>
          {:else if phase === 'error'}
            <p role="alert">{LOAD_ERROR}</p>
            <LkButton onclick={retryRequestThread}>Повторить</LkButton>
          {:else}
            <LkSpinner size={24} label={LOADING} />
          {/if}
        </div>
      </div>
    {/if}
  </LkRoot>
</div>

<!-- Окно Trackly, поэтому вне острова. -->
{#if file}
  <AttachmentViewer items={[file]} startId={file.id} open={true} onClose={() => (viewer = null)} />
{/if}

<style>
  .request-thread {
    height: 100%;
    min-height: 0;
  }

  .screen {
    display: flex;
    flex-direction: column;
    height: 100%;
    background: var(--lk-bg);
    color: var(--lk-text);
    font-size: 14px;
  }

  .center {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--lk-space-4);
    min-height: 0;
    padding: var(--lk-space-5);
    overflow-y: auto;
  }

  .center p {
    margin: 0;
  }
</style>
