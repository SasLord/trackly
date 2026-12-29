<script lang="ts">
  import Icon from '@trackly/link-design/Icon.svelte';
  import { fullDateTitle, timeHHmm } from '../policies/dates';
  import { discard, retry } from '../stores/pending.svelte';
  import type { PendingMessage } from '../stores/pending.svelte';

  // Неотправленное сообщение в ленте (UI-SPEC §7.1, D-11, CHT-09): «Отправляется…» (часы) или
  // «Не отправлено» + «Повторить» · «Удалить». «Удалить» убирает локальную копию без подтверждения.
  // data-seq нет: на сервере сообщения ещё нет, читать нечего.
  // closedText - писать в беседу больше нельзя: своя подпись и без «Повторить».
  let { item, closedText = null }: { item: PendingMessage; closedText?: string | null } = $props();

  const failed = $derived(item.status === 'failed');
</script>

<div class="group own" data-pending={item.clientMsgId}>
  <div class="msg">
    <span class="av"></span>
    <div class="main">
      <p class="text">
        <span class="body">{item.previewText}</span>{#if !failed}<span class="meta"
            ><time title={fullDateTitle(item.createdAtSec)}>{timeHHmm(item.createdAtSec)}</time>
            <span class="clock" title="Отправляется…" role="status">
              <svg
                width="12"
                height="12"
                viewBox="0 0 20 20"
                fill="none"
                stroke="currentColor"
                stroke-width="1.5"
                stroke-linecap="round"
                stroke-linejoin="round"
                aria-hidden="true"
                focusable="false"
              >
                <circle cx="10" cy="10" r="7" />
                <path d="M10 6v4l2.5 1.5" />
              </svg>
              <span class="sr">Отправляется…</span>
            </span></span
          >{/if}
      </p>
      {#if failed}
        <div class="fail" role="status">
          <span class="warn"><Icon name="warning" size={12} /></span>
          <span class="fail-text">{closedText ?? 'Не отправлено'}</span>
          {#if closedText === null}
            <button type="button" class="link" onclick={() => retry(item.clientMsgId)}
              >Повторить</button
            >
          {/if}
          <button type="button" class="link" onclick={() => discard(item.clientMsgId)}
            >Удалить</button
          >
        </div>
      {/if}
    </div>
  </div>
</div>

<style>
  .group {
    padding: 0 16px;
    margin-top: 4px;
  }

  .msg {
    display: grid;
    grid-template-columns: 32px minmax(0, 1fr);
    column-gap: 12px;
    padding: 2px 8px;
    margin: 0 -8px;
    border-radius: var(--lk-radius-md);
  }

  .main {
    min-width: 0;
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

  .clock {
    display: inline-flex;
  }

  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }

  .fail {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 2px;
    font-size: 12px;
  }

  .warn {
    display: inline-flex;
    color: var(--lk-danger-text);
  }

  .fail-text {
    color: var(--lk-danger-text);
    font-weight: 600;
  }

  .link {
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--lk-accent-text);
    font: inherit;
    font-size: 12px;
    font-weight: 600;
    text-decoration: underline;
    cursor: pointer;
  }

  .link:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus);
    border-radius: var(--lk-radius-sm);
  }

  .group.own {
    border-left: 2px solid var(--lk-own-bar);
    padding-left: 14px;
  }
</style>
