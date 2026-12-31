<script lang="ts">
  import { onDestroy, onMount, tick, untrack } from 'svelte';
  import type { Snippet } from 'svelte';
  import { coveredByDialog } from '@trackly/kit/utils/focusGuard';
  import Icon from '@trackly/link-design/Icon.svelte';
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import LkSpinner from '@trackly/link-design/LkSpinner.svelte';
  import { getChatHost } from '../host';
  import { buildFeed, placeNewDivider } from '../policies/feed';
  import { isEveryone, isRequest, isRoomLike } from '../policies/kinds';
  import {
    anchorScrollTop,
    isNearBottom,
    nextFocusSeq,
    removalAnchorSeq,
    shouldStickOnMediaLoad,
    tailAction,
    type FeedPlace,
  } from '../policies/scroll';
  import { isUnreadEvent, mergeEvents } from '../policies/threadEvents';
  import type { ThreadEvent } from '../policies/threadModels';
  import { attachReadObserver } from '../readObserver';
  import {
    chatMessages,
    jumpToLatest,
    jumpToMessage,
    loadNewer,
    loadOlder,
    setAtBottom,
  } from '../stores/messages.svelte';
  import { chatPending } from '../stores/pending.svelte';
  import { chatRead, readTrackerApi, setConfirmedListener } from '../stores/readTracker.svelte';
  import { chatReactions, nextTarget, noteConfirmed } from '../stores/reactionSeen.svelte';
  import { noteMentionConfirmed } from '../stores/mentionSeen.svelte';
  import { mentionNotices, watchMentionNotices } from '../stores/mentionNotice.svelte';
  import { threadEvents } from '../stores/threadEvents.svelte';
  import type { ImConversation } from '../types';
  import DayDivider from './DayDivider.svelte';
  import EventRow from './EventRow.svelte';
  import JumpButtons from './JumpButtons.svelte';
  import MessageGroup from './MessageGroup.svelte';
  import NewDivider from './NewDivider.svelte';
  import PendingMessage from './PendingMessage.svelte';
  import SystemRow from './SystemRow.svelte';

  // Лента беседы (UI-SPEC §7.1-§7.5, §7.12; CHT-08, CHT-09). Открытие беседы (openConversation,
  // startTracking) делает оболочка ДО монтирования ленты; лента рисует chatMessages, прокручивает,
  // подгружает историю и подключает наблюдатель прочтения. Вызовы стора из $effect — в untrack.
  let {
    conversation,
    onretry,
    oncompose,
    events,
    dividerLabel,
    emptyState,
    ariaLabel = 'Сообщения беседы',
    onfile,
    onrequest,
    canForward = true,
    deleteFilesNote = null,
    errorText = 'Не удалось загрузить сообщения.',
    loadingLabel,
    closedPending = null,
    restoreAt = null,
    onanchor,
  }: {
    conversation: ImConversation | null;
    /** Повторить открытие беседы после ошибки первой загрузки. */
    onretry?: () => void;
    /** «Написать» в пустом состоянии «Нет выбранной беседы». */
    oncompose?: () => void;
    /**
     * События ветки в порядке сервера (Фаза 56, D-06). Те же события кладут в setThreadEvents: по ним
     * считаются прочтение и разделитель. Не переданы - обычная лента чата.
     */
    events?: ThreadEvent[];
    /** Подпись разделителя непрочитанного; по умолчанию «Новые сообщения». */
    dividerLabel?: string;
    /** Что показать под событиями, когда сообщений нет. */
    emptyState?: Snippet;
    ariaLabel?: string;
    /** Открыть файл события. */
    onfile?: (id: number) => void;
    /** Открыть заявку, названную в событии. */
    onrequest?: (id: number) => void;
    /** Есть ли пересылка у хоста: false убирает «Переслать». */
    canForward?: boolean;
    /** Что станет с файлами при удалении сообщения: строка подтверждения. */
    deleteFilesNote?: string | null;
    /** Первая загрузка не удалась. */
    errorText?: string;
    loadingLabel?: string;
    /** Подпись неотправленного в беседе только для чтения: повторить нельзя, только удалить. */
    closedPending?: string | null;
    /** Начальная позиция: прежнее место вместо разделителя или низа. Читается один раз. */
    restoreAt?: FeedPlace | null;
    /** Место в ленте после каждого замера видимой ленты. */
    onanchor?: (place: FeedPlace) => void;
  } = $props();

  const NEAR_TOP_PX = 120;

  let listEl: HTMLElement | undefined = $state();
  let nearBottom = $state(true);
  let unreadAbove = $state(false);
  let newCount = $state(0);
  /** seq сообщений, видимых в области ленты (для кнопки «К непрочитанной реакции»). */
  let visibleSeqs = $state(new Set<number>());
  let lastReactionSeq: number | undefined;

  // Не реактивное: служебное состояние прокрутки.
  let initialDone = false;
  let prevTailSeq: number | null = null;
  let prevPendingCount = 0;
  let paging = false;
  let lastClientHeight = 0;
  // Ленту скрывает приложение (display: none): высота нулевая, замеры по ней ложны, а движок
  // может сбросить прокрутку. Позиция запоминается последним замером на видимой ленте.
  let lastTop = 0;
  let wasHidden = false;
  /** Идёт подгрузка вниз: её сообщения ленту не прокручивают. */
  let pagingNewer = false;
  /** Начальная позиция задана: до того изменение размера ленту не двигает. */
  let positioned = false;
  /**
   * Прежнее место, пока человек не прокрутил ленту сам: поле ввода появляется позже ленты, картинки
   * догружаются, и без повторной постановки место бы уехало. `top` - прокрутка, которую поставили мы.
   */
  let held: { place: FeedPlace; top: number } | null = null;
  /** Ленту открыли скрытой: место ставится, когда её покажут. */
  let placeOnShow: FeedPlace | null = null;
  let listening = false;

  // Отдельный $derived: объект беседы меняется при каждом обновлении списка, id — нет.
  const convId = $derived(conversation?.id ?? null);
  const kind = $derived(conversation?.kind ?? 'dialog');
  const sameConv = $derived(
    conversation !== null && chatMessages.conversationId === conversation.id,
  );
  const messages = $derived(sameConv ? chatMessages.items : []);
  const feed = $derived.by(() => {
    const host = getChatHost();
    const plain = buildFeed(messages, { meId: host.userId() ?? 0, nowSec: host.now(), kind });
    const base = events
      ? mergeEvents(plain, events, {
          hasOlder: chatMessages.hasOlder,
          hasNewer: chatMessages.hasNewer,
        })
      : plain;
    // Граница разделителя берётся из readTracker (фиксируется при открытии), не из живого курсора.
    const { dividerSeq, dividerAuditId } = chatRead;
    if (dividerSeq === null && dividerAuditId === null) return base;
    return placeNewDivider(
      base,
      dividerSeq === null ? Infinity : dividerSeq - 1,
      dividerAuditId === null ? null : dividerAuditId - 1,
    );
  });
  const nowSec = $derived(getChatHost().now());
  const pending = $derived(
    conversation ? chatPending.items.filter((p) => p.conversationId === conversation.id) : [],
  );
  const hasNewDivider = $derived(feed.some((i) => i.type === 'new'));
  const empty = $derived(
    sameConv && !chatMessages.loading && !chatMessages.error && messages.length === 0,
  );
  const loadFailed = $derived(sameConv && chatMessages.error && messages.length === 0);
  const olderFailed = $derived(sameConv && chatMessages.olderError && messages.length > 0);
  const showUnread = $derived(hasNewDivider && unreadAbove);
  const showDown = $derived(!nearBottom || chatMessages.hasNewer);
  const reactionTarget = $derived(
    sameConv && chatReactions.conversationId === convId ? nextTarget(visibleSeqs) : null,
  );
  const showReaction = $derived(reactionTarget !== null);
  const reactionCount = $derived(
    sameConv && chatReactions.conversationId === convId ? chatReactions.items.length : 0,
  );

  function dividerEl(): HTMLElement | null {
    return listEl?.querySelector<HTMLElement>('#lk-chat-new-divider') ?? null;
  }

  function scrollToBottom(): void {
    if (!listEl) return;
    held = null;
    listEl.scrollTop = listEl.scrollHeight;
    nearBottom = true;
    setAtBottom(true);
  }

  function scrollToDivider(): boolean {
    const el = dividerEl();
    if (!el || !listEl) return false;
    held = null;
    // Разделитель в верхней трети области (§7.4).
    const top = el.getBoundingClientRect().top - listEl.getBoundingClientRect().top;
    listEl.scrollTop = Math.max(0, listEl.scrollTop + top - listEl.clientHeight / 3);
    return true;
  }

  /** Возвращает ленту на прежнее место; false - возвращаться не к чему. */
  function putPlace(place: FeedPlace): boolean {
    if (!listEl) return false;
    if (place.atBottom) {
      if (chatMessages.hasNewer) return false;
      scrollToBottom();
      return true;
    }
    // Само сообщение могли стереть навсегда: тогда следующее за ним.
    const row = Array.from(listEl.querySelectorAll<HTMLElement>('[data-seq]')).find(
      (el) => Number(el.dataset.seq) >= place.seq,
    );
    if (!row) return false;
    const top = row.getBoundingClientRect().top - listEl.getBoundingClientRect().top;
    listEl.scrollTop = Math.max(0, listEl.scrollTop + top - place.offset);
    held = { place, top: listEl.scrollTop };
    return true;
  }

  function measure(): void {
    if (!listEl || listEl.clientHeight === 0) return;
    lastTop = listEl.scrollTop;
    const near = isNearBottom({
      scrollHeight: listEl.scrollHeight,
      scrollTop: listEl.scrollTop,
      clientHeight: listEl.clientHeight,
    });
    nearBottom = near;
    setAtBottom(near);
    if (near) newCount = 0;
    const el = dividerEl();
    const view = listEl.getBoundingClientRect();
    const vis = new Set<number>();
    let first: FeedPlace | null = null;
    for (const m of listEl.querySelectorAll<HTMLElement>('[data-seq]')) {
      const r = m.getBoundingClientRect();
      if (r.bottom > view.top && r.top < view.bottom) vis.add(Number(m.dataset.seq));
      if (first === null && r.bottom > view.top) {
        first = { seq: Number(m.dataset.seq), offset: r.top - view.top };
      }
    }
    visibleSeqs = vis;
    if (first && positioned) {
      onanchor?.(held?.place ?? { ...first, atBottom: near && !chatMessages.hasNewer });
    }
    unreadAbove =
      el !== null && el.getBoundingClientRect().bottom < listEl.getBoundingClientRect().top;
  }

  /** Положение сообщения в содержимом ленты (от её начала); null — сообщения нет. */
  function offsetOf(el: HTMLElement | null): number | null {
    if (!el || !listEl) return null;
    return el.getBoundingClientRect().top - listEl.getBoundingClientRect().top + listEl.scrollTop;
  }

  /** Первое видимое сообщение: за него держится позиция при вставке сверху. */
  function visibleAnchor(): { seq: string; offset: number } | null {
    if (!listEl) return null;
    const top = listEl.getBoundingClientRect().top;
    for (const el of listEl.querySelectorAll<HTMLElement>('[data-seq]')) {
      if (el.getBoundingClientRect().bottom <= top) continue;
      const offset = offsetOf(el);
      return offset === null ? null : { seq: el.dataset.seq ?? '', offset };
    }
    return null;
  }

  /** Подгрузка вверх с сохранением позиции: Safari якорение не умеет (overflow-anchor: none). */
  async function pageOlder(): Promise<void> {
    if (!listEl || listEl.clientHeight === 0) return;
    if (paging || !chatMessages.hasOlder || chatMessages.loading) return;
    paging = true;
    const anchor = visibleAnchor();
    try {
      await loadOlder();
      await tick();
      if (listEl && anchor) {
        const newOffset = offsetOf(listEl.querySelector<HTMLElement>(`[data-seq="${anchor.seq}"]`));
        if (newOffset !== null && newOffset !== anchor.offset) {
          listEl.scrollTop = anchorScrollTop({
            prevOffset: anchor.offset,
            newOffset,
            scrollTop: listEl.scrollTop,
          });
        }
      }
    } finally {
      paging = false;
    }
    measure();
  }

  async function pageNewer(): Promise<void> {
    if (paging || !chatMessages.hasNewer || chatMessages.loading) return;
    paging = true;
    pagingNewer = true;
    const before = prevTailSeq;
    try {
      await loadNewer();
      // Эффект хвоста обязан отработать, пока pagingNewer ещё стоит.
      await tick();
    } finally {
      paging = false;
      pagingNewer = false;
    }
    measure();
    // Страница оказалась короткой, и до низа всё ещё рядом: прокрутки не будет, грузим дальше.
    if (nearBottom && prevTailSeq !== before) void pageNewer();
  }

  /** Лента короче области: прокрутки нет, значит подгружаем историю сами. */
  function fillIfShort(): void {
    if (listEl && listEl.scrollHeight <= listEl.clientHeight + NEAR_TOP_PX) void pageOlder();
  }

  /**
   * Высота области сменилась (появилось или выросло поле ввода): лента у низа остаётся у низа.
   * Событие scroll приходит раньше ResizeObserver, поэтому проверяют оба: иначе замер по новой
   * высоте снял бы nearBottom до того, как лента успела доехать.
   */
  function settleResize(): boolean {
    if (!listEl) return false;
    if (listEl.clientHeight === 0) {
      wasHidden = true;
      return true;
    }
    if (wasHidden) {
      wasHidden = false;
      lastClientHeight = listEl.clientHeight;
      restoreAfterHidden();
      return true;
    }
    if (listEl.clientHeight === lastClientHeight) return false;
    lastClientHeight = listEl.clientHeight;
    if (!positioned) return false;
    if (held && putPlace(held.place)) {
      measure();
      return true;
    }
    if (nearBottom && !chatMessages.hasNewer) {
      scrollToBottom();
      return true;
    }
    return false;
  }

  /** Лента снова видна: у низа — к низу (там могли прибавиться сообщения), иначе где были. */
  function restoreAfterHidden(): void {
    if (!listEl || !positioned) return;
    const place = placeOnShow;
    placeOnShow = null;
    if (place) {
      if (!putPlace(place) && !scrollToDivider()) scrollToBottom();
    } else if (nearBottom && !chatMessages.hasNewer) scrollToBottom();
    else listEl.scrollTop = lastTop;
    measure();
  }

  function onscroll(): void {
    if (!listEl) return;
    if (!settleResize()) {
      if (held && Math.abs(listEl.scrollTop - held.top) > 1) held = null;
      measure();
    }
    if (listEl.clientHeight === 0) return;
    if (listEl.scrollTop < NEAR_TOP_PX) void pageOlder();
    if (nearBottom) void pageNewer();
  }

  function jumpReaction(): void {
    if (convId === null) return;
    const seq = nextTarget(visibleSeqs, lastReactionSeq);
    if (seq === null) return;
    lastReactionSeq = seq;
    void jumpToMessage(convId, seq);
  }

  function jumpUnread(): void {
    scrollToDivider();
    measure();
  }

  async function jumpDown(): Promise<void> {
    // Хвоста в окне нет: сначала последняя страница, потом прокрутка.
    if (chatMessages.hasNewer) {
      await jumpToLatest();
      await tick();
    }
    newCount = 0;
    scrollToBottom();
    measure();
  }

  // Сообщение стёрто навсегда и исчезло из ленты (Фаза 52, D-10): позиция чтения не прыгает, фокус
  // со стёртой строки переходит на соседнюю. Эффект .pre видит ещё старый DOM, поэтому якорь и
  // фокус снимаются до перерисовки, а сдвиг применяется после неё. Анимации нет; тостов нет.
  let rowSeqs: number[] = [];
  let rowsConv: number | null = null;
  $effect.pre(() => {
    const next = messages.map((m) => m.seq);
    const cid = convId;
    untrack(() => {
      const prev = rowSeqs;
      rowSeqs = next;
      const sameRows = rowsConv === cid;
      rowsConv = cid;
      if (!listEl || !sameRows || !positioned || paging || prev.length === 0) return;
      const kept = new Set(next);
      if (!prev.some((s) => !kept.has(s))) return;
      const first = visibleAnchor();
      const holdSeq = removalAnchorSeq(prev, next, first ? Number(first.seq) : null);
      const focusedRow = document.activeElement?.closest<HTMLElement>('[data-seq]') ?? null;
      const focusedSeq =
        focusedRow && listEl.contains(focusedRow) ? Number(focusedRow.dataset.seq) : null;
      const focusTo = focusedSeq !== null && !kept.has(focusedSeq);
      const focusSeq = focusTo ? nextFocusSeq(prev, next, focusedSeq) : null;
      void tick().then(() => {
        if (!listEl) return;
        if (holdSeq !== null && first) {
          const newOffset = offsetOf(listEl.querySelector<HTMLElement>(`[data-seq="${holdSeq}"]`));
          if (newOffset !== null && newOffset !== first.offset) {
            listEl.scrollTop = anchorScrollTop({
              prevOffset: first.offset,
              newOffset,
              scrollTop: listEl.scrollTop,
            });
          }
        }
        if (focusTo) {
          const target =
            focusSeq === null
              ? listEl
              : (listEl.querySelector<HTMLElement>(`[data-seq="${focusSeq}"]`) ?? listEl);
          target.focus({ preventScroll: true });
        }
        measure();
      });
    });
  });

  // Другая беседа: прокрутка начинается заново.
  $effect(() => {
    void convId;
    untrack(() => {
      initialDone = false;
      positioned = false;
      prevTailSeq = null;
      knownEvents = null;
      prevPendingCount = 0;
      newCount = 0;
      nearBottom = true;
      unreadAbove = false;
    });
  });

  // Первая отрисовка окна: на разделитель «Новые сообщения», иначе вниз.
  $effect(() => {
    const ready = sameConv && !chatMessages.loading && !chatMessages.error;
    void messages.length;
    if (!ready) return;
    untrack(() => {
      if (initialDone) return;
      initialDone = true;
      prevTailSeq = messages.length > 0 ? messages[messages.length - 1].seq : 0;
      prevPendingCount = pending.length;
      if (events) knownEvents = new Set(events.map((e) => e.key));
      void tick().then(() => {
        if (restoreAt && !restoreAt.atBottom && listEl?.clientHeight === 0) {
          placeOnShow = restoreAt;
          wasHidden = true;
          nearBottom = false;
          setAtBottom(false);
        } else if (!(restoreAt && putPlace(restoreAt)) && !scrollToDivider()) scrollToBottom();
        positioned = true;
        measure();
        fillIfShort();
      });
    });
  });

  // Хвост ленты изменился: у низа едем вниз, иначе растёт счётчик на «↓» (§7.4).
  $effect(() => {
    const tail = messages.length > 0 ? messages[messages.length - 1].seq : null;
    const pendingCount = pending.length;
    untrack(() => {
      if (!initialDone) return;
      const sentNow = pendingCount > prevPendingCount;
      let grew = 0;
      let ownTail = false;
      if (prevTailSeq !== null && tail !== null && tail > prevTailSeq) {
        // Догруженное переходом к событию - не новые сообщения.
        const seenTail = Math.max(prevTailSeq, chatMessages.extendedSeq);
        for (const m of messages) {
          if (m.seq > seenTail) {
            grew += 1;
            if (m.isOwn) ownTail = true;
          }
        }
      }
      prevTailSeq = tail ?? prevTailSeq;
      prevPendingCount = pendingCount;
      const act = tailAction({
        grew,
        ownTail,
        sentNow,
        fromPage: pagingNewer,
        nearBottom,
        hasNewer: chatMessages.hasNewer,
      });
      if (act === 'bottom') {
        void tick().then(() => {
          scrollToBottom();
          measure();
        });
      } else if (act === 'count') {
        newCount += grew;
      }
    });
  });

  // Пришли события: у низа едем вниз, иначе чужие непрочитанные считаются на «↓» (UI-SPEC §3.4, §4).
  let knownEvents: Set<string> | null = null;
  $effect(() => {
    const list = events;
    untrack(() => {
      const known = knownEvents;
      if (!list || !initialDone) return;
      knownEvents = new Set(list.map((e) => e.key));
      if (known === null) return;
      const added = list.filter((e) => !known.has(e.key));
      const act = tailAction({
        grew: added.length,
        ownTail: false,
        sentNow: false,
        fromPage: false,
        nearBottom,
        hasNewer: chatMessages.hasNewer,
      });
      if (act === 'bottom') {
        void tick().then(() => {
          scrollToBottom();
          measure();
        });
      } else if (act === 'count') {
        newCount += added.filter((e) => isUnreadEvent(e, threadEvents.readAuditId)).length;
      }
    });
  });

  // Пометки «упоминание не получат» открытой беседы (G2). Чужая лента этот компонент не использует.
  $effect(() => {
    const id = convId;
    if (id === null) return;
    return untrack(() => watchMentionNotices(id));
  });

  // Пометка увеличивает высоту ленты без смены её области: у низа остаёмся у низа.
  $effect(() => {
    void mentionNotices.byMessage;
    untrack(() => {
      if (!positioned || !nearBottom || chatMessages.hasNewer) return;
      void tick().then(() => {
        scrollToBottom();
        measure();
      });
    });
  });

  // Переход по цитате ответа (RTE-06): прокрутка к сообщению и подсветка на 2 с. Только DOM.
  const HIGHLIGHT_MS = 2000;
  let hlTimer: ReturnType<typeof setTimeout> | null = null;
  let hlEl: HTMLElement | null = null;
  let lastFocusN = 0;
  let lastEventFocusN = threadEvents.focusReq?.n ?? 0;
  /** Подсвеченное событие (переход из полосы состояния). */
  let hlEvent = $state<string | null>(null);

  function clearHighlight(): void {
    if (hlTimer !== null) clearTimeout(hlTimer);
    hlTimer = null;
    hlEl?.removeAttribute('data-hl');
    hlEl = null;
    hlEvent = null;
  }

  /** Ставит строку в середину области. */
  function scrollToMiddle(el: HTMLElement): void {
    if (!listEl) return;
    held = null;
    const top = el.getBoundingClientRect().top - listEl.getBoundingClientRect().top;
    listEl.scrollTop = Math.max(
      0,
      listEl.scrollTop + top - (listEl.clientHeight - el.offsetHeight) / 2,
    );
  }

  $effect(() => {
    const req = chatMessages.focusReq;
    untrack(() => {
      if (!req || req.n === lastFocusN || !sameConv) return;
      lastFocusN = req.n;
      void tick().then(() => {
        const el = listEl?.querySelector<HTMLElement>(`[data-seq="${req.seq}"]`);
        if (!el || !listEl) return;
        scrollToMiddle(el);
        clearHighlight();
        el.setAttribute('data-hl', '');
        hlEl = el;
        hlTimer = setTimeout(clearHighlight, HIGHLIGHT_MS);
        measure();
      });
    });
  });

  // Переход к событию (jumpToEvent, UI-SPEC §3.3): середина, подсветка 2 с, фокус на строке.
  $effect(() => {
    const req = threadEvents.focusReq;
    untrack(() => {
      if (!req || req.n === lastEventFocusN || !sameConv) return;
      lastEventFocusN = req.n;
      const auditId = events?.find((e) => e.key === req.key)?.auditId ?? null;
      if (auditId === null) return;
      void tick().then(() => {
        const el = listEl?.querySelector<HTMLElement>(`[data-audit-id="${auditId}"]`);
        if (!el) return;
        scrollToMiddle(el);
        clearHighlight();
        hlEvent = req.key;
        hlTimer = setTimeout(clearHighlight, HIGHLIGHT_MS);
        if (!coveredByDialog(el)) el.focus({ preventScroll: true });
        measure();
      });
    });
  });

  onDestroy(() => {
    clearHighlight();
    if (listening) setConfirmedListener(null);
  });

  onMount(() => {
    if (!listEl) return;
    const detach = attachReadObserver(listEl, readTrackerApi);
    // Один слушатель подтверждённых просмотров: реакции и упоминания от правки гасятся вместе.
    // Пустая лента («Выберите беседу») его не занимает: рядом может быть открыт чат заявки.
    listening = conversation !== null;
    if (listening)
      setConfirmedListener((seqs) => {
        noteConfirmed(seqs);
        noteMentionConfirmed(seqs);
      });
    // Появилось или выросло поле ввода: лента у низа остаётся у низа.
    const ro = new ResizeObserver(() => {
      if (!settleResize() && positioned) measure();
    });
    ro.observe(listEl);
    // Картинка догрузилась после автоскролла (G-4): у низа остаёмся у низа. load и error не
    // всплывают, поэтому один слушатель на контейнере в фазе перехвата, а не onload на каждой.
    const onMediaSettled = (e: Event): void => {
      if ((e.target as HTMLElement | null)?.tagName !== 'IMG') return;
      if (held && positioned && listEl?.clientHeight && putPlace(held.place)) {
        measure();
        return;
      }
      if (
        !shouldStickOnMediaLoad({ positioned, nearBottom, hasNewer: chatMessages.hasNewer, paging })
      ) {
        // Содержимое сдвинулось без прокрутки: место запоминается по новому положению.
        if (positioned) measure();
        return;
      }
      const stick = (): void => {
        scrollToBottom();
        measure();
      };
      stick();
      // Плитка вместо картинки другой высоты, и её ещё нет: обработчик самой картинки сработает
      // после этого, поэтому tick() рано - браузер выполняет микрозадачи между обработчиками.
      if (e.type === 'error') setTimeout(stick);
    };
    listEl.addEventListener('load', onMediaSettled, true);
    listEl.addEventListener('error', onMediaSettled, true);
    const el = listEl;
    return () => {
      el.removeEventListener('load', onMediaSettled, true);
      el.removeEventListener('error', onMediaSettled, true);
      ro.disconnect();
      detach();
    };
  });
</script>

<div class="wrap">
  <!-- tabindex: на ленту уходит фокус, когда стёрта последняя строка в фокусе (Фаза 52). -->
  <div class="list" bind:this={listEl} {onscroll} role="log" tabindex="-1" aria-label={ariaLabel}>
    {#if !conversation}
      <div class="state">
        <span class="state-icon"><Icon name="compose" size={48} /></span>
        <p class="state-text">Выберите беседу слева или начните новую</p>
        {#if oncompose}
          <LkButton variant="secondary" onclick={oncompose}>Написать</LkButton>
        {/if}
      </div>
    {:else if loadFailed}
      <div class="state">
        <p class="state-title">{errorText}</p>
        {#if onretry}
          <LkButton variant="secondary" onclick={onretry}>Повторить</LkButton>
        {/if}
      </div>
    {:else if !sameConv || (chatMessages.loading && messages.length === 0)}
      <div class="state"><LkSpinner size={24} label={loadingLabel} /></div>
    {:else}
      {#if olderFailed}
        <div class="older-fail" role="status">
          <span>Не удалось загрузить более ранние сообщения.</span>
          <button type="button" class="link" onclick={() => void pageOlder()}>Повторить</button>
        </div>
      {/if}
      {#if empty && pending.length === 0 && !emptyState && !isRequest(kind)}
        <p class="empty">
          {#if isEveryone(kind)}Это начало комнаты «{conversation.title ?? ''}». Её видят все
            сотрудники, в том числе новые.{:else if isRoomLike(kind)}Это начало комнаты «{conversation.title ??
              ''}».{:else}Это начало вашего диалога. Напишите первое сообщение.{/if}
        </p>
      {/if}
      {#each feed as item (item.key)}
        {#if item.type === 'day'}
          <DayDivider tsSec={item.tsSec} {nowSec} />
        {:else if item.type === 'new'}
          <NewDivider label={dividerLabel} />
        {:else if item.type === 'system'}
          <SystemRow message={item.message} />
        {:else if item.type === 'event'}
          <EventRow
            event={item.event}
            highlighted={item.event.key === hlEvent}
            {onfile}
            {onrequest}
          />
        {:else if item.type === 'group'}
          <MessageGroup
            group={item}
            conv={conversation}
            writable={!conversation.readOnly}
            {canForward}
            {deleteFilesNote}
          />
        {/if}
      {/each}
      {#if empty && pending.length === 0}
        {#if emptyState}
          {@render emptyState()}
        {:else if isRequest(kind)}
          <p class="empty empty--title">Сообщений пока нет</p>
        {/if}
      {/if}
      {#each pending as p (p.clientMsgId)}
        <PendingMessage item={p} closedText={conversation.readOnly ? closedPending : null} />
      {/each}
    {/if}
  </div>
  <JumpButtons
    {showUnread}
    {showDown}
    {newCount}
    countLabel={events ? 'Новых' : undefined}
    {showReaction}
    {reactionCount}
    onreaction={jumpReaction}
    onunread={jumpUnread}
    ondown={() => void jumpDown()}
  />
</div>

<style>
  .wrap {
    position: relative;
    height: 100%;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }

  .list {
    flex: 1;
    min-height: 0;
    height: 100%;
    overflow-y: auto;
    overflow-anchor: none;
    padding-bottom: 8px;
    background: var(--lk-bg);
  }
  .list:focus-visible {
    outline: none;
    box-shadow: inset 0 0 0 2px var(--lk-focus);
  }

  .state {
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    padding: 24px;
    text-align: center;
  }

  .state-icon {
    display: inline-flex;
    color: var(--lk-text-3);
  }

  .state-text {
    margin: 0;
    color: var(--lk-text-2);
    font-size: 14px;
  }

  .state-title {
    margin: 0;
    color: var(--lk-text);
    font-size: 14px;
    font-weight: 600;
  }

  .empty {
    margin: 24px 16px;
    color: var(--lk-text-2);
    font-size: 14px;
    text-align: center;
  }

  .empty--title {
    color: var(--lk-text);
    font-weight: 600;
  }

  .older-fail {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 8px 16px;
    color: var(--lk-text-3);
    font-size: 12px;
  }

  .link {
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--lk-accent-text);
    font: inherit;
    font-weight: 600;
    text-decoration: underline;
    cursor: pointer;
  }

  .link:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus);
    border-radius: var(--lk-radius-sm);
  }
</style>
