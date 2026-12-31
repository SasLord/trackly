<script lang="ts">
  // Plan 06-05: строка списка заявок.
  // По паттерну CartridgeListRow.svelte.
  // Plan 28-01 (D-03): rebuilt on shared TableRow primitive per ActListRow.svelte
  // precedent — bespoke two-line `.row` div replaced with a 4-column <TableRow>
  // (Тип/Описание/Автор/Статус). TableRow does not forward arbitrary attrs
  // (onclick/role/tabindex) to its own <tr> — row click/keyboard-select is wired
  // on the <td> cells we own here (onclick on every cell for full-row mouse click;
  // role="button"+tabindex+onkeydown on the first cell as the single keyboard
  // entry point, mirroring the previous single-div tab-stop).
  import Badge from '@trackly/kit/components/Badge.svelte';
  import TableRow from '@trackly/kit/components/TableRow.svelte';
  import UnreadBadge from '@trackly/kit/components/UnreadBadge.svelte';
  import { unreadFor } from '@trackly/requests/chat/unreadStore.svelte';
  import {
    requestStatusLabel,
    requestStatusVariant,
    requestSubject,
    requestTypeLabel,
  } from '@trackly/requests/labels';
  import {
    matchInShown,
    searchFieldLabel,
    type MatchParts,
    type RequestSearchMatch,
  } from '@trackly/requests/searchMatch';
  import { splitSnippet } from '@trackly/chat/policies/search';
  import type { RequestDto } from '../../bindings-phase6';

  interface Props {
    request: RequestDto;
    selected: boolean;
    onclick: () => void;
    /** Строка найдена поиском: поле и место совпадения. */
    match?: RequestSearchMatch | null;
  }

  const { request, selected, onclick, match = null }: Props = $props();

  const statusVariant = $derived(requestStatusVariant(request.status));
  const statusLabel = $derived(requestStatusLabel(request.status));
  const typeLabel = $derived(requestTypeLabel(request.requestType));

  // D-REG-03: restore variant of ad_register — distinct chip from first-time register.
  const isAdRestore = $derived(
    request.requestType === 'ad_register' && request.adSubtype === 'restore',
  );

  // Краткое описание: ad_register — запрошенное ФИО; cartridge_replace — принтер; free_form — description (truncated)
  const shortDesc = $derived(
    request.requestType === 'ad_register'
      ? (request.description ?? request.requesterName ?? '')
      : request.requestType === 'cartridge_replace'
        ? requestSubject(request)
        : (request.description ?? ''),
  );

  // Совпадение подсвечено на месте, если его там видно; иначе «Описание» показывает его фрагмент.
  const found = $derived(match && splitSnippet(match.snippet, match.matchStart, match.matchLen));
  // Колонка автора узкая: в ней видно только начало фамилии.
  const inAuthor = $derived(
    found && match?.field === 'author' && found.before === ''
      ? matchInShown(request.requesterName ?? '', found)
      : null,
  );
  /** Поле, которое показывает «Описание». */
  const descField = $derived(
    request.requestType === 'cartridge_replace' ? 'subject' : 'description',
  );
  const inDesc = $derived(
    found && match?.field === descField ? matchInShown(shortDesc, found) : null,
  );
  const elsewhere = $derived(
    match && !inAuthor && !inDesc
      ? `${searchFieldLabel(match.field, request.requestType)}: `
      : null,
  );
  // Полный текст, а не фрагмент, если он есть в самой строке.
  const descTitle = $derived(
    match && elsewhere !== null && match.field !== descField
      ? elsewhere + match.snippet
      : shortDesc,
  );

  // Относительная дата
  function relativeDate(utcSeconds: number): string {
    const now = Math.floor(Date.now() / 1000);
    const diff = now - utcSeconds;
    if (diff < 60) return 'только что';
    if (diff < 3600) return `${Math.floor(diff / 60)} мин. назад`;
    if (diff < 86400) return `${Math.floor(diff / 3600)} ч. назад`;
    const days = Math.floor(diff / 86400);
    if (days < 7) return `${days} дн. назад`;
    const d = new Date(utcSeconds * 1000);
    return `${String(d.getUTCDate()).padStart(2, '0')}.${String(d.getUTCMonth() + 1).padStart(2, '0')}.${d.getUTCFullYear()}`;
  }

  // Счётчик — серверный (D-19); у заявок ad_register чата нет (D-05).
  const unread = $derived(request.requestType === 'ad_register' ? 0 : unreadFor(request.id));

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      onclick();
    }
  }
</script>

<!-- Чужой текст: только текстовые узлы вокруг <mark>. -->
{#snippet marked(parts: MatchParts)}
  {parts.before}{#if parts.match !== ''}<mark>{parts.match}</mark>{/if}{parts.after}
{/snippet}

<TableRow {selected} class="request-row">
  <!-- UAT (Заявки): Автор (с датой) is now the first column, so the single
       keyboard entry point (role=button/tabindex/onkeydown) lives here. -->
  <td
    id="request-row-{request.id}"
    class="cell cell-author"
    class:has-unread={unread > 0}
    role="button"
    tabindex="0"
    aria-pressed={selected}
    {onclick}
    onkeydown={handleKeydown}
  >
    {#if inAuthor}{@render marked(inAuthor)}{:else}{request.requesterName ?? '—'}{/if}
    <span class="cell-date">{relativeDate(request.createdAtUtc)}</span>
  </td>
  <td class="cell-type" {onclick}>
    <!-- Inner flex wrapper stacks the two badges; the <td> itself stays a
         normal table-cell so it participates in the table's column-width model
         (a `display:flex` <td> is pulled out of that model and breaks
         distribution + row borders at wide widths — the Acts row never does
         this). -->
    <div class="type-badges">
      <Badge variant="default" size="sm">{typeLabel}</Badge>
      {#if isAdRestore}
        <Badge variant="warning" size="sm">Восстановление доступа</Badge>
      {/if}
    </div>
  </td>
  <td class="cell cell-desc" title={descTitle} {onclick}
    >{#if elsewhere !== null && found}{elsewhere}{@render marked(
        found,
      )}{:else if inDesc}{@render marked(inDesc)}{:else}{shortDesc}{/if}</td
  >
  <td class="cell cell-status" {onclick}>
    <div class="status-badges">
      <Badge variant={statusVariant}>{statusLabel}</Badge>
      <UnreadBadge count={unread} label="Непрочитанных в чате" />
    </div>
  </td>
</TableRow>

<style lang="scss">
  // TableRow renders its own <tr> (a DIFFERENT Svelte scope-hash than this file) —
  // caller-supplied class needs `:global()`, and the ancestor part of the selector
  // must stay in THIS file's scope: `.request-row :global(> td)`, never
  // `:global(.request-row > td)` (specificity trap, see TableRow.svelte contract).
  :global(tr.request-row) {
    cursor: pointer;
  }

  // Base cell: ellipsis-truncating elastic column, exactly like ActListRow's
  // `.cell` (max-width:0 lets the browser's table-layout:auto shrink/grow these
  // predictably so the fixed/content columns get their space and the two
  // elastic columns — Автор, Описание — share the remainder). Applied to
  // Автор/Описание/Статус; the Тип cell opts out (it holds badges, not text).
  .cell {
    font-size: var(--tr-font-size-body);
    color: var(--tr-text-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 0;
  }

  // Тип: content-sized table-cell (no max-width:0, no ellipsis). The inner
  // .type-badges flex column does the vertical stacking so the <td> keeps
  // normal table-cell semantics.
  .type-badges {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--tr-space-2xs);
  }

  .cell-desc {
    color: var(--tr-text-secondary);
    font-size: var(--tr-font-size-label);
  }

  mark {
    background: var(--tr-accent-soft);
    color: var(--tr-text-primary);
  }

  .cell-author {
    // UAT: Автор is the first column and the single keyboard entry point.
    &:focus-visible {
      // ring теперь на уровне строки, см. TableRow.svelte .tr-row:has(:focus-visible) (Gap 4, план 30-05)
      // check-focus-outline: ignore
      outline: none;
    }
  }

  .cell-date {
    display: block;
    color: var(--tr-text-tertiary);
    font-size: var(--tr-font-size-label);
  }

  // Статус: fixed-width column (base .cell supplies nowrap/ellipsis; the width
  // override wins the column budget, same pattern as ActListRow's .cell-count).
  .cell-status {
    width: 150px;
  }

  .status-badges {
    display: flex;
    align-items: center;
    gap: var(--tr-space-xs);
  }

  // Второй, не цветовой признак непрочитанного (WCAG 1.4.1).
  .cell-author.has-unread {
    font-weight: var(--tr-font-weight-semibold);
  }
</style>
