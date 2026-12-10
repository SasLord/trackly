import { Extension, type Editor } from '@tiptap/core';
import { PluginKey } from '@tiptap/pm/state';
import Suggestion, { type SuggestionOptions } from '@tiptap/suggestion';
import {
  filterMentionItems,
  type MentionItem,
  type MentionMember,
} from '../../policies/mentionList';

export interface MentionSuggestOptions {
  /** Текущие участники открытой комнаты (актуальные ФИО — из этого списка). */
  getMembers: () => readonly MentionMember[];
  /** Вправе ли текущий пользователь писать «@все» (Автор или администратор). */
  canMentionAll: () => boolean;
  /** Окно выбора: рисует компонент редактора (план 14). */
  render: SuggestionOptions<MentionItem, MentionItem>['render'];
}

const MENTION_KEY = new PluginKey('mentionSuggest');

/** Любой ввод IME: композиция ProseMirror, `isComposing` и устаревший keyCode 229. */
function isImeEvent(view: { composing: boolean }, event: KeyboardEvent): boolean {
  return view.composing || event.isComposing || event.keyCode === 229;
}

/**
 * Упоминания по «@» (D-20: только комнаты). В личном чате фабрика возвращает null — расширение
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
          items: ({ query }) =>
            filterMentionItems(opts.getMembers(), query, { canMentionAll: opts.canMentionAll() }),
          command: ({ editor, range, props }) => {
            const attrs =
              props.kind === 'all'
                ? { kind: 'all', userId: null, label: props.label }
                : { kind: 'user', userId: props.userId, label: props.label };
            editor
              .chain()
              .focus()
              .insertContentAt(range, [
                { type: 'mention', attrs },
                { type: 'text', text: ' ' },
              ])
              .run();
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
