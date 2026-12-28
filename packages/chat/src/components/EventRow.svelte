<script lang="ts">
  import Icon from '@trackly/link-design/Icon.svelte';
  import { iconName } from '@trackly/link-design/icons';
  import { watchClamp } from '../clampWatch';
  import { getChatHost } from '../host';
  import { fullDateTitle, timeHHmm } from '../policies/dates';
  import { classifyHref, linkParts } from '../policies/linkPolicy';
  import type { ThreadEvent } from '../policies/threadModels';
  import LinkConfirm from '../render/LinkConfirm.svelte';
  import { activateLink, keyActivateLink } from '../render/linkOpen';

  // Строка события (Фаза 56, D-05, UI-SPEC §2.1): рядовое - серая строка по центру, заметное -
  // линия по ширине с цветным статусом и комментарием под ней. Все тексты - текстовые узлы.
  // `data-audit-id` вместо атрибута номера сообщения: иначе наблюдатель чтения спутает их.
  // Миниатюры нет, имя файла - кнопка (DSN-05). Без обработчика имя и заявка - обычный текст.
  let {
    event,
    highlighted = false,
    onfile,
    onrequest,
    onlink,
  }: {
    event: ThreadEvent;
    /** Подсветка 2 с после перехода из полосы состояния; ставит и снимает лента. */
    highlighted?: boolean;
    onfile?: (id: number) => void;
    onrequest?: (id: number) => void;
    /** Чем открывать web и mailto вместо хоста; UNC, file:// и подмена всё равно через окно. */
    onlink?: (url: string) => void;
  } = $props();

  const notable = $derived(event.level === 'notable');
  const parts = $derived(event.comment ? linkParts(event.comment) : []);

  let secondEl = $state<HTMLElement>();
  let secondOpen = $state(false);
  let secondLong = $state(false);
  let commentEl = $state<HTMLElement>();
  let commentOpen = $state(false);
  let commentLong = $state(false);
  let confirmHref = $state<string | null>(null);

  // Раскрытый блок не меряется: признак «длинный» остаётся, иначе пропала бы кнопка «Свернуть».
  $effect(() => {
    void event.second;
    if (!secondEl || secondOpen) return;
    return watchClamp(secondEl, (v) => (secondLong = v));
  });
  $effect(() => {
    void event.comment;
    if (!commentEl || commentOpen) return;
    return watchClamp(commentEl, (v) => (commentLong = v));
  });

  function openLink(e: Event, href: string): void {
    const h = getChatHost();
    activateLink(e, href, href, (x) => (confirmHref = x), onlink ?? h.openExternal?.bind(h));
  }
</script>

{#snippet what()}
  {event.text}{#if event.file}{@const file = event.file}{' «'}{#if file.available && onfile}<button
        type="button"
        class="lnk"
        onclick={() => onfile(file.id)}>{file.name}</button
      >{:else}{file.name}{/if}{'»'}{/if}{#if event.request}{@const req =
      event.request}{' '}{#if onrequest}<button
        type="button"
        class="lnk"
        onclick={() => onrequest(req.id)}>{req.label}</button
      >{:else}{req.label}{/if}{/if}
{/snippet}

{#snippet more(open: boolean, toggle: () => void)}
  <button type="button" class="more" aria-expanded={open} onclick={toggle}
    >{open ? 'Свернуть' : 'Показать полностью'}</button
  >
{/snippet}

<div
  class="event {event.level} tone-{event.tone}"
  class:highlighted
  role="article"
  tabindex="-1"
  data-audit-id={event.auditId ?? undefined}
>
  <div class="head" title={fullDateTitle(event.atUtc)}>
    {#if notable}<span class="line"></span>{/if}
    <span class="cap">
      <span class="ico"><Icon name={iconName(event.icon)} size={notable ? 16 : 14} /></span>
      <span class="txt"
        ><span class="what">{@render what()}</span>{#if event.actor}<span class="who"
            >{' · '}{event.actor}</span
          >{/if}<span class="time">{' · '}{timeHHmm(event.atUtc)}</span></span
      >
    </span>
    {#if notable}<span class="line"></span>{/if}
  </div>

  {#if event.second}
    <div class="second" class:clamp={!secondOpen} bind:this={secondEl}>{event.second}</div>
    {#if secondLong}{@render more(secondOpen, () => (secondOpen = !secondOpen))}{/if}
  {/if}

  {#if event.comment}
    <div class="note">
      <span class="sr">Комментарий специалиста:</span>
      <div class="comment" class:clamp={!commentOpen} bind:this={commentEl}>
        {#each parts as p, i (i)}{#if p.href === null}{p.text}{:else}{@const href =
              p.href}{@const kind = classifyHref(href)}{#if kind === 'web' || kind === 'mail'}<a
                class="lnk"
                {href}
                target="_blank"
                rel="noopener noreferrer"
                title={href}
                onclick={(e) => openLink(e, href)}>{p.text}</a
              >{:else}<span
                class="lnk"
                role="link"
                tabindex="0"
                title={href}
                onclick={() => (confirmHref = href)}
                onkeydown={(e) => keyActivateLink(e, href, (x) => (confirmHref = x))}>{p.text}</span
              >{/if}{/if}{/each}
      </div>
      {#if commentLong}{@render more(commentOpen, () => (commentOpen = !commentOpen))}{/if}
    </div>
    <LinkConfirm href={confirmHref} onClose={() => (confirmHref = null)} />
  {/if}
</div>

<style>
  .event {
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: var(--lk-space-1) var(--lk-space-4);
    color: var(--lk-text-3);
    font-size: 12px;
    font-weight: 400;
    line-height: 16px;
    overflow-wrap: anywhere;
  }

  .notable {
    padding: var(--lk-space-4);
  }

  /* Без перехода: подсветка одинакова и при prefers-reduced-motion. */
  .highlighted {
    background: var(--lk-accent-soft);
  }

  .event:focus-visible {
    outline: none;
    box-shadow: inset 0 0 0 2px var(--lk-focus);
  }

  .tone-info {
    --ev-tone: var(--lk-info-text);
  }
  .tone-work {
    --ev-tone: var(--lk-warning-text);
  }
  .tone-success {
    --ev-tone: var(--lk-success-text);
  }
  .tone-danger {
    --ev-tone: var(--lk-danger-text);
  }
  .tone-neutral {
    --ev-tone: var(--lk-text-2);
  }

  .head {
    display: flex;
    justify-content: center;
    min-width: 0;
    max-width: 560px;
  }

  .notable .head {
    align-self: stretch;
    gap: var(--lk-space-3);
    max-width: none;
  }

  /* Линия стоит на середине первой строки подписи, даже если подпись перенеслась. */
  .line {
    flex: 1 1 0;
    min-width: 16px;
    height: 1px;
    margin-top: 8px;
    background: var(--lk-border);
  }

  .cap {
    display: flex;
    gap: var(--lk-space-1);
    min-width: 0;
  }

  .notable .cap {
    flex: 0 1 auto;
    gap: var(--lk-space-2);
    max-width: 80%;
  }

  .ico {
    flex: none;
    display: inline-flex;
    align-items: center;
    height: 16px;
    color: var(--ev-tone);
  }

  .txt {
    min-width: 0;
    text-align: center;
  }

  .notable .what {
    color: var(--ev-tone);
    font-weight: 600;
  }

  .notable .who {
    color: var(--lk-text-2);
  }

  .time {
    font-variant-numeric: tabular-nums;
  }

  .second {
    max-width: 560px;
    color: var(--lk-text-2);
    text-align: center;
    white-space: pre-wrap;
  }

  .notable .second {
    margin-top: var(--lk-space-1);
  }

  .second.clamp,
  .comment.clamp {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .second.clamp {
    -webkit-line-clamp: 3;
    line-clamp: 3;
  }

  .note {
    position: relative;
    max-width: min(560px, 100%);
    margin-top: var(--lk-space-2);
  }

  .comment {
    color: var(--lk-text);
    font-size: 14px;
    line-height: 20px;
    text-align: left;
    white-space: pre-wrap;
  }

  .comment.clamp {
    -webkit-line-clamp: 10;
    line-clamp: 10;
  }

  .lnk,
  .more {
    padding: 0;
    border: 0;
    border-radius: var(--lk-radius-sm);
    background: transparent;
    color: var(--lk-accent-text);
    font: inherit;
    cursor: pointer;
  }

  .lnk {
    max-width: 100%;
    text-align: inherit;
    text-decoration: none;
    font-variant-numeric: tabular-nums;
    overflow-wrap: anywhere;
  }

  .lnk:hover,
  .more:hover {
    text-decoration: underline;
  }

  /* В комментарии ссылка подчёркнута всегда, как в сообщении. */
  .comment .lnk {
    text-decoration: underline;
  }

  .more {
    margin-top: var(--lk-space-1);
    font-weight: 600;
  }

  .lnk:focus-visible,
  .more:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus);
  }

  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
</style>
