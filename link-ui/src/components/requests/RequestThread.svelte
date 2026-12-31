<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import AttachmentViewer from '@trackly/attachments/AttachmentViewer.svelte';
  import { AttachmentFetchError, attachments, downloadAttachment } from '@trackly/attachments/api';
  import type { AttachmentDto } from '@trackly/attachments/types';
  import StateBar from '@trackly/chat/components/StateBar.svelte';
  import Thread from '@trackly/chat/components/Thread.svelte';
  import { getChatHost } from '@trackly/chat/host';
  import type { PeopleSource } from '@trackly/chat/policies/mentionList';
  import { isEditing } from '@trackly/chat/stores/edit.svelte';
  import { releaseThread, takeThread } from '@trackly/chat/stores/threadOwner.svelte';
  import { showChatToast } from '@trackly/chat/toast.svelte';
  import Icon from '@trackly/link-design/Icon.svelte';
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import LkSpinner from '@trackly/link-design/LkSpinner.svelte';
  import { requestChat } from '@trackly/requests/chat/requestChatApi';
  import {
    closeRequestThread,
    eventsReader,
    mergesIn,
    openRequestThread,
    reloadEvents,
    requestThread,
    resumeReopen,
    retryRequestThread,
  } from '@trackly/requests/chat/requestThreadStore.svelte';
  import { buildStateBar } from '@trackly/requests/chat/stateBar';
  import { auditKey, toThreadEvents } from '@trackly/requests/chat/threadEvent';
  import {
    NOT_MIGRATED_TEXT,
    PEOPLE_TEXT,
    requestThreadTexts,
    THREAD_TEXT,
  } from '@trackly/requests/chat/threadTexts';
  import { requestsFeed } from '@trackly/requests/feed.svelte';
  import type { RequestDto } from '@trackly/requests/types';
  import { linkUserId } from '../../lib/linkUser.svelte';
  import { openOwnConversation } from '../../lib/moderation.svelte';
  import { chatPlaceIn, rememberChatPlace, requestCard } from '../../lib/requestCard.svelte';
  import {
    dropJump,
    openRequest,
    requestsNav,
    requestThreadVisible,
    type RequestJump,
  } from '../../lib/requestsNav.svelte';

  // Вкладка «Чат» заявки (Фаза 57, UI-SPEC §3.6). Компонент живёт, пока вкладка выбрана, но ленту
  // держит, только пока она на экране: сторы чата у неё общие с разделом «Чат».
  let { request }: { request: RequestDto } = $props();

  const CLOCK_MS = 60_000;
  const NO_JUMP = { seq: null as number | null, event: null as string | null, epoch: -1 };

  let nowSec = $state(getChatHost().now());
  /** Лента наша: раздел «Чат» закрыл свою беседу. */
  let owned = $state(false);
  let viewer = $state.raw<AttachmentDto | null>(null);
  let jump = $state.raw(NO_JUMP);
  let fileSeq = 0;

  const id = $derived(request.id);
  const visible = $derived(requestThreadVisible());
  // До эффекта, открывающего заявку, в сторе ещё ничего или прежняя: её данные сюда не попадают.
  const mine = $derived(requestThread.requestId === id);
  const phase = $derived(mine ? requestThread.phase : 'loading');
  const rawEvents = $derived(mine ? requestThread.events : []);
  const conversation = $derived(mine ? requestThread.conversation : null);
  const summary = $derived(mine ? requestThread.summary : null);
  const events = $derived(toThreadEvents(rawEvents, { meId: linkUserId() }));
  const stateBar = $derived(
    buildStateBar({ request, repair: requestCard.repair, events: rawEvents, nowSec }),
  );
  const texts = $derived(requestThreadTexts(mine ? requestThread.mergedIntoRequestId : null));
  const onreadevents = $derived(eventsReader(id));
  const peopleSource = $derived.by<PeopleSource>(() => {
    const own = id;
    return { ...PEOPLE_TEXT, load: () => requestChat.people(own) };
  });
  // После объединения номера сообщений другие: прежнее место к новой ленте не относится.
  const feed = $derived(`${id}:${requestThread.epoch}:${mergesIn(rawEvents)}`);
  // Номер из перехода тоже относится к ленте, при которой пришёл.
  const target = $derived(jump.epoch === requestThread.epoch ? jump : NO_JUMP);

  $effect(() => {
    if (!visible) return;
    const own = id;
    return untrack(() => enter(own));
  });

  /** Уход выполняется, когда Thread уже размонтирован: он закрывает беседу раньше, чем лента отдана. */
  function enter(own: number): () => void {
    let here = true;
    openRequestThread(own);
    void takeThread('request').then((granted) => {
      if (here) owned = granted;
    });
    return () => {
      here = false;
      owned = false;
      fileSeq += 1;
      viewer = null;
      if (taken !== null) dropJump(taken);
      jump = NO_JUMP;
      closeRequestThread();
      releaseThread('request');
    };
  }

  /** Номер принятого перехода. */
  let taken: number | null = null;
  $effect.pre(() => {
    const next = requestsNav.jump;
    if (!visible || next === null || requestsNav.requestId !== id) return;
    untrack(() => {
      if (next.n !== taken) void take({ ...next });
    });
  });

  async function take({ seq, auditId, n }: RequestJump): Promise<void> {
    const again = jump !== NO_JUMP;
    taken = n;
    jump = NO_JUMP;
    const { epoch } = requestThread;
    // Повторный переход к тому же месту Thread видит, только если между ними был null.
    if (again) await tick();
    // Уведомление могло обогнать список событий.
    const known = rawEvents.some((e) => e.auditId === auditId);
    if (seq === undefined && !known && phase === 'ready') await reloadEvents();
    if (requestsNav.jump?.n !== n) return;
    jump = {
      seq: seq ?? null,
      event: seq === undefined && auditId !== undefined ? auditKey(auditId) : null,
      epoch,
    };
  }

  const editing = $derived(conversation !== null && isEditing(conversation.id));
  $effect(() => {
    if (!editing) untrack(resumeReopen);
  });

  onMount(() => {
    // «сегодня» и «вчера» в полосе состояния устаревают после полуночи.
    const clock = setInterval(() => (nowSec = getChatHost().now()), CLOCK_MS);
    return () => clearInterval(clock);
  });

  /** Файл из события: просмотр, а непросматриваемый скачивается. */
  async function openFile(fileId: number): Promise<void> {
    const n = ++fileSeq;
    try {
      const { items } = await attachments.list('request', id);
      if (n !== fileSeq) return;
      const found = items.find((a) => a.id === fileId);
      if (!found || found.missing) showChatToast('error', THREAD_TEXT.fileMissing);
      else if (found.viewable) viewer = found;
      else await downloadAttachment(found);
    } catch (e) {
      if (n !== fileSeq) return;
      const missing = e instanceof AttachmentFetchError && e.status === 404;
      showChatToast('error', missing ? THREAD_TEXT.fileMissing : THREAD_TEXT.fileError);
    }
  }

  function openInfo(requestId: number): void {
    openRequest(requestId, { tab: 'info', focus: true });
  }
</script>

<div class="request-thread">
  {#if phase === 'ready' && conversation && summary && owned && visible}
    {#key `${id}:${requestThread.epoch}`}
      <Thread
        {conversation}
        {summary}
        draft={requestThread.draft}
        {events}
        readAuditId={requestThread.readAuditId}
        {onreadevents}
        {stateBar}
        onrelated={openInfo}
        onfile={(fileId) => void openFile(fileId)}
        onrequest={openInfo}
        {peopleSource}
        onopenconv={openOwnConversation}
        jumpSeq={target.seq}
        jumpEvent={target.event}
        restoreAt={chatPlaceIn(feed)}
        onanchor={(place) => rememberChatPlace(feed, place)}
        externalToasts
        {texts}
      />
    {/key}
  {:else}
    {#if phase !== 'denied'}
      <!-- Ленты нет, переходить некуда: полоса без перехода к событию. -->
      <StateBar model={{ ...stateBar, targetKey: null }} onrelated={openInfo} />
    {/if}
    <div class="center">
      {#if phase === 'not_migrated'}
        <span class="ico"><Icon name="warning" size={48} /></span>
        <h3>{NOT_MIGRATED_TEXT.title}</h3>
        <p>{NOT_MIGRATED_TEXT.body}</p>
        {#if requestsFeed.role === 'admin'}<p>{NOT_MIGRATED_TEXT.admin}</p>{/if}
      {:else if phase === 'denied'}
        <p>{THREAD_TEXT.denied}</p>
      {:else if phase === 'error'}
        <p role="alert">{THREAD_TEXT.loadError}</p>
        <LkButton onclick={retryRequestThread}>{THREAD_TEXT.retry}</LkButton>
      {:else}
        <LkSpinner size={24} label={THREAD_TEXT.loading} />
      {/if}
    </div>
  {/if}
</div>

{#if viewer && visible}
  <AttachmentViewer
    items={[viewer]}
    startId={viewer.id}
    open={true}
    onClose={() => (viewer = null)}
  />
{/if}

<style lang="scss">
  .request-thread {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }

  .center {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--lk-space-2);
    min-height: 0;
    padding: var(--lk-space-5);
    overflow-y: auto;
    text-align: center;
    color: var(--lk-text-2);
  }

  .ico {
    display: inline-flex;
    color: var(--lk-warning-text);
  }

  h3,
  p {
    max-width: 480px;
    margin: 0;
  }

  h3 {
    font-size: var(--lk-fs-heading);
    font-weight: 600;
    color: var(--lk-text);
  }
</style>
