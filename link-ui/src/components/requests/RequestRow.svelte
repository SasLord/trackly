<script lang="ts">
  import Icon from '@trackly/link-design/Icon.svelte';
  import { getChatHost } from '@trackly/chat/host';
  import { listTime } from '@trackly/chat/policies/dates';
  import { bodyPlain } from '@trackly/chat/policies/draftDoc';
  import { rowBadges } from '@trackly/chat/policies/notifyBadge';
  import { previewLine, previewText, type Preview } from '@trackly/chat/policies/preview';
  import { isMuted, unreadStore } from '@trackly/requests/chat/unreadStore.svelte';
  import { eventText } from '@trackly/requests/historyLabels';
  import {
    requestStatusLabel,
    requestStatusTone,
    requestSubject,
    requestTypeLabel,
  } from '@trackly/requests/labels';
  import type { RequestFeedRowDto } from '@trackly/requests/types';
  import { requestTypeIcon } from '../../lib/requestTypeIcon';

  // Строка заявки (Фаза 57, D-06, UI-SPEC §2.2). Все тексты - текстовые узлы.
  let {
    row,
    selected = false,
    chatOpen = false,
    meId,
    tabindex = -1,
    onopen,
    onfocus,
  }: {
    row: RequestFeedRowDto;
    selected?: boolean;
    /** Чат этой заявки открыт: черновик виден в поле ввода, в строке он не нужен. */
    chatOpen?: boolean;
    meId: number | null;
    tabindex?: 0 | -1;
    onopen: (id: number) => void;
    onfocus?: (id: number) => void;
  } = $props();

  const id = $derived(row.request.id);
  const type = $derived(requestTypeLabel(row.request.requestType));
  const subject = $derived(requestSubject(row.request));
  const status = $derived(requestStatusLabel(row.request.status));
  // Тот же источник, что у кнопки в карточке: нажатие и откат видны в строке сразу.
  const muted = $derived(unreadStore.loaded ? isMuted(id) : row.muted);
  const badges = $derived(
    rowBadges({
      id,
      muted,
      unreadCount: row.unread,
      unreadMentionCount: row.mentions,
      unreadReactionCount: row.reactions,
    }),
  );
  const second = $derived(secondLine());

  function secondLine(): Preview {
    const draft = chatOpen || !row.draft ? '' : row.draft.body;
    const { last } = row;
    if (draft === '' && last?.event) {
      const { text, requestLabel, fileAfter } = eventText(last.event);
      const file = fileAfter ? ` «${last.event.attachment?.name}»` : '';
      const label = requestLabel === null ? '' : ` ${requestLabel}`;
      const own = meId !== null && last.authorUserId === meId;
      const who = own ? 'вы' : last.authorName?.trim();
      return {
        draft: false,
        prefix: '',
        text: text + file + label + (who ? ` · ${who}` : ''),
        italic: false,
      };
    }
    return previewLine(
      {
        // Автор сообщения назван всегда, как в комнате.
        kind: 'room',
        lastMessage: last && {
          kind: 'user',
          authorUserId: last.authorUserId,
          authorFullName: last.authorName,
          bodyText: last.bodyText,
          media: last.files,
          deleted: last.deleted,
        },
      },
      meId,
      previewText(draft, bodyPlain(draft)),
    );
  }

  const title = $derived.by(() => {
    const name = subject === '' ? type : `${type} · ${subject}`;
    const author = row.request.requesterName?.trim();
    return author ? `${name}. Автор: ${author}` : name;
  });
  const ariaLabel = $derived(
    [type, subject, `№${id}`, status].filter((part) => part !== '').join(', ') +
      (badges.count > 0 ? `, непрочитанных: ${badges.count}` : '') +
      (badges.mention ? ', вас упомянули' : '') +
      (badges.reaction ? ', новая реакция на ваше сообщение' : '') +
      (muted ? ', уведомления отключены' : ''),
  );
</script>

<button
  type="button"
  class="row"
  class:selected
  role="option"
  aria-selected={selected}
  aria-label={ariaLabel}
  {title}
  {tabindex}
  data-request={id}
  onclick={() => onopen(id)}
  onfocus={() => onfocus?.(id)}
>
  <span class="type-ic">
    <Icon name={requestTypeIcon(row.request.requestType)} size={20} />
  </span>
  <span class="head">
    {#if muted}<span class="mute-ic"><Icon name="bell-off" size={12} /></span>{/if}
    <span class="type">{type}</span>
    {#if subject !== ''}<span class="subj">· {subject}</span>{/if}
  </span>
  <span class="time">{listTime(getChatHost().now(), row.activityAtUtc)}</span>
  <span class="prev">
    {#if second.draft}<span class="dr">Черновик:</span>{/if}
    <span class="pt" class:it={second.italic}>{second.prefix}{second.text}</span>
  </span>
  <span class="badges">
    {#if badges.reaction}
      <span class="bdg" class:mute={badges.reactionMuted} title="Новая реакция на ваше сообщение"
        ><Icon name="heart" size={12} /></span
      >
    {/if}
    {#if badges.mention}<span class="bdg" title="Вас упомянули">@</span>{/if}
    {#if badges.count > 0}
      <span class="cnt" class:mute={badges.countMuted}
        >{badges.count > 99 ? '99+' : badges.count}</span
      >
    {/if}
  </span>
  <span class="foot">
    №{id} · <span class="status {requestStatusTone(row.request.status)}">{status}</span>
  </span>
</button>

<style>
  .row {
    /* Ширина за вычетом полей: button не растягивается сам. */
    width: calc(100% - 4px);
    margin: 1px 2px;
    display: grid;
    grid-template-columns: 20px minmax(0, 1fr) auto;
    grid-template-rows: 20px 20px 16px;
    column-gap: 8px;
    align-items: center;
    padding: 8px 12px;
    border: 0;
    border-radius: var(--lk-radius-md);
    background: transparent;
    color: var(--lk-side-text);
    font: inherit;
    line-height: 20px;
    text-align: left;
    cursor: pointer;
  }

  .row:hover {
    background: var(--lk-side-hover);
  }

  .row.selected {
    background: var(--lk-side-selected);
    box-shadow: inset 3px 0 0 var(--lk-accent-on-side);
  }

  .row:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus-side);
  }

  .row.selected:focus-visible {
    box-shadow:
      inset 3px 0 0 var(--lk-accent-on-side),
      0 0 0 2px var(--lk-focus-side);
  }

  .type-ic {
    grid-row: 1 / 4;
    align-self: start;
    display: inline-flex;
    color: var(--lk-side-text-2);
  }

  .head,
  .prev {
    display: flex;
    align-items: center;
    gap: 4px;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
  }

  .type {
    flex: none;
    font-weight: 600;
  }

  .subj,
  .pt {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .mute-ic {
    flex: none;
    display: inline-flex;
    color: var(--lk-side-text-2);
  }

  .time {
    justify-self: end;
    font-size: var(--lk-fs-caption);
    color: var(--lk-side-text-2);
    font-variant-numeric: tabular-nums;
  }

  .prev {
    color: var(--lk-side-text-2);
  }

  .dr {
    flex: none;
    font-weight: 600;
    color: var(--lk-side-text);
  }

  .it {
    font-style: italic;
  }

  .badges {
    display: flex;
    align-items: center;
    gap: 4px;
    justify-self: end;
  }

  .bdg,
  .cnt {
    flex: none;
    box-sizing: border-box;
    height: 20px;
    background: var(--lk-accent);
    color: var(--lk-on-accent);
    font: 600 12px/20px var(--lk-font);
  }

  .bdg {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 20px;
    border-radius: 50%;
  }

  .cnt {
    min-width: 20px;
    padding: 0 6px;
    border-radius: 10px;
    text-align: center;
    font-variant-numeric: tabular-nums;
  }

  .mute {
    background: var(--lk-sunken);
    color: var(--lk-text-2);
    border: 1px solid var(--lk-border);
    line-height: 18px;
  }

  .foot {
    grid-column: 2 / 4;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: var(--lk-fs-caption);
    line-height: 16px;
    color: var(--lk-side-text-2);
    font-variant-numeric: tabular-nums;
  }

  .status {
    font-weight: 600;
  }

  .status.info {
    color: var(--lk-info-text);
  }

  .status.warning {
    color: var(--lk-warning-text);
  }

  .status.success {
    color: var(--lk-success-text);
  }

  .status.danger {
    color: var(--lk-danger-text);
  }

  .status.muted {
    color: var(--lk-text-2);
  }
</style>
