import type { Editor } from '@tiptap/core';
import { MAX_INDENT } from './extensions/indent';

/** Кнопки, у которых есть состояние «нажата» (активный формат под курсором). */
export const PRESSABLE = new Set([
  'bold',
  'italic',
  'underline',
  'strike',
  'superscript',
  'subscript',
  'bulletList',
  'orderedList',
  'blockquote',
  'link',
  'code',
  'codeBlock',
]);

export interface ToolbarState {
  active: Record<string, boolean>;
  disabled: Record<string, boolean>;
  /** 0 — обычный текст, 1..6 — заголовок. */
  heading: number;
  align: 'left' | 'center' | 'right';
}

export const EMPTY_STATE: ToolbarState = {
  active: {},
  disabled: {},
  heading: 0,
  align: 'left',
};

/** Снимок состояния панели по редактору: что нажато и что недоступно (границы отступа 0..4). */
export function readToolbarState(ed: Editor | null): ToolbarState {
  if (!ed || ed.isDestroyed) return EMPTY_STATE;
  const active: Record<string, boolean> = {};
  for (const id of PRESSABLE) active[id] = ed.isActive(id);
  let heading = 0;
  for (let l = 1; l <= 6; l += 1) if (ed.isActive('heading', { level: l })) heading = l;
  let align: ToolbarState['align'] = 'left';
  if (ed.isActive({ textAlign: 'center' })) align = 'center';
  else if (ed.isActive({ textAlign: 'right' })) align = 'right';
  const disabled: Record<string, boolean> = {};
  if (ed.isActive('listItem')) {
    disabled.indent = !ed.can().sinkListItem('listItem');
    disabled.outdent = !ed.can().liftListItem('listItem');
  } else {
    const raw = ed.state.selection.$from.parent.attrs.indent;
    const level = typeof raw === 'number' ? raw : 0;
    disabled.indent = level >= MAX_INDENT;
    disabled.outdent = level <= 0;
  }
  return { active, disabled, heading, align };
}

/** Выполнить команду панели или плавающего меню; фокус возвращается в поле. */
export function runToolbarCommand(ed: Editor | null, id: string, onLink: () => void): void {
  if (!ed || ed.isDestroyed) return;
  const c = ed.chain().focus();
  switch (id) {
    case 'bold':
      c.toggleBold().run();
      return;
    case 'italic':
      c.toggleItalic().run();
      return;
    case 'underline':
      c.toggleUnderline().run();
      return;
    case 'strike':
      c.toggleStrike().run();
      return;
    // Верхний и нижний индекс взаимоисключающие: парный снимается явно.
    case 'superscript':
      c.unsetSubscript().toggleSuperscript().run();
      return;
    case 'subscript':
      c.unsetSuperscript().toggleSubscript().run();
      return;
    case 'bulletList':
      c.toggleBulletList().run();
      return;
    case 'orderedList':
      c.toggleOrderedList().run();
      return;
    case 'blockquote':
      c.toggleBlockquote().run();
      return;
    case 'indent':
      if (ed.isActive('listItem')) c.sinkListItem('listItem').run();
      else c.indent().run();
      return;
    case 'outdent':
      if (ed.isActive('listItem')) c.liftListItem('listItem').run();
      else c.outdent().run();
      return;
    case 'link':
      onLink();
      return;
    case 'code':
      c.toggleCode().run();
      return;
    case 'codeBlock':
      c.toggleCodeBlock().run();
      return;
    case 'align:left':
    case 'align:center':
    case 'align:right':
      c.setTextAlign(id.slice('align:'.length)).run();
      return;
    default:
      if (id === 'h0') c.setParagraph().run();
      else if (/^h[1-6]$/.test(id))
        c.setHeading({ level: Number(id.slice(1)) as 1 | 2 | 3 | 4 | 5 | 6 }).run();
  }
}
