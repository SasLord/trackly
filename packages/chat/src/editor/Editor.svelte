<script lang="ts" module>
  import type { Editor as TipEditor } from '@tiptap/core';

  /** Что Composer узнаёт о редакторе: для подсказки под полем, чипов файлов и кнопок. */
  export interface EditorState {
    empty: boolean;
    inList: boolean;
    inCodeBlock: boolean;
    inTable: boolean;
    suggestOpen: boolean;
    /** id картинок вставленных в текст (D-05). */
    insertedIds: number[];
  }

  /** Команды редактора для Composer и панели «Aa» (план 15). */
  export interface EditorApi {
    focus(): void;
    insertEmoji(char: string): void;
    openMention(): void;
    /** Поповер ссылки (Ctrl/Cmd+K, кнопки панели и плавающего меню). */
    openLinkPopover(): void;
    insertImage(attachmentId: number): void;
    getJSON(): unknown;
    clear(): void;
    /** Заменить содержимое (restore, чужая правка); не порождает onDoc. */
    setContent(doc: unknown): void;
    /**
     * Заменить содержимое и начать историю отмены заново (вход в правку и выход из неё, C-WR-03):
     * Ctrl+Z не возвращает документ другого режима. Не порождает onDoc.
     */
    resetContent(doc: unknown): void;
    isActive(name: string, attrs?: Record<string, unknown>): boolean;
    /** Живой редактор для панели форматирования; null до монтирования и после destroy. */
    instance(): TipEditor | null;
  }
</script>

<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { Editor, getMarkRange, mergeAttributes } from '@tiptap/core';
  import type { EditorView } from '@tiptap/pm/view';
  import { isInTable, selectionCell } from '@tiptap/pm/tables';
  import type { SuggestionProps } from '@tiptap/suggestion';
  import { mayTakeFocus } from '@trackly/kit/utils/focusGuard';
  import LkMenu from '@trackly/link-design/LkMenu.svelte';
  import { attachmentUrl } from '@trackly/attachments/api';
  import { byChar, normalizeEmojiChar, svgUrl, type EmojiItem } from '../emoji/emojiSet';
  import { composerKeyAction } from '../policies/composerKeys';
  import { showPlaceholder } from '../policies/placeholder';
  import {
    canMentionAllFor,
    MENTION_ALL_LABEL,
    pickableIndex,
    type MentionItem,
    type MentionMember,
    type PeopleSource,
    type ThreadPerson,
  } from '../policies/mentionList';
  import { tableMenuItems, type TableMenuId, type TableMenuItem } from '../policies/tableMenu';
  import { getChatHost } from '../host';
  import { withoutHistory } from './historyReset';
  import { REFRESH_DEBOUNCE_MS } from '../stores/conversations.svelte';
  import { fetchMembers } from '../stores/membership.svelte';
  import { subscribeFrames, subscribeResync } from '../stores/realtime.svelte';
  import { useEmoji } from '../stores/emojiRecent.svelte';
  import { Emoji } from './extensions/emoji';
  import { EmojiAutoReplace } from './extensions/emojiAutoReplace';
  import { EmojiSuggest } from './extensions/emojiSuggest';
  import { EmojiSystem } from './extensions/emojiSystem';
  import { AttachmentImage } from './extensions/image';
  import { Limits, type LimitReason } from './extensions/limits';
  import { Linkify, linkWordBefore } from './extensions/linkify';
  import { mentionSuggestExtension, openMentionList } from './extensions/mentionSuggest';
  import { Paste } from './extensions/paste';
  import { TablePaste } from './extensions/tablePaste';
  import { PhysicalKeys } from './extensions/physicalKeys';
  import { buildExtensions } from './extensions/schema';
  import EmojiSuggestList from './EmojiSuggestList.svelte';
  import FloatingMenu from './FloatingMenu.svelte';
  import LinkPopover from './LinkPopover.svelte';
  import MentionList from './MentionList.svelte';
  import { menuSelection, readTableContext, runTableAction } from './tableActions';
  import TableHandle from './TableHandle.svelte';
  import Toolbar from './Toolbar.svelte';

  // Поверхность TipTap-редактора (Фаза 49, план 14). Editor создаётся в onMount и лежит в
  // $state.raw: прокси руны над экземпляром ломает ProseMirror. Смену беседы делает
  // {#key conversationId} в Composer: редактор пересоздаётся. Записей в сторы из $effect нет.
  let {
    conversationId,
    isRoom,
    mentions = false,
    peopleSource = null,
    placeholder,
    disabled = false,
    initialDoc,
    onDoc,
    onState,
    onReady,
    onSubmit,
    toolbarOpen = false,
    isMac = false,
    onLimit = null,
    onRefuse = null,
    editing = false,
    onEditAction = null,
  }: {
    conversationId: number;
    isRoom: boolean;
    /** Упоминания вне комнаты (Фаза 56). */
    mentions?: boolean;
    /** Люди для «@» вместо участников комнаты; читается один раз при монтировании. */
    peopleSource?: PeopleSource | null;
    placeholder: string;
    disabled?: boolean;
    initialDoc: unknown;
    /** Документ изменился: JSON `editor.getJSON()` (чистку делает toWireDoc). */
    onDoc: (json: unknown) => void;
    onState: (s: EditorState) => void;
    onReady: (api: EditorApi) => void;
    /** Enter / Ctrl+Enter вне списка подсказок. */
    onSubmit: () => void;
    /** Панель «Aa» раскрыта (состояние хранит Composer). */
    toolbarOpen?: boolean;
    isMac?: boolean;
    onLimit?: ((reason: LimitReason) => void) | null;
    /** Вставка таблицы отклонена по пределу (D-08): готовый текст. */
    onRefuse?: ((text: string) => void) | null;
    /** Фаза 50 (D-03): идёт правка сообщения. */
    editing?: boolean;
    /** ↑ в пустом поле / Esc в правке; true — клавиша обработана. */
    onEditAction?: ((a: 'editLast' | 'cancelEdit') => boolean) | null;
  } = $props();

  let host: HTMLDivElement | undefined = $state();
  let editor: TipEditor | null = $state.raw(null);
  let empty = $state(true);
  /** Растёт с каждой транзакцией: панель и плавающее меню пересчитывают нажатость кнопок. */
  let rev = $state(0);

  interface LinkUi {
    range: { from: number; to: number };
    href: string;
    text: string;
    existing: boolean;
    anchor: { left: number; bottom: number };
  }
  let linkUi: LinkUi | null = $state(null);

  function openLink(): void {
    const ed = editor;
    if (!ed || ed.isDestroyed || !ed.isEditable) return;
    const sel = ed.state.selection;
    let range = { from: sel.from, to: sel.to };
    let href = '';
    let existing = false;
    if (ed.isActive('link')) {
      existing = true;
      href = String(ed.getAttributes('link').href ?? '');
      const r = getMarkRange(sel.$from, ed.schema.marks.link);
      if (r) range = r;
    }
    const text = ed.state.doc.textBetween(range.from, range.to, ' ');
    const c = ed.view.coordsAtPos(range.from);
    linkUi = { range, href, text, existing, anchor: { left: c.left, bottom: c.bottom } };
  }

  interface TableMenuUi {
    /** Кнопка «⋯» или точка на экране. */
    anchor: HTMLElement | { x: number; y: number };
    items: TableMenuItem[];
  }
  /** Меню таблицы (D-02): один экземпляр на три входа. */
  let tableMenu: TableMenuUi | null = $state.raw(null);

  function openTableMenu(anchor: TableMenuUi['anchor']): void {
    const ed = editor;
    if (!ed || ed.isDestroyed || !ed.isEditable) return;
    const ctx = readTableContext(ed.state);
    if (ctx) tableMenu = { anchor, items: tableMenuItems(ctx) };
  }

  function pickTableAction(id: string): void {
    tableMenu = null;
    // Меню при закрытии возвращает фокус: действие идёт после этого.
    void tick().then(() => {
      const ed = editor;
      if (!ed || ed.isDestroyed) return;
      runTableAction(ed, id as TableMenuId);
      ed.commands.focus();
    });
  }

  /** Правый клик в ячейке; вне таблицы остаётся системное меню. */
  function onContextMenu(view: EditorView, event: MouseEvent): boolean {
    const cell = event.target instanceof globalThis.Element ? event.target.closest('td, th') : null;
    if (!view.editable || !cell || !view.dom.contains(cell)) return false;
    event.preventDefault();
    const cellPos = view.posAtDOM(cell, 0) - 1;
    const at = view.posAtCoords({ left: event.clientX, top: event.clientY });
    const sel = menuSelection(view.state, cellPos, at?.pos ?? null);
    if (sel) view.dispatch(view.state.tr.setSelection(sel));
    view.focus();
    openTableMenu({ x: event.clientX, y: event.clientY });
    return true;
  }

  /** Shift+F10 и клавиша «Меню»: меню под текущей ячейкой. */
  function openTableMenuAtCell(view: EditorView): boolean {
    if (!view.editable || !isInTable(view.state)) return false;
    const cell = view.nodeDOM(selectionCell(view.state).pos);
    if (!(cell instanceof HTMLElement)) return false;
    const r = cell.getBoundingClientRect();
    openTableMenu({ x: r.left, y: r.bottom + 4 });
    return true;
  }

  interface MentionUi {
    items: MentionItem[];
    index: number;
    rect: globalThis.DOMRect | null;
    command: (item: MentionItem) => void;
  }
  interface EmojiUi {
    items: EmojiItem[];
    index: number;
    rect: globalThis.DOMRect | null;
    command: (item: EmojiItem) => void;
  }
  let mention: MentionUi | null = $state(null);
  let emojiList: EmojiUi | null = $state(null);
  let members: MentionMember[] = $state([]);
  let people: ThreadPerson[] = $state.raw([]);
  let canAll = $state(false);

  function emojiUrl(char: string): string {
    const item = byChar.get(normalizeEmojiChar(char));
    return item ? svgUrl(item.hex) : '';
  }

  /** Редакторская версия картинки в тексте: превью вложения по id (адрес собираем сами). */
  const EditorImage = AttachmentImage.extend({
    renderHTML({ node, HTMLAttributes }) {
      const id = (node.attrs as { attachmentId: number | null }).attachmentId;
      return [
        'img',
        mergeAttributes(HTMLAttributes, {
          class: 'inline-image',
          'data-attachment-id': String(id ?? ''),
          alt: '',
          src: id ? attachmentUrl(id, 'thumb') : '',
        }),
      ];
    },
  });

  function publish(): void {
    const ed = editor;
    if (!ed) return;
    const sel = ed.state.selection.$from;
    const ids: number[] = [];
    ed.state.doc.descendants((n) => {
      if (n.type.name === 'image') {
        const id = (n.attrs as { attachmentId: number | null }).attachmentId;
        // G-12: копий одной картинки может быть несколько; «вставлено» — пока есть хотя бы одна.
        if (id && !ids.includes(id)) ids.push(id);
      }
      return true;
    });
    let inList = false;
    let inTable = false;
    for (let d = sel.depth; d > 0; d -= 1) {
      const t = sel.node(d).type.name;
      if (t === 'bulletList' || t === 'orderedList') inList = true;
      if (t === 'table') inTable = true;
    }
    empty = showPlaceholder(ed.state.doc);
    onState({
      empty: ed.isEmpty,
      inList,
      inCodeBlock: sel.parent.type.name === 'codeBlock',
      inTable,
      suggestOpen: mention !== null || emojiList !== null,
      insertedIds: ids,
    });
  }

  function listKeys<T>(
    state: { items: T[]; index: number; command: (i: T) => void },
    set: (index: number) => void,
    close: () => void,
    event: KeyboardEvent,
    /** Куда попадает выбор: список с подписями групп их пропускает. */
    land: ((from: number, step: 1 | -1) => number) | null = null,
  ): boolean {
    const n = state.items.length;
    if (event.key === 'Escape') {
      close();
      return true;
    }
    if (n === 0) return false;
    if (event.key === 'ArrowDown') {
      set(land ? land(state.index + 1, 1) : (state.index + 1) % n);
      return true;
    }
    if (event.key === 'ArrowUp') {
      set(land ? land(state.index - 1, -1) : (state.index - 1 + n) % n);
      return true;
    }
    if (event.key === 'Enter' || event.key === 'Tab') {
      state.command(state.items[state.index] as T);
      return true;
    }
    return false;
  }

  function mentionRender() {
    return {
      onStart: (p: SuggestionProps<MentionItem, MentionItem>) => {
        mention = {
          items: p.items,
          index: pickableIndex(p.items, 0, 1),
          rect: p.clientRect?.() ?? null,
          command: p.command,
        };
        publish();
      },
      onUpdate: (p: SuggestionProps<MentionItem, MentionItem>) => {
        const keep = mention ? Math.min(mention.index, Math.max(p.items.length - 1, 0)) : 0;
        mention = {
          items: p.items,
          index: pickableIndex(p.items, keep, 1),
          rect: p.clientRect?.() ?? null,
          command: p.command,
        };
      },
      onKeyDown: ({ event }: { event: KeyboardEvent }) => {
        const m = mention;
        if (!m) return false;
        return listKeys(
          m,
          (i) => (mention = { ...m, index: i }),
          () => {
            mention = null;
            publish();
          },
          event,
          (from, step) => pickableIndex(m.items, from, step),
        );
      },
      onExit: () => {
        mention = null;
        publish();
      },
    };
  }

  function emojiRender() {
    return {
      onStart: (p: SuggestionProps<EmojiItem, EmojiItem>) => {
        emojiList = {
          items: p.items,
          index: 0,
          rect: p.clientRect?.() ?? null,
          command: p.command,
        };
        publish();
      },
      onUpdate: (p: SuggestionProps<EmojiItem, EmojiItem>) => {
        const keep = emojiList ? Math.min(emojiList.index, Math.max(p.items.length - 1, 0)) : 0;
        emojiList = {
          items: p.items,
          index: keep,
          rect: p.clientRect?.() ?? null,
          command: p.command,
        };
      },
      onKeyDown: ({ event }: { event: KeyboardEvent }) => {
        const m = emojiList;
        if (!m) return false;
        return listKeys(
          m,
          (i) => (emojiList = { ...m, index: i }),
          () => {
            emojiList = null;
            publish();
          },
          event,
        );
      },
      onExit: () => {
        emojiList = null;
        publish();
      },
    };
  }

  onMount(() => {
    const el = host;
    if (!el) return;
    let alive = true;
    const me = getChatHost().userId();
    // Участники для «@»: состав меняют другие, поэтому он перечитывается по сигналам.
    let membersRequest = 0;
    let membersTimer: ReturnType<typeof setTimeout> | undefined;
    let offMembers: (() => void)[] = [];
    const withMentions = isRoom || mentions;
    const source = peopleSource;
    if (withMentions) {
      const cid = conversationId;
      const loadPeople = async (from: PeopleSource): Promise<void> => {
        const mine = ++membersRequest;
        const list = await from.load().catch(() => null);
        if (!alive || mine !== membersRequest || list === null) return;
        people = list;
      };
      const loadRoomMembers = async (): Promise<void> => {
        const mine = ++membersRequest;
        const list = await fetchMembers(cid);
        // Не удалось или ответ устарел: остаётся прежний список.
        if (!alive || mine !== membersRequest || list === null) return;
        members = list.map((m) => ({ userId: m.userId, fullName: m.fullName, left: m.left }));
        canAll = canMentionAllFor(list, me, getChatHost().isAdmin?.() === true);
      };
      const load = (): Promise<void> => (source ? loadPeople(source) : loadRoomMembers());
      const reload = (): void => {
        clearTimeout(membersTimer);
        membersTimer = setTimeout(() => void load(), REFRESH_DEBOUNCE_MS);
      };
      void load();
      offMembers = [
        subscribeFrames((f) => {
          if (f.type === 'im_changed' && f.conversationId === cid) reload();
        }),
        subscribeResync(reload),
      ];
    }

    const base = buildExtensions({ isRoom: withMentions }).map((e) => {
      const name = (e as { name: string }).name;
      if (name === 'emoji') return Emoji.configure({ resolveUrl: emojiUrl });
      if (name === 'image') return EditorImage;
      return e;
    });
    const suggest = mentionSuggestExtension({
      enabled: withMentions,
      getMembers: () => members,
      canMentionAll: () => canAll,
      people: source ? { list: () => people, meId: me, groups: source.groups } : null,
      render: mentionRender,
    });
    const ed = new Editor({
      element: el,
      extensions: [
        ...base,
        Linkify,
        Paste.configure({ onRefuse }),
        TablePaste.configure({ onRefuse, onLimit }),
        PhysicalKeys.configure({ onLinkShortcut: openLink }),
        Limits.configure({ onLimit }),
        EmojiAutoReplace,
        EmojiSystem,
        EmojiSuggest.configure({
          onUse: (char) => void useEmoji(char),
          render: emojiRender,
        }),
        ...(suggest ? [suggest] : []),
      ],
      content: initialDoc as never,
      editable: !disabled,
      editorProps: {
        attributes: {
          role: 'textbox',
          'aria-multiline': 'true',
          'aria-label': placeholder,
        },
        handleDOMEvents: { contextmenu: onContextMenu },
        handleKeyDown: (view, event) => {
          if (
            (event.key === 'ContextMenu' || (event.key === 'F10' && event.shiftKey)) &&
            openTableMenuAtCell(view)
          ) {
            event.preventDefault();
            return true;
          }
          // Ctrl/Cmd+K на латинской раскладке (на остальных ловит PhysicalKeys по event.code, D-11).
          if (
            (event.ctrlKey || event.metaKey) &&
            !event.shiftKey &&
            !event.altKey &&
            event.key.toLowerCase() === 'k' &&
            !view.composing
          ) {
            event.preventDefault();
            openLink();
            return true;
          }
          const sel = view.state.selection.$from;
          let inList = false;
          let inTable = false;
          for (let d = sel.depth; d > 0; d -= 1) {
            const t = sel.node(d).type.name;
            if (t === 'bulletList' || t === 'orderedList') inList = true;
            if (t === 'table') inTable = true;
          }
          // G-2: режим Enter определяет панель «Aa» (кроме таблицы, D-04); значение читается в момент нажатия.
          const action = composerKeyAction(event, {
            toolbarOpen,
            inList,
            inCodeBlock: sel.parent.type.name === 'codeBlock',
            inTable,
            suggestOpen: mention !== null || emojiList !== null,
            editing,
            fieldEmpty: ed.isEmpty,
          });
          if ((action === 'editLast' || action === 'cancelEdit') && !view.composing) {
            if (onEditAction?.(action) === true) {
              event.preventDefault();
              return true;
            }
            return false;
          }
          if (action === 'send' && !view.composing) {
            event.preventDefault();
            // Автоссылка по Enter (D-09) для последнего слова: плагин Linkify сюда не дойдёт (WR-01).
            if (view.state.selection.empty) linkWordBefore(view, view.state.selection.from);
            onSubmit();
            return true;
          }
          if (action === 'newlineInCode' && !view.composing) {
            event.preventDefault();
            ed.commands.newlineInCode();
            return true;
          }
          if (action === 'splitItem' && !view.composing) {
            if (ed.commands.splitListItem('listItem')) {
              event.preventDefault();
              return true;
            }
            return false;
          }
          // newline, continue, suggest, none: штатные клавиши редактора и списков подсказок.
          return false;
        },
      },
      onUpdate: ({ editor: e }) => onDoc(e.getJSON()),
      onTransaction: ({ transaction }) => {
        const apply = (): void => {
          rev += 1;
          publish();
        };
        // Поле, убираемое с экрана, теряет фокус посреди перерисовки: состояние там менять нельзя
        // (state_unsafe_mutation).
        if (transaction.getMeta('blur')) queueMicrotask(() => void (alive && apply()));
        else apply();
      },
    });
    editor = ed;
    publish();
    onReady({
      focus: () => ed.commands.focus('end'),
      insertEmoji: (char) =>
        void ed.chain().focus().insertContent({ type: 'emoji', attrs: { char } }).run(),
      openMention: () => openMentionList(ed),
      openLinkPopover: openLink,
      insertImage: (id) => void ed.chain().focus().insertAttachmentImage(id).run(),
      getJSON: () => ed.getJSON(),
      clear: () => void ed.commands.clearContent(false),
      setContent: (doc) => void ed.commands.setContent(doc as never, { emitUpdate: false }),
      resetContent: (doc) => {
        ed.commands.setContent(doc as never, { emitUpdate: false });
        ed.view.updateState(withoutHistory(ed.state));
        rev += 1;
        publish();
      },
      isActive: (name, attrs) => ed.isActive(name, attrs),
      instance: () => (ed.isDestroyed ? null : ed),
    });
    if (!disabled && host && mayTakeFocus(host)) ed.commands.focus('end');
    return () => {
      alive = false;
      for (const off of offMembers) off();
      clearTimeout(membersTimer);
      ed.destroy();
      editor = null;
    };
  });

  // false: иначе setEditable шлёт onUpdate с тем же документом, и прежний текст поля уходил на сервер
  // поверх черновика, только что пришедшего с другого ПК.
  $effect(() => {
    editor?.setEditable(!disabled, false);
  });

  function pickMention(item: MentionItem): void {
    mention?.command(item);
  }
  function pickEmoji(item: EmojiItem): void {
    emojiList?.command(item);
  }
</script>

<div class="wrap">
  {#if toolbarOpen}
    <Toolbar {editor} {rev} {isMac} onLink={openLink} />
  {/if}
  <div class="surface">
    <div class="host" bind:this={host}></div>
    {#if empty}
      <span class="ph" aria-hidden="true">{placeholder}</span>
    {/if}
  </div>
  <FloatingMenu {editor} {rev} {isMac} onLink={openLink} />
  <TableHandle
    {editor}
    {rev}
    open={tableMenu !== null}
    onopen={openTableMenu}
    onclose={() => (tableMenu = null)}
  />
  {#if tableMenu && !disabled}
    <LkMenu
      items={tableMenu.items}
      anchor={tableMenu.anchor}
      label="Действия с таблицей"
      minWidth={220}
      onselect={pickTableAction}
      onclose={() => (tableMenu = null)}
    />
  {/if}
  {#if linkUi && editor}
    <LinkPopover
      {editor}
      range={linkUi.range}
      initialHref={linkUi.href}
      initialText={linkUi.text}
      existing={linkUi.existing}
      anchor={linkUi.anchor}
      onClose={() => (linkUi = null)}
    />
  {/if}
  {#if mention}
    <MentionList
      items={mention.items}
      index={mention.index}
      rect={mention.rect}
      allLabel={MENTION_ALL_LABEL}
      emptyText={peopleSource?.emptyText}
      onPick={pickMention}
    />
  {/if}
  {#if emojiList}
    <EmojiSuggestList
      items={emojiList.items}
      index={emojiList.index}
      rect={emojiList.rect}
      onPick={pickEmoji}
    />
  {/if}
</div>

<style>
  .wrap {
    position: relative;
    flex: 1;
    min-width: 0;
    min-height: 32px;
    display: flex;
    flex-direction: column;
  }

  /* Область текста: плейсхолдер отсчитывается от неё, а не от .wrap с панелью «Aa». */
  .surface {
    position: relative;
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }

  .host {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
  }

  .host :global(.ProseMirror) {
    outline: none;
    /* Кольцо фокуса рисует рамка композера (focus-within). */
    box-shadow: none;
    min-height: 32px;
    padding: 4px 0;
    line-height: 24px;
    color: var(--lk-text);
    white-space: pre-wrap;
    word-break: break-word;
  }

  .host :global(.ProseMirror p) {
    margin: 0;
  }

  .host :global(.ProseMirror h1) {
    margin: 8px 0 4px;
    color: var(--lk-text);
    font-size: var(--lk-h1-fs);
    line-height: var(--lk-h1-lh);
    font-weight: 600;
  }

  .host :global(.ProseMirror h2) {
    margin: 8px 0 4px;
    color: var(--lk-text);
    font-size: var(--lk-h2-fs);
    line-height: var(--lk-h2-lh);
    font-weight: 600;
  }

  .host :global(.ProseMirror h3) {
    margin: 8px 0 4px;
    color: var(--lk-text);
    font-size: var(--lk-h3-fs);
    line-height: var(--lk-h3-lh);
    font-weight: 600;
  }

  .host :global(.ProseMirror h4) {
    margin: 8px 0 4px;
    color: var(--lk-text);
    font-size: var(--lk-h4-fs);
    line-height: var(--lk-h4-lh);
    font-weight: 600;
  }

  .host :global(.ProseMirror h5) {
    margin: 8px 0 4px;
    color: var(--lk-text);
    font-size: var(--lk-h5-fs);
    line-height: var(--lk-h5-lh);
    font-weight: 600;
  }

  .host :global(.ProseMirror h6) {
    margin: 8px 0 4px;
    color: var(--lk-text);
    font-size: var(--lk-h6-fs);
    line-height: var(--lk-h6-lh);
    font-weight: 600;
  }

  .host :global(.ProseMirror blockquote) {
    margin: 4px 0;
    padding-left: 12px;
    border-left: 3px solid var(--lk-border-strong);
    color: var(--lk-text-2);
  }

  .host :global(.ProseMirror ul) {
    margin: 4px 0;
    padding-left: 24px;
  }

  /* Нумерация как в ленте (DocView): счётчик list-item сам учитывает start и вложенность.
     У li остаётся display: list-item, иначе счётчик не растёт. */
  .host :global(.ProseMirror ol) {
    margin: 4px 0;
    padding-left: 32px;
    list-style: none;
  }

  .host :global(.ProseMirror ol > li) {
    position: relative;
    display: list-item;
    list-style: none;
  }

  .host :global(.ProseMirror ol > li::before) {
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

  .host :global(.ProseMirror pre) {
    margin: 4px 0;
    padding: 8px 12px;
    border-radius: var(--lk-radius-md);
    background: var(--lk-sunken);
    font-family: ui-monospace, 'Cascadia Mono', Consolas, monospace;
    font-size: var(--lk-fs-caption);
    line-height: 20px;
  }

  .host :global(.ProseMirror code) {
    font-family: ui-monospace, 'Cascadia Mono', Consolas, monospace;
    background: var(--lk-sunken);
    border-radius: 4px;
    padding: 0 4px;
  }

  .host :global(.ProseMirror pre code) {
    background: transparent;
    padding: 0;
  }

  .host :global(.ProseMirror a) {
    color: var(--lk-accent);
    text-decoration: underline;
  }

  .host :global(.ProseMirror .mention) {
    padding: 0 4px;
    border-radius: 4px;
    background: var(--lk-accent-soft, var(--lk-sunken));
    color: var(--lk-accent);
  }

  .host :global(.ProseMirror img.emoji) {
    width: 20px;
    height: 20px;
    vertical-align: -4px;
  }

  .host :global(.ProseMirror img.inline-image) {
    max-width: 240px;
    max-height: 160px;
    vertical-align: bottom;
    border-radius: var(--lk-radius-md);
  }

  /* Таблица в поле — те же размеры, что в сообщении (TableView, UI-SPEC §2.1). Обёртку
     `.tableWrapper` создаёт TableView из extension-table. Правый жёлоб 36px есть всегда (под
     кнопку «⋯»): широкая таблица прокручивается вбок внутри поля (D-14). */
  .host :global(.ProseMirror .tableWrapper) {
    margin: 4px 36px 4px 0;
    overflow-x: auto;
  }

  .host :global(.ProseMirror table) {
    border-collapse: collapse;
    table-layout: auto;
  }

  .host :global(.ProseMirror th),
  .host :global(.ProseMirror td) {
    min-width: 80px;
    max-width: 320px;
    padding: 4px 8px;
    border: 1px solid var(--lk-border);
    color: var(--lk-text);
    line-height: 20px;
    text-align: left;
    vertical-align: top;
    /* Как в сообщении: слово рвётся, только если не помещается в ячейку. `word-break` снимает
       унаследованный от .ProseMirror `break-word` — он сжимает столбец так же, как `anywhere`. */
    overflow-wrap: break-word;
    word-break: normal;
  }

  .host :global(.ProseMirror th) {
    background: var(--lk-sunken);
    font-weight: 600;
  }

  /* Ширину ячейки держит содержимое: min/max-width на самой ячейке браузер в автоматической
     раскладке не соблюдает. 80 и 320 минус горизонтальные отступы. */
  .host :global(.ProseMirror th > *),
  .host :global(.ProseMirror td > *) {
    box-sizing: border-box;
    min-width: 64px;
    max-width: 304px;
  }

  .host :global(.ProseMirror th > :first-child),
  .host :global(.ProseMirror td > :first-child) {
    margin-top: 0;
  }

  .host :global(.ProseMirror th > :last-child),
  .host :global(.ProseMirror td > :last-child) {
    margin-bottom: 0;
  }

  .host :global(.ProseMirror th p + p),
  .host :global(.ProseMirror td p + p) {
    margin-top: 4px;
  }

  .host :global(.ProseMirror td img.inline-image),
  .host :global(.ProseMirror th img.inline-image) {
    max-width: min(240px, 100%);
  }

  /* Выделение ячеек. Токен непрозрачный, поэтому это фон самой ячейки, а не слой над текстом. */
  .host :global(.ProseMirror .selectedCell) {
    background: var(--lk-accent-soft);
  }

  .ph {
    position: absolute;
    inset: 4px 0 auto 0;
    line-height: 24px;
    color: var(--lk-text-3);
    pointer-events: none;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
