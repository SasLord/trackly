<script lang="ts">
  import { tick } from 'svelte';
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import LkSpinner from '@trackly/link-design/LkSpinner.svelte';
  import { formatDateTimeShort } from '@trackly/kit/utils/date';
  import type { AttachmentHistoryEventDto } from '@trackly/attachments/types';
  import { requestsFeed } from '@trackly/requests/feed.svelte';
  import { entryText, eventText, mergedIntoId } from '@trackly/requests/historyLabels';
  import { requestCard, retryHistory } from '../../lib/requestCard.svelte';
  import { openRequest } from '../../lib/requestsNav.svelte';

  // «История» заявки (Фаза 57, UI-SPEC §3.4). Все тексты - текстовые узлы.
  let {
    onfile,
  }: {
    /** Открыть файл заявки. Без обработчика имя - обычный текст. */
    onfile?: (id: number) => void;
  } = $props();

  interface Row {
    at: number;
    text: string;
    file?: { id: number; name: string; open: boolean };
    who?: string | null;
    mergedInto?: number | null;
  }

  const rows = $derived.by((): Row[] => {
    const { entries, files } = requestCard.history ?? { entries: [], files: [] };
    return [
      // События файлов берутся из истории вложений: там есть имя и известно, жив ли файл.
      ...entries
        .filter((e) => !e.action.startsWith('custom:attachment_'))
        .map((e) => ({ at: e.createdAtUtc, text: entryText(e), mergedInto: mergedIntoId(e) })),
      ...files.map(fileRow),
    ].sort((a, b) => a.at - b.at);
  });

  function fileRow(e: AttachmentHistoryEventDto): Row {
    const { text, fileAfter } = eventText({
      action: `attachment_${e.action}`,
      attachment: { name: e.name },
    });
    const open = e.state === 'active' || (e.state === 'deleted' && requestsFeed.role === 'admin');
    return {
      at: e.createdAtUtc,
      text,
      file: fileAfter ? { id: e.attachmentId, name: e.name, open } : undefined,
      who: e.userName,
    };
  }

  let heading = $state<HTMLElement>();

  function retry(): void {
    retryHistory();
    // Кнопка исчезает: фокус остаётся в разделе, а не уходит в начало окна.
    void tick().then(() => heading?.focus());
  }
</script>

<section>
  <h3 tabindex="-1" bind:this={heading}>История</h3>
  {#if requestCard.historyError}
    <div class="failed">
      <span>Не удалось загрузить историю.</span>
      <LkButton onclick={retry}>Повторить</LkButton>
    </div>
  {:else if requestCard.history === null}
    <LkSpinner size={16} label="Загрузка истории…" />
  {:else if rows.length === 0}
    <p class="empty">История пуста</p>
  {:else}
    <ul>
      {#each rows as row, i (i)}
        {@const { file, mergedInto } = row}
        <li>
          {formatDateTimeShort(row.at)} — {row.text}{#if file}{' «'}{#if file.open && onfile}<button
                type="button"
                onclick={() => onfile(file.id)}>{file.name}</button
              >{:else}{file.name}{/if}{'»'}{/if}{row.who
            ? `; ${row.who}`
            : ''}{#if mergedInto}{'; '}<button
              type="button"
              onclick={() => openRequest(mergedInto, { tab: 'info', focus: true })}
              >Заявка №{mergedInto}</button
            >{/if}
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style lang="scss">
  section {
    display: grid;
    justify-items: start;
    gap: var(--lk-space-2);
  }

  h3 {
    margin: 0;
    font-size: var(--lk-fs-body);
    font-weight: 600;
  }

  h3:focus-visible {
    outline: 2px solid var(--lk-focus);
    outline-offset: 2px;
    border-radius: var(--lk-radius-sm);
  }

  .failed {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--lk-space-3);
    color: var(--lk-text-2);
  }

  .empty {
    margin: 0;
    color: var(--lk-text-2);
  }

  ul {
    display: grid;
    gap: var(--lk-space-1);
    min-width: 0;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    overflow-wrap: anywhere;
    font-variant-numeric: tabular-nums;
  }

  button {
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--lk-accent-text);
    font: inherit;
    text-align: left;
    overflow-wrap: anywhere;
    cursor: pointer;
  }

  button:hover {
    text-decoration: underline;
  }

  button:focus-visible {
    outline: 2px solid var(--lk-focus);
    outline-offset: 1px;
    border-radius: var(--lk-radius-sm);
  }
</style>
