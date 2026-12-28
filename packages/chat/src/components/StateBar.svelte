<script lang="ts">
  import Icon from '@trackly/link-design/Icon.svelte';
  import { iconName } from '@trackly/link-design/icons';
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import LkSpinner from '@trackly/link-design/LkSpinner.svelte';
  import { watchClamp } from '../clampWatch';
  import type { StateBarModel } from '../policies/threadModels';

  // Полоса состояния над лентой (Фаза 56, D-04, UI-SPEC §3) по готовой модели. С `targetKey` это
  // кнопка перехода к событию, без него - просто строка. `compact` (DSN-07) - одна строка 40px
  // вместе с кнопкой закрепа; порог высоты меряет ветка. Все тексты - текстовые узлы.
  let {
    model,
    compact = false,
    busy = false,
    pinned = null,
    onjump,
    onpinned,
    onrelated,
  }: {
    /** null - данные ещё не пришли: пустое место 40px, чтобы лента не прыгала. */
    model: StateBarModel | null;
    compact?: boolean;
    /** Лента догружается к событию; спиннер вместо иконки через 300 мс. */
    busy?: boolean;
    /** Закреп; рисуется только в compact, иначе под полосой стоит PinnedBar. */
    pinned?: { text: string } | null;
    onjump?: (key: string) => void;
    onpinned?: () => void;
    onrelated?: (id: number) => void;
  } = $props();

  const SPINNER_DELAY_MS = 300;

  const firstLine = $derived(
    model
      ? [model.status, model.place?.short, ...model.details].filter((s) => !!s).join(' · ')
      : '',
  );
  const comment = $derived(compact ? null : (model?.comment ?? null));
  // В одной строке комментария не видно: он остаётся в подсказке (§3.5).
  const title = $derived(
    model ? (compact && model.comment ? `${model.title}\n${model.comment}` : model.title) : '',
  );
  const pinLabel = $derived(pinned ? `Закреплённое сообщение: ${pinned.text}` : '');

  let spinning = $state(false);
  $effect(() => {
    if (!busy) return;
    const t = setTimeout(() => (spinning = true), SPINNER_DELAY_MS);
    return () => {
      clearTimeout(t);
      spinning = false;
    };
  });

  // Раскрыть комментарий здесь можно, только если перейти к событию нельзя (§3.3).
  let commentEl = $state<HTMLElement>();
  let expanded = $state(false);
  let long = $state(false);
  const canExpand = $derived(model !== null && model.targetKey === null && comment !== null);
  const open = $derived(expanded && canExpand);
  $effect(() => {
    void comment;
    if (!commentEl || open) return;
    return watchClamp(commentEl, (v) => (long = v));
  });
</script>

{#snippet body(m: StateBarModel)}
  <span class="main">
    <span class="ico"
      >{#if spinning}<LkSpinner size={16} />{:else}<Icon
          name={iconName(m.icon)}
          size={16}
        />{/if}</span
    >
    <span class="status">{m.status}</span>
    {#if m.place}<span class="sep">·</span><span class="place">{m.place.short}</span>{/if}
    {#each m.details as d, i (i)}
      <span class="sep">·</span><span class={d === m.date ? 'date' : 'part'}>{d}</span>
    {/each}
  </span>
  {#if comment && !open}
    <span class="comment clamp" bind:this={commentEl}>{comment}</span>
  {:else if comment}
    <!-- Прокрутка с клавиатуры: WebKit сам не даёт фокус прокручиваемому блоку. -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <span class="comment full" role="group" aria-label="Комментарий" tabindex="0">{comment}</span>
  {/if}
{/snippet}

<div class="bar tone-{model?.tone ?? 'neutral'}" class:compact data-state-bar>
  {#if model}
    {#if model.targetKey !== null}
      {@const key = model.targetKey}
      <button
        type="button"
        class="body"
        {title}
        aria-label="Состояние заявки: {firstLine}. Перейти к событию"
        aria-busy={busy ? 'true' : undefined}
        onclick={() => {
          if (!busy) onjump?.(key);
        }}>{@render body(model)}</button
      >
    {:else}
      <div class="body" {title}>{@render body(model)}</div>
    {/if}
    {#if canExpand && long}
      <span class="side"
        ><LkButton variant="ghost" aria-expanded={open} onclick={() => (expanded = !expanded)}
          >{open ? 'Свернуть' : 'Показать полностью'}</LkButton
        ></span
      >
    {/if}
    {#if model.related && onrelated}
      {@const related = model.related}
      <span class="side"
        ><LkButton variant="secondary" onclick={() => onrelated(related.id)}
          >{related.label}</LkButton
        ></span
      >
    {/if}
  {/if}
  {#if compact && pinned}
    <span class="side"
      ><button
        type="button"
        class="pin"
        title={pinLabel}
        aria-label={pinLabel}
        onclick={() => onpinned?.()}><Icon name="pin" size={16} /></button
      ></span
    >
  {/if}
</div>

<style>
  .bar {
    flex: none;
    display: flex;
    flex-wrap: wrap;
    align-items: stretch;
    min-height: 40px;
    box-sizing: border-box;
    background: var(--lk-surface);
    border-bottom: 1px solid var(--lk-border);
  }

  .compact {
    flex-wrap: nowrap;
    height: 40px;
  }

  .tone-info {
    --sb-tone: var(--lk-info-text);
  }
  .tone-work {
    --sb-tone: var(--lk-warning-text);
  }
  .tone-success {
    --sb-tone: var(--lk-success-text);
  }
  .tone-danger {
    --sb-tone: var(--lk-danger-text);
  }
  .tone-neutral {
    --sb-tone: var(--lk-text-2);
  }

  /* В узкой ветке кнопка справа уходит под строку, иначе обрезалась бы дата.
     Нижнее поле 7px: вместе с границей 1px выходит 40, 52 и 68px из UI-SPEC. */
  .body {
    flex: 1 1 280px;
    min-width: 0;
    display: flex;
    flex-direction: column;
    justify-content: center;
    box-sizing: border-box;
    margin: 0;
    padding: 8px var(--lk-space-4) 7px;
    border: 0;
    background: transparent;
    color: var(--lk-text-2);
    font: inherit;
    font-size: 14px;
    font-weight: 400;
    line-height: 20px;
    text-align: left;
  }

  button.body {
    cursor: pointer;
  }

  button.body:hover,
  .pin:hover {
    background: var(--lk-sunken);
  }

  .body:focus-visible,
  .full:focus-visible,
  .pin:focus-visible {
    outline: none;
    box-shadow: inset 0 0 0 2px var(--lk-focus);
  }

  .main {
    display: flex;
    align-items: center;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
  }

  .ico {
    flex: none;
    display: inline-flex;
    margin-right: var(--lk-space-2);
    color: var(--sb-tone);
  }

  .status {
    flex: none;
    color: var(--sb-tone);
    font-weight: 600;
  }

  .sep {
    flex: none;
    padding: 0 4px;
  }

  .date {
    flex: none;
    font-variant-numeric: tabular-nums;
  }

  /* Сначала целиком сжимается место, и только потом ФИО; статус и дата - никогда. */
  .place,
  .part {
    flex: 0 1 auto;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .place {
    flex-shrink: 1000000;
    min-width: 14px;
  }

  .part {
    min-width: 14px;
  }

  /* Отступ под текст статуса: иконка 16 и зазор 8. */
  .comment {
    margin-left: 24px;
    font-size: 12px;
    line-height: 16px;
    overflow-wrap: anywhere;
  }

  .clamp {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
  }

  .full {
    display: block;
    max-height: 160px;
    overflow-y: auto;
  }

  .side {
    flex: none;
    display: inline-flex;
    align-items: center;
    margin-left: auto;
    padding: 3px var(--lk-space-2) 4px 0;
  }

  .pin {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    padding: 0;
    border: 0;
    border-radius: var(--lk-radius-sm);
    background: transparent;
    color: var(--lk-text-2);
    cursor: pointer;
  }
</style>
