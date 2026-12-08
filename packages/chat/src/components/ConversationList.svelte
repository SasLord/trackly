<script lang="ts">
  import { draftPreviewFor } from '../stores/drafts.svelte';
  import type { ImConversation } from '../types';
  import ConversationRow from './ConversationRow.svelte';

  // Список бесед (UI-SPEC §6.2): закреплённые блоком сверху, затем остальные в порядке сервера.
  let {
    conversations,
    selectedId = null,
    meId,
    grouped = true,
    onopen,
    oncontextmenu,
  }: {
    conversations: ImConversation[];
    selectedId?: number | null;
    meId: number | null;
    /** false — без блока закреплённых (результаты поиска). */
    grouped?: boolean;
    onopen: (c: ImConversation) => void;
    oncontextmenu?: (c: ImConversation, e: MouseEvent) => void;
  } = $props();

  const pinned = $derived(grouped ? conversations.filter((c) => c.pinnedAtUtc != null) : []);
  const rest = $derived(
    grouped ? conversations.filter((c) => c.pinnedAtUtc == null) : conversations,
  );

  function onkeydown(e: KeyboardEvent): void {
    if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return;
    const box = e.currentTarget as HTMLElement;
    const rows = Array.from(box.querySelectorAll<HTMLElement>('[role="option"]'));
    const i = rows.indexOf(document.activeElement as HTMLElement);
    const next = e.key === 'ArrowDown' ? i + 1 : i - 1;
    if (next < 0 || next >= rows.length) return;
    e.preventDefault();
    rows[next].focus();
  }
</script>

<div class="list" role="listbox" aria-label="Беседы" tabindex="-1" {onkeydown}>
  {#if pinned.length > 0}
    <div class="pinned">
      {#each pinned as c (c.id)}
        <ConversationRow
          conversation={c}
          selected={c.id === selectedId}
          {meId}
          draft={draftPreviewFor(c.id) ?? undefined}
          {onopen}
          {oncontextmenu}
        />
      {/each}
    </div>
  {/if}
  {#each rest as c (c.id)}
    <ConversationRow
      conversation={c}
      selected={c.id === selectedId}
      {meId}
      draft={draftPreviewFor(c.id) ?? undefined}
      {onopen}
      {oncontextmenu}
    />
  {/each}
</div>

<style>
  .pinned {
    margin-bottom: 8px;
    padding-bottom: 8px;
    border-bottom: 1px solid var(--lk-border);
  }
</style>
