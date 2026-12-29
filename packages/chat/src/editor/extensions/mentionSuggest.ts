import { Extension, type Editor, type JSONContent } from '@tiptap/core';
import { PluginKey } from '@tiptap/pm/state';
import Suggestion, { type SuggestionOptions } from '@tiptap/suggestion';
import {
  filterMentionItems,
  filterPeopleItems,
  type MentionItem,
  type MentionMember,
  type ThreadPerson,
} from '../../policies/mentionList';

export interface MentionSuggestOptions {
  /** Текущие участники открытой комнаты (актуальные ФИО — из этого списка). */
  getMembers: () => readonly MentionMember[];
  /** Вправе ли текущий пользователь писать «@все» (Автор или администратор). */
  canMentionAll: () => boolean;
  /** Внешний источник людей: заменяет участников и «@все» (D-12). */
  people?: {
    list: () => readonly ThreadPerson[];
    meId: number | null;
    groups: readonly [string, string];
  } | null;
  /** Окно выбора: рисует компонент редактора (план 14). */
  render: SuggestionOptions<MentionItem, MentionItem>['render'];
}

const MENTION_KEY = new PluginKey('mentionSuggest');

/** Любой ввод IME: композиция ProseMirror, `isComposing` и устаревший keyCode 229. */
function isImeEvent(view: { composing: boolean }, event: KeyboardEvent): boolean {
  return view.composing || event.isComposing || event.keyCode === 229;
}

/** Пункты списка: люди внешнего источника либо участники комнаты. */
export function mentionItems(
  opts: Pick<MentionSuggestOptions, 'getMembers' | 'canMentionAll' | 'people'>,
  query: string,
): MentionItem[] {
  const p = opts.people;
  if (p) return filterPeopleItems(p.list(), query, p.meId, p.groups);
  return filterMentionItems(opts.getMembers(), query, { canMentionAll: opts.canMentionAll() });
}

/** Что вставить вместо «@запрос»; подпись группы не вставляется (null). */
export function mentionContent(item: MentionItem): JSONContent[] | null {
  if (item.kind === 'group') return null;
  const attrs =
    item.kind === 'all'
      ? { kind: 'all', userId: null, label: item.label }
      : { kind: 'user', userId: item.userId, label: item.label };
  return [
    { type: 'mention', attrs },
    { type: 'text', text: ' ' },
  ];
}

/**
 * Упоминания по «@» (D-20: комнаты; Фаза 56 - и беседы с внешним источником). В личном чате фабрика возвращает null — расширение
 * не подключается, «@» остаётся обычным символом. «@все» вставляется сразу, без подтверждения
 * (D-21); подпись чипа берётся из текущего списка участников (D-22).
 */
export function mentionSuggestExtension(
  opts: MentionSuggestOptions & { enabled: boolean },
): Extension | null {
  if (!opts.enabled) return null;
  return Extension.create({
    name: 'mentionSuggest',
    addProseMirrorPlugins() {
      const render = opts.render;
      return [
        Suggestion<MentionItem, MentionItem>({
          editor: this.editor,
          pluginKey: MENTION_KEY,
          char: '@',
          allowedPrefixes: [' ', '\n'],
          allow: ({ editor }) => !editor.view.composing,
          items: ({ query }) => mentionItems(opts, query),
          command: ({ editor, range, props }) => {
            const content = mentionContent(props);
            if (content === null) return;
            editor.chain().focus().insertContentAt(range, content).run();
          },
          render: render
            ? () => {
                const r = render();
                return {
                  ...r,
                  onKeyDown: (p) => {
                    if (isImeEvent(p.view, p.event)) return false;
                    return r.onKeyDown ? r.onKeyDown(p) : false;
                  },
                };
              }
            : undefined,
        }),
      ];
    },
  });
}

/**
 * Кнопка «@» (и русская раскладка, где «@» набирается иначе): дописывает «@» в позицию курсора
 * и тем открывает тот же список. Перед «@» нужен пробел или начало строки (allowedPrefixes).
 */
export function openMentionList(editor: Editor): void {
  const { $from } = editor.state.selection;
  const before = $from.parent.textBetween(Math.max(0, $from.parentOffset - 1), $from.parentOffset);
  const needSpace = before !== '' && !/\s/u.test(before);
  editor
    .chain()
    .focus()
    .insertContent(needSpace ? ' @' : '@')
    .run();
}
