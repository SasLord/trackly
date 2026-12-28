// Тексты аватарок (Фаза 55.3, UI-SPEC «Copywriting Contract», D-11): одни на Trackly и Link.
// Чистый модуль без рун.

const CONFIRM_DELETE = 'Удалить фото';
const DELETE_BODY =
  'Вместо него снова будут видны инициалы. Вернуть фото можно, только загрузив его заново.';

export const AVATAR_TEXTS = {
  buttons: {
    save: 'Сохранить фото',
    saving: 'Сохраняем…',
    upload: 'Загрузить фото',
    uploadOther: 'Загрузить другое',
    editFrame: 'Изменить кадр',
    delete: CONFIRM_DELETE,
    pick: 'Выбрать файл',
    pickOther: 'Другой файл',
    rotate: 'Повернуть',
    cancel: 'Отмена',
    retry: 'Повторить',
    close: 'Закрыть',
  },
  titles: { newPhoto: 'Новое фото', editFrame: 'Кадр фото', profile: 'Профиль' },
  profile: {
    empty: 'Фото нет, вместо него видны инициалы.',
    present: 'Фото видят все сотрудники.',
    bannedEmpty: 'Менять фото запретил администратор. Чтобы поставить фото, обратитесь к нему.',
    bannedPresent:
      'Менять фото запретил администратор. Чтобы заменить или убрать фото, обратитесь к нему.',
    offline: 'Нет связи с сервером — фото изменить нельзя.',
    policyError: 'Не удалось проверить, можно ли менять фото. Повторите.',
  },
  crop: {
    emptyHeading: 'Перетащите фото сюда',
    hint: 'Двигайте кружок по фото, размер меняйте за край. С клавиатуры: стрелки, + и −.',
    preview: 'Как увидят другие',
    firstOfMany: 'Выбрано несколько файлов, взят первый.',
  },
  settings: {
    allow: 'Пользователи могут менять своё фото',
    allowHint:
      'Если выключить, ставить, менять и удалять фото смогут только администраторы. Уже поставленные фото останутся.',
    saveError: 'Не удалось сохранить настройку. Попробуйте ещё раз.',
  },
  toasts: { saved: 'Фото сохранено', deleted: 'Фото удалено' },
  notice: {
    title: 'Ваше фото',
    changed: 'Администратор изменил ваше фото',
    deleted: 'Администратор удалил ваше фото',
  },
  viewerError: 'Не удалось загрузить фото.',
  confirmDeleteOwn: { title: 'Удалить фото?', body: DELETE_BODY, confirm: CONFIRM_DELETE },
  confirmDeleteOther: {
    title: 'Удалить фото пользователя?',
    body: `${DELETE_BODY} Пользователь получит уведомление.`,
    confirm: CONFIRM_DELETE,
  },
  confirmDiscard: {
    title: 'Закрыть без сохранения?',
    body: 'Выбранное фото и кадр не сохранятся.',
    confirm: 'Закрыть без сохранения',
  },
} as const;

export const pasteHint = (isMac: boolean): string =>
  `или вставьте из буфера: ${isMac ? '⌘V' : 'Ctrl+V'}`;

export const formatsText = (heic: boolean, maxMb: number): string =>
  `${heic ? 'JPEG, PNG, WebP или HEIC' : 'JPEG, PNG или WebP'}, до ${maxMb} МБ`;

export interface RejectContext {
  /** Сервер умеет HEIC: от этого зависит перечень форматов. */
  heic: boolean;
  maxMb: number;
  /** Что не удалось: от этого зависит общий отказ. */
  op: 'save' | 'delete' | 'source';
}

const GENERAL = {
  save: 'Не удалось сохранить фото. Проверьте связь и повторите.',
  delete: 'Не удалось удалить фото. Проверьте связь и повторите.',
  source: 'Не удалось загрузить фото. Проверьте связь и повторите.',
} as const;

/** Текст отказа; незнакомый код даёт общий отказ операции, сам код не показывается (T-55.3-30). */
export function rejectText(code: string | null, { heic, maxMb, op }: RejectContext): string {
  const needed = heic ? 'Нужен JPEG, PNG, WebP или HEIC.' : 'Нужен JPEG, PNG или WebP.';
  switch (code) {
    case 'too_large':
      return `Файл больше ${maxMb} МБ. Выберите фото поменьше.`;
    case 'empty':
      return 'Файл пустой. Выберите другое фото.';
    case 'gif':
      return `GIF не подходит. ${needed}`;
    case 'type_not_allowed':
      return `Это не фото или формат не подходит. ${needed}`;
    case 'broken':
      return 'Не удалось прочитать фото: файл повреждён. Выберите другой.';
    case 'too_small':
      return 'Фото слишком маленькое. Нужно не меньше 96 × 96 точек.';
    case 'too_many_pixels':
      return 'У фото слишком большое разрешение. Уменьшите его и выберите снова.';
    case 'heic_unsupported':
      return 'Этот сервер не умеет открывать HEIC. Сохраните фото в JPEG и выберите снова.';
    case 'heic_failed':
      return 'Не удалось преобразовать HEIC. Сохраните фото в JPEG и выберите снова.';
    case 'changes_disabled':
      return 'Менять фото запретил администратор. Фото не сохранено.';
    case 'forbidden':
      return 'Нет прав менять это фото.';
    case 'user_gone':
      return 'Пользователь удалён. Фото не сохранено.';
    case 'source_missing':
      return 'Прежнего фото на сервере уже нет. Выберите файл заново.';
    case 'storage':
      return 'Сервер не смог записать фото. Повторите или сообщите администратору.';
    default:
      return GENERAL[op];
  }
}
