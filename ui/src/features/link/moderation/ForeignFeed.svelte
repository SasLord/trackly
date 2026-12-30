<script lang="ts">
  // Открытая чужая лента в Trackly (фаза 52, планы 16 и 45; ADM-04, UI-SPEC §5.4). Здесь только
  // то, что у клиентов разное: полоса Trackly (назад, путь, «Обновить»), остров ДС Link с
  // направлением из настроек и тосты kit. Сама лента — общее тело ForeignFeedBody (D-25).
  // Заявка (Фаза 56, D-24): шапку, события и полосу состояния строят те же функции, что и в ней
  // самой. Имя файла в событии здесь текст: сервер расследования отдаёт только файлы сообщений.
  import { onDestroy, onMount } from 'svelte';
  import Button from '@trackly/kit/components/Button.svelte';
  import { pushToast } from '@trackly/kit/stores/toast.svelte';
  import { themeStore } from '@trackly/kit/stores/theme.svelte';
  import { apiCall } from '@trackly/transport/client';
  import LkRoot from '@trackly/link-design/LkRoot.svelte';
  import { DEFAULT_PREFS, normalizePrefs, type LinkPrefs } from '@trackly/link-design/prefs';
  import ForeignFeedBody from '@trackly/chatmod/ForeignFeedBody.svelte';
  import { PATH_TEXT } from '@trackly/chatmod/foreignFeedView';
  import { requestTitle } from '@trackly/chatmod/investigationView';
  import type { ModConversationOpenResponse } from '@trackly/chatmod/modApi';
  import {
    BACK_TO_LIST,
    BACK_TO_REQUESTS,
    REFRESH_BUTTON,
    REQUEST_DELETE_NOTE,
    REQUEST_FEED_EMPTY,
    requestMergedLine,
  } from '@trackly/chatmod/texts';
  import { buildStateBar } from '@trackly/requests/chat/stateBar';
  import { toThreadEvents } from '@trackly/requests/chat/threadEvent';

  interface Props {
    /** Результат открытия беседы (запись в журнале уже сделана карточкой «Открыть беседу»). */
    opened: ModConversationOpenResponse;
    /** «К списку бесед» или «К списку заявок». Esc ленту не закрывает. */
    onBack: () => void;
  }
  const { opened, onBack }: Props = $props();

  let body = $state<ReturnType<typeof ForeignFeedBody> | null>(null);
  let refreshing = $state(false);

  // Направление острова — серверная настройка link_prefs_get; нет команды или ошибка — «А».
  let prefs = $state<LinkPrefs>(DEFAULT_PREFS);
  let alive = true;

  const request = $derived(opened.request ?? null);
  const rawEvents = $derived(opened.events ?? []);
  const forRequest = $derived(
    request === null
      ? {}
      : {
          requestHeader: {
            title: requestTitle(request.id, request.requestType),
            author: request.authorName,
            deleted: request.deleted,
          },
          events: toThreadEvents(rawEvents, { meId: null }),
          stateBar: buildStateBar({
            // Указано ли устройство, ответ не говорит: 0 вместо null, чтобы полоса не утверждала
            // «устройство не указано».
            request: { ...request, printerDeviceId: 0 },
            repair: {
              requestId: request.id,
              currentPlacePath: request.placePath,
              visits: [{ returnedAtUtc: null, servicePlacePath: request.servicePlacePath }],
            },
            events: rawEvents,
            nowSec: Math.floor(Date.now() / 1000),
          }),
          deleteNote: REQUEST_DELETE_NOTE,
          emptyText:
            request.mergedIntoRequestId === null
              ? REQUEST_FEED_EMPTY
              : requestMergedLine(request.mergedIntoRequestId),
        },
  );

  async function loadPrefs(): Promise<void> {
    try {
      const res = await apiCall<unknown>('link_prefs_get', {});
      if (alive) prefs = normalizePrefs(res);
    } catch {
      // ошибка чтения: остаётся направление по умолчанию, без сообщения
    }
  }

  onMount(() => {
    void loadPrefs();
  });

  onDestroy(() => {
    alive = false;
  });
</script>

<div class="foreign-feed">
  <div class="strip">
    <Button variant="ghost" size="sm" onclick={onBack}>
      <svg
        class="back-chevron"
        width="14"
        height="14"
        viewBox="0 0 16 16"
        fill="none"
        aria-hidden="true"
      >
        <path
          d="M10 4L6 8l4 4"
          stroke="currentColor"
          stroke-width="1.75"
          stroke-linecap="round"
          stroke-linejoin="round"
        />
      </svg>
      {#if request}{BACK_TO_REQUESTS}{:else}{BACK_TO_LIST}{/if}
    </Button>
    <span class="path" title={PATH_TEXT}>{PATH_TEXT}</span>
    <Button variant="ghost" size="sm" loading={refreshing} onclick={() => void body?.refresh()}>
      {REFRESH_BUTTON}
    </Button>
  </div>

  <div class="island">
    <LkRoot dir={prefs.direction} theme={themeStore.resolved}>
      <ForeignFeedBody
        bind:this={body}
        bind:refreshing
        {opened}
        onToast={pushToast}
        {...forRequest}
      />
    </LkRoot>
  </div>
</div>

<style lang="scss">
  .foreign-feed {
    display: flex;
    flex-direction: column;
    flex: 1 1 auto;
    min-height: 0;
  }

  .strip {
    flex: none;
    height: 40px;
    box-sizing: border-box;
    display: flex;
    align-items: center;
    gap: var(--tr-space-sm);
    padding: 0 12px;
    background: var(--tr-surface);
    border-bottom: 1px solid var(--tr-border);
  }

  .back-chevron {
    margin-right: 4px;
    vertical-align: -2px;
  }

  .path {
    flex: 1 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 14px;
    color: var(--tr-text-secondary);
  }

  // Остров на всю оставшуюся высоту, без полей и рамки (UI-SPEC §5.4).
  .island {
    flex: 1 1 auto;
    min-height: 0;
  }
</style>
