// Проекция проводного документа в обычный текст (Phase 49): тот же результат, что у
// серверной проекции и `validateDoc().plainText`, но без проверки. Нужна счётчику длины
// композера, чтобы он не расходился с сервером. Гейт check-chat-editor-schema сверяет её
// с зеркалом на всех валидных кейсах golden-фикстуры.

type Obj = Record<string, unknown>;

function isObj(v: unknown): v is Obj {
  return typeof v === 'object' && v !== null && !Array.isArray(v);
}

function project(node: unknown): string {
  if (!isObj(node)) return '';
  const type = node['type'];
  const attrs = isObj(node['attrs']) ? node['attrs'] : {};
  switch (type) {
    case 'text':
      return typeof node['text'] === 'string' ? node['text'] : '';
    case 'hardBreak':
      return '\n';
    case 'mention':
      return `@${typeof attrs['label'] === 'string' ? attrs['label'] : ''}`;
    case 'emoji':
      return typeof attrs['char'] === 'string' ? attrs['char'] : '';
    case 'image':
    case 'attachment':
      return '';
    default: {
      const children = Array.isArray(node['content']) ? node['content'].map(project) : [];
      if (type === 'paragraph' || type === 'heading' || type === 'codeBlock') {
        return children.join('');
      }
      if (type === 'tableRow') return children.join('\t');
      if (type === 'tableCell' || type === 'tableHeader') {
        return children.join('\n').replace(/[\n\t]/g, ' ');
      }
      return children.join('\n');
    }
  }
}

/** `wireJson` — строка обёртки `{"v":1,"doc":{…}}`; при невалидном JSON — пустая строка. */
export function plainProjection(wireJson: string): string {
  try {
    const v: unknown = JSON.parse(wireJson);
    return isObj(v) ? project(v['doc']) : '';
  } catch {
    return '';
  }
}
