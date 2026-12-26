<script lang="ts">
  import Icon from '@trackly/link-design/Icon.svelte';
  import { getChatHost } from '../host';
  import { byChar, normalizeEmojiChar, svgUrl } from '../emoji/emojiSet';
  import { classifyHref } from '../policies/linkPolicy';
  import { firstUnknownBlock, hasUnknownNode, unknownText } from '../policies/unknownNodes';
  import type { ImMessageAttachment } from '../types';
  import CodeBlockView from './CodeBlockView.svelte';
  import DocView from './DocView.svelte';
  import LinkConfirm from './LinkConfirm.svelte';
  import {
    activateLink,
    confirmOpener,
    keyActivateLink,
    linkRunTexts,
    type OpenConfirm,
  } from './linkOpen';
  import MessageMedia from './MessageMedia.svelte';
  import TableView from './TableView.svelte';

  // Рендер документа сообщения (RTE-01..05, 07, 08). Только привязки атрибутов Svelte и текстовые
  // узлы: ни innerHTML, ни сборки разметки строкой (T-49-13-1; гейт check-chat-render-safety).
  // Корень вызывается с `node` = узел `doc` и `ctx`; потомки получают тот же `ctx`.
  type Obj = Record<string, unknown>;
  interface Mark {
    type: string;
    attrs?: { href?: string };
  }
  interface Ctx {
    attachments: ImMessageAttachment[];
    messageId: number;
    conversationId: number;
    /** 1-3 эмодзи без текста: рисуем крупно. */
    bigEmoji: boolean;
    /** Открыть окно подтверждения корня (CR-01): у потомков своё окно не рисуется. */
    openConfirm: OpenConfirm;
    /** Неизвестный блочный узел, после которого встаёт плашка; null — такого нет. */
    noticeAt: Obj | null;
  }

  let {
    node,
    ctx,
    root = true,
    linkText,
    inline = false,
  }: {
    node: Obj;
    ctx: Omit<Ctx, 'bigEmoji' | 'openConfirm' | 'noticeAt'> & {
      bigEmoji?: boolean;
      openConfirm?: OpenConfirm;
      noticeAt?: Obj | null;
    };
    root?: boolean;
    /** Полный видимый текст ссылки, в которую входит этот text-узел (WR-02). */
    linkText?: string;
    /** Родитель — абзац или заголовок: незнакомый узел рисуется в строке. */
    inline?: boolean;
  } = $props();

  const kind = $derived(typeof node['type'] === 'string' ? (node['type'] as string) : '');
  const attrs = $derived(
    typeof node['attrs'] === 'object' && node['attrs'] !== null ? (node['attrs'] as Obj) : {},
  );
  const children = $derived(Array.isArray(node['content']) ? (node['content'] as Obj[]) : []);
  const marks = $derived(Array.isArray(node['marks']) ? (node['marks'] as Mark[]) : []);
  // Ссылка, разбитая метками на несколько text-узлов, сравнивается с адресом целиком (WR-02).
  const runs = $derived(linkRunTexts(children));
  const text = $derived(typeof node['text'] === 'string' ? (node['text'] as string) : '');
  const align = $derived(
    typeof attrs['textAlign'] === 'string' ? (attrs['textAlign'] as string) : '',
  );
  const indent = $derived(
    typeof attrs['indent'] === 'number' ? Math.min(4, Math.max(0, attrs['indent'] as number)) : 0,
  );
  const level = $derived(
    typeof attrs['level'] === 'number' ? Math.min(6, Math.max(1, attrs['level'] as number)) : 1,
  );
  const start = $derived(typeof attrs['start'] === 'number' ? (attrs['start'] as number) : 1);
  const meId = $derived(getChatHost().userId());

  /** Плоский текст узла для блока кода. */
  function plain(n: Obj): string {
    if (typeof n['text'] === 'string') return n['text'] as string;
    return Array.isArray(n['content']) ? (n['content'] as Obj[]).map(plain).join('') : '';
  }

  /** Только эмодзи (1-3), ни текста, ни медиа, ни прочего: крупные. */
  function onlyFewEmoji(doc: Obj): boolean {
    let emoji = 0;
    let other = false;
    const walk = (n: Obj) => {
      const t = n['type'];
      if (t === 'emoji') emoji += 1;
      else if (t === 'doc' || t === 'paragraph' || t === 'hardBreak') {
        /* контейнеры */
      } else other = true;
      if (Array.isArray(n['content'])) (n['content'] as Obj[]).forEach(walk);
    };
    walk(doc);
    return !other && emoji >= 1 && emoji <= 3;
  }

  // Окно подтверждения ссылки рисуется только в корне; потомки открывают его через ctx (CR-01).
  let confirmHref = $state<string | null>(null);
  const openOwn: OpenConfirm = (h) => (confirmHref = h);
  const opener = $derived(confirmOpener(root, openOwn, ctx.openConfirm));

  const big = $derived(root ? onlyFewEmoji(node) : (ctx.bigEmoji ?? false));
  // Плашка неизвестного узла одна на сообщение (RTE-16): место выбирает корень. Блочных
  // незнакомых узлов нет, а строчные есть — плашка в конце текста, перед вложениями.
  const noticeAt = $derived(root ? firstUnknownBlock(node) : (ctx.noticeAt ?? null));
  const noticeAtEnd = $derived(root && noticeAt === null && hasUnknownNode(node));
  const childCtx = $derived({ ...ctx, bigEmoji: big, openConfirm: opener, noticeAt });
  const inlineKids = $derived(kind === 'paragraph' || kind === 'heading');
  /** Совет зависит от хоста: в браузере обновлять Link незачем. */
  const notice = $derived(
    getChatHost().isLink
      ? 'Часть сообщения не показана — обновите Trackly Link'
      : 'Часть сообщения не показана — обновите страницу',
  );

  /** id медиа-узлов корня: image внутри текста, attachment блоками в конце. */
  function mediaIds(doc: Obj, type: string): number[] {
    const out: number[] = [];
    const walk = (n: Obj) => {
      if (n['type'] === type) {
        const a = n['attrs'];
        const id = typeof a === 'object' && a !== null ? (a as Obj)['attachmentId'] : null;
        if (typeof id === 'number') out.push(id);
      }
      if (Array.isArray(n['content'])) (n['content'] as Obj[]).forEach(walk);
    };
    walk(doc);
    return out;
  }
  const blockIds = $derived(root ? mediaIds(node, 'attachment') : []);

  function openLink(e: Event, href: string, visible: string) {
    const h = getChatHost();
    activateLink(e, href, visible, opener, h.openExternal?.bind(h));
  }
</script>

{#snippet marked(t: string, ms: Mark[], i: number)}
  {#if i >= ms.length}{t}{:else}
    {@const m = ms[i] as Mark}
    {#if m.type === 'bold'}<strong>{@render marked(t, ms, i + 1)}</strong>
    {:else if m.type === 'italic'}<em>{@render marked(t, ms, i + 1)}</em>
    {:else if m.type === 'underline'}<u>{@render marked(t, ms, i + 1)}</u>
    {:else if m.type === 'strike'}<s>{@render marked(t, ms, i + 1)}</s>
    {:else if m.type === 'subscript'}<sub>{@render marked(t, ms, i + 1)}</sub>
    {:else if m.type === 'superscript'}<sup>{@render marked(t, ms, i + 1)}</sup>
    {:else if m.type === 'code'}<code class="inline">{@render marked(t, ms, i + 1)}</code>
    {:else if m.type === 'link' && typeof m.attrs?.href === 'string'}
      {@const href = m.attrs.href}
      {@const linkKind = classifyHref(href)}
      {#if linkKind === 'web' || linkKind === 'mail'}
        <a
          class="lnk"
          {href}
          target="_blank"
          rel="noopener noreferrer"
          title={href}
          onclick={(e) => openLink(e, href, linkText ?? t)}>{@render marked(t, ms, i + 1)}</a
        >
      {:else}
        <span
          class="lnk"
          role="link"
          tabindex="0"
          title={href}
          onclick={() => opener(href)}
          onkeydown={(e) => keyActivateLink(e, href, opener)}>{@render marked(t, ms, i + 1)}</span
        >
      {/if}
    {:else}{@render marked(t, ms, i + 1)}{/if}
  {/if}
{/snippet}

{#snippet noticeBox()}
  <div class="notice" role="note">
    <span class="notice-icon"><Icon name="info" size={16} /></span>
    <span>{notice}</span>
  </div>
{/snippet}

{#snippet kids()}
  {#each children as c, i (i)}
    <DocView node={c} ctx={childCtx} root={false} linkText={runs[i]} inline={inlineKids} />
  {/each}
{/snippet}

{#if kind === 'doc'}
  <div class="doc">
    {@render kids()}
    {#if noticeAtEnd}{@render noticeBox()}{/if}
    {#if blockIds.length > 0}
      <MessageMedia
        attachments={ctx.attachments}
        messageId={ctx.messageId}
        conversationId={ctx.conversationId}
        ids={blockIds}
        mode="blocks"
      />
    {/if}
  </div>
{:else if kind === 'paragraph'}
  <p class="p ind{indent}" style:text-align={align || undefined}>{@render kids()}</p>
{:else if kind === 'heading'}
  <div
    class="h h{level} ind{indent}"
    role="heading"
    aria-level={level}
    style:text-align={align || undefined}
  >
    {@render kids()}
  </div>
{:else if kind === 'bulletList'}
  <ul class="list">{@render kids()}</ul>
{:else if kind === 'orderedList'}
  <ol class="list" {start}>{@render kids()}</ol>
{:else if kind === 'listItem'}
  <li class="li">{@render kids()}</li>
{:else if kind === 'blockquote'}
  <blockquote class="bq">{@render kids()}</blockquote>
{:else if kind === 'table'}
  <TableView {node} ctx={childCtx} />
{:else if kind === 'codeBlock'}
  <CodeBlockView text={plain(node)} />
{:else if kind === 'hardBreak'}
  <br />
{:else if kind === 'text'}
  {@render marked(text, marks, 0)}
{:else if kind === 'mention'}
  {@const label = typeof attrs['label'] === 'string' ? (attrs['label'] as string) : ''}
  {@const mine = attrs['kind'] === 'user' && attrs['userId'] === meId && meId !== null}
  <span class="chip" class:mine>@{label}</span>
{:else if kind === 'emoji'}
  {@const ch = typeof attrs['char'] === 'string' ? (attrs['char'] as string) : ''}
  {@const item = byChar.get(normalizeEmojiChar(ch))}
  {@const url = item ? svgUrl(item.hex) : ''}
  {#if url}
    <img
      class="emoji"
      class:big
      src={url}
      alt={ch}
      draggable="false"
      width={big ? 32 : 20}
      height={big ? 32 : 20}
    />
  {:else}{ch}{/if}
{:else if kind === 'image'}
  {@const id = typeof attrs['attachmentId'] === 'number' ? (attrs['attachmentId'] as number) : 0}
  <MessageMedia
    attachments={ctx.attachments}
    messageId={ctx.messageId}
    conversationId={ctx.conversationId}
    ids={[id]}
    mode="inline"
  />
{:else}
  <!-- Незнакомый узел (RTE-16): его текст на своём месте, ничего не пропадает молча. -->
  {@const body = unknownText(node, !inline)}
  {#if inline}{body}{:else}
    {#if body}<div class="unknown">{body}</div>{/if}
    {#if node === ctx.noticeAt}{@render noticeBox()}{/if}
  {/if}
{/if}

{#if root}
  <LinkConfirm href={confirmHref} onClose={() => (confirmHref = null)} />
{/if}

<style>
  .doc {
    min-width: 0;
  }

  .p {
    margin: 0;
    white-space: pre-wrap;
  }

  .doc :global(.p + .p),
  .doc :global(.p + .list),
  .doc :global(.list + .p) {
    margin-top: 4px;
  }

  .ind1 {
    padding-left: 24px;
  }
  .ind2 {
    padding-left: 48px;
  }
  .ind3 {
    padding-left: 72px;
  }
  .ind4 {
    padding-left: 96px;
  }

  .h {
    margin: 8px 0 4px;
    color: var(--lk-text);
    font-weight: 600;
  }
  .h1 {
    font-size: var(--lk-h1-fs);
    line-height: var(--lk-h1-lh);
  }
  .h2 {
    font-size: var(--lk-h2-fs);
    line-height: var(--lk-h2-lh);
  }
  .h3 {
    font-size: var(--lk-h3-fs);
    line-height: var(--lk-h3-lh);
  }
  .h4 {
    font-size: var(--lk-h4-fs);
    line-height: var(--lk-h4-lh);
  }
  .h5 {
    font-size: var(--lk-h5-fs);
    line-height: var(--lk-h5-lh);
  }
  .h6 {
    font-size: var(--lk-h6-fs);
    line-height: var(--lk-h6-lh);
  }

  .list {
    margin: 0;
    padding-left: 20px;
  }
  .doc :global(.li + .li) {
    margin-top: 4px;
  }
  /* Нумерация: счётчик list-item браузера сам сбрасывается на каждом ol и учитывает start, поэтому
     многоуровневый счётчик даёт 1., 1.1., 1.2., 2. без своих сбросов. Метка стоит абсолютно слева
     от содержимого пункта: вёрстка не зависит от пробельных узлов и от float-меты сообщения.
     У li остаётся display: list-item: при block счётчик list-item не растёт. */
  .doc :global(ol.list) {
    padding-left: 32px;
    list-style: none;
  }
  .doc :global(ol.list > li.li) {
    position: relative;
    display: list-item;
    list-style: none;
  }
  .doc :global(ol.list > li.li::before) {
    content: counters(list-item, '.') '.';
    position: absolute;
    top: 0;
    right: 100%;
    padding-right: 6px;
    color: var(--lk-text-2);
    text-align: right;
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }
  .li :global(.p) {
    margin: 0;
  }

  .bq {
    margin: 4px 0;
    padding-left: 12px;
    border-left: 3px solid var(--lk-border-strong);
    color: var(--lk-text-2);
  }

  .inline {
    padding: 0 4px;
    background: var(--lk-sunken);
    border-radius: var(--lk-radius-sm);
    font-family: ui-monospace, 'SF Mono', Menlo, Consolas, monospace;
    font-size: 14px;
  }

  .lnk {
    color: var(--lk-accent-text);
    text-decoration: underline;
    cursor: pointer;
  }

  .chip {
    padding: 0 4px;
    border-radius: var(--lk-radius-sm);
    background: var(--lk-accent-soft);
    color: var(--lk-accent-text);
    font-size: 14px;
    font-weight: 600;
  }

  .chip.mine {
    background: var(--lk-mention-soft, color-mix(in srgb, var(--lk-accent) 30%, transparent));
    color: var(--lk-text);
  }

  .unknown {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .notice {
    display: flex;
    align-items: center;
    gap: 8px;
    width: fit-content;
    max-width: 100%;
    margin: 4px 0;
    padding: 4px 8px;
    background: var(--lk-sunken);
    border-radius: var(--lk-radius-md);
    color: var(--lk-text-2);
    font-size: 12px;
    line-height: 16px;
    white-space: normal;
  }

  .notice-icon {
    display: inline-flex;
    flex: none;
    color: var(--lk-text-3);
  }

  .emoji {
    width: 20px;
    height: 20px;
    vertical-align: -4px;
  }

  .emoji.big {
    width: 32px;
    height: 32px;
    vertical-align: -8px;
  }
</style>
