<script lang="ts">
  import Avatar from '@trackly/link-design/Avatar.svelte';
  import Icon from '@trackly/link-design/Icon.svelte';
  import { fullDateTitle, timeHHmm } from '../policies/dates';
  import type { FeedGroup } from '../policies/feed';
  import { ownTick } from '../policies/feed';
  import type { TickConv } from '../policies/feed';
  import DocView from '../render/DocView.svelte';
  import type { ImMessage } from '../types';

  // Группа сообщений одного автора (UI-SPEC §7.1). Тело — документ (DocView, без innerHTML) либо
  // запасной текстовый узел с white-space: pre-wrap. Мета (время, ✓/✓✓) на каждом
  // сообщении; data-seq у всех сообщений, включая собственные: на нём держится прочтение (D-05).
  let { group, conv }: { group: FeedGroup; conv: TickConv } = $props();

  const name = $derived(group.authorFullName ?? '');
  // Документ сообщения; при ошибке разбора или чужом формате — прежний обычный текст.
  function parsedDoc(m: ImMessage): Record<string, unknown> | null {
    try {
      const v: unknown = JSON.parse(m.bodyJson);
      if (typeof v !== 'object' || v === null) return null;
      const d = (v as Record<string, unknown>)['doc'];
      return typeof d === 'object' && d !== null && (d as Record<string, unknown>)['type'] === 'doc'
        ? (d as Record<string, unknown>)
        : null;
    } catch {
      return null;
    }
  }

  const avatarId = $derived(group.authorUserId ?? group.firstId);
</script>

<div class="group" class:own={group.isOwn} data-group={group.key}>
  {#each group.messages as m, i (m.id)}
    {@const tick = ownTick(m, conv)}
    {@const doc = parsedDoc(m)}
    <div class="msg" data-seq={m.seq}>
      <span class="av">
        {#if i === 0 && !group.continued}
          <Avatar kind="person" {name} id={avatarId} size={32} />
        {/if}
      </span>
      <div class="main">
        {#if i === 0 && !group.continued && group.showAuthor}
          <div class="author">{name}</div>
        {/if}
        <div class="text">
          {#if doc}<span class="body doc"
              ><DocView
                node={doc}
                ctx={{
                  attachments: m.attachments ?? [],
                  messageId: m.id,
                  conversationId: m.conversationId,
                }}
              /></span
            >{:else}<span class="body">{m.bodyText}</span>{/if}<span class="meta">
            <time
              datetime={new Date(m.createdAtUtc * 1000).toISOString()}
              title={fullDateTitle(m.createdAtUtc)}>{timeHHmm(m.createdAtUtc)}</time
            >
            {#if tick === 'sent'}<span class="tick" title="Отправлено"
                ><Icon name="check" size={12} /></span
              >{:else if tick === 'read'}<span class="tick read" title="Прочитано"
                ><Icon name="check-double" size={14} /></span
              >{/if}
          </span>
        </div>
      </div>
    </div>
  {/each}
</div>

<style>
  .group {
    padding: 0 16px;
    margin-top: 12px;
  }

  .msg {
    display: grid;
    grid-template-columns: 32px minmax(0, 1fr);
    column-gap: 12px;
    padding: 2px 8px;
    margin: 0 -8px;
    border-radius: var(--lk-radius-md);
  }

  .msg:first-child {
    padding-top: 4px;
  }

  .msg:hover {
    background: color-mix(in srgb, var(--lk-sunken) 55%, transparent);
  }

  .av {
    display: inline-flex;
    align-items: flex-start;
  }

  /* Текст на всю ширину строки: время у правого края строки, а не посреди ленты. */
  .main {
    min-width: 0;
  }

  .author {
    color: var(--lk-text);
    font-size: 14px;
    font-weight: 600;
  }

  .text {
    margin: 0;
    color: var(--lk-text);
    font-size: 14px;
    line-height: 20px;
    overflow-wrap: anywhere;
  }

  .body {
    white-space: pre-wrap;
  }

  .body.doc {
    display: block;
    white-space: normal;
  }

  /* Мета справа внизу: плавает у конца текста, последняя строка не наезжает на неё. */
  .meta {
    float: right;
    margin: 4px 0 0 12px;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    color: var(--lk-text-3);
    font-size: 12px;
    line-height: 16px;
    font-variant-numeric: tabular-nums;
  }

  .tick {
    display: inline-flex;
  }

  .tick.read {
    color: var(--lk-accent-text);
  }

  /* Свои (D-12): А — черта слева на всю группу, Б и В — подложка на всю строку. */
  :global(.lk-root[data-dir='A']) .group.own {
    border-left: 2px solid var(--lk-own-bar);
    padding-left: 14px;
  }

  :global(.lk-root[data-dir='B']) .group.own,
  :global(.lk-root[data-dir='V']) .group.own {
    background: var(--lk-own);
  }
</style>
