// Сброс истории отмены редактора (ревью 50, C-WR-03). При входе в правку и выходе из неё
// документ подменяется целиком; если подмена остаётся в истории, Ctrl+Z в правке возвращает в
// поле черновик беседы (и при сохранении он заменит текст сообщения), а в черновике — текст
// правки. Новое состояние с теми же документом, выделением и плагинами начинает историю заново.
import { EditorState } from '@tiptap/pm/state';

/** То же состояние редактора (документ, выделение, плагины) с пустой историей отмены. */
export function withoutHistory(state: EditorState): EditorState {
  return EditorState.create({
    schema: state.schema,
    doc: state.doc,
    selection: state.selection,
    plugins: state.plugins,
  });
}
