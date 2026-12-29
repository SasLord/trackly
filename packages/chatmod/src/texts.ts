// Тексты «Модерации», общие для Trackly и Link (фаза 52, план 45; D-25, UI-SPEC §3–§8).
//
// Здесь строки вкладок, окон, подтверждений, пустых состояний, ошибок и тостов экранов.
// Строки, живущие рядом со своей логикой (*View.ts, modeStore), сюда не копируются.
// Без рантайм-импортов: модуль грузится гейтом check-chat-moderation в Node.

// ---- подвкладки (§2) ----

export const MODERATION_LABEL = 'Модерация';
export const TAB_DELETED = 'Удалённые сообщения';
export const TAB_ROOMS = 'Комнаты';
export const TAB_INVESTIGATION = 'Расследование';
export const TAB_JOURNAL = 'Журнал';

// ---- общее ----

export const CANCEL_BUTTON = 'Отмена';
export const BACK_BUTTON = 'Назад';
export const LOADING_MORE = 'Загрузка…';
export const LOAD_MORE_FAILED = 'Не удалось загрузить ещё.';
export const NOTHING_FOUND = 'Ничего не найдено';
export const NOTHING_FOUND_BODY = 'Измените запрос или сбросьте фильтр.';
export const FILTER_ALL = 'Все';

export const COL_CONVERSATION = 'Беседа';
export const COL_ACTIONS = 'Действия';
export const BADGE_ARCHIVED = 'В архиве';

export const FORBIDDEN_TOAST = 'Недостаточно прав для этого действия';

// ---- режим расследования (§5.1) ----

export const MODE_BANNER_TEXT =
  'Режим расследования включён · просмотры записываются в журнал аудита';
export const MODE_BANNER_OFF_BUTTON = 'Выключить';
export const TOAST_DISABLE_FAILED = 'Не удалось выключить режим. Повторите.';

export const ENABLE_BUTTON = 'Включить режим';
export const ENABLE_CONFIRM_TITLE = 'Включить режим расследования?';
export const ENABLE_CONFIRM_TEXT =
  'Вы сможете открывать чужие диалоги и комнаты. Каждый просмотр запишется в журнал аудита. Участники не увидят ваших просмотров в «Информации о сообщении».';
export const TOAST_ENABLE_FAILED = 'Не удалось включить режим. Повторите.';
export const MODE_CHECK_FAILED = 'Не удалось проверить режим расследования.';
export const MODE_AUTO_OFF_NOTE = 'Режим выключился: час без просмотров чужих бесед.';
export const MODE_OFF_TITLE = 'Режим расследования выключен';
export const MODE_OFF_TEXT =
  'В режиме расследования можно открыть чужие диалоги и комнаты. Каждый просмотр записывается в журнал аудита.';

// ---- список бесед и промежуточный экран (§5.2, §5.3) ----

export const CONV_SEARCH = 'Беседа или участник';
export const CONV_KIND_FILTER = 'Тип';
export const COL_PARTICIPANTS = 'Участники';
export const COL_LAST_MESSAGE = 'Последнее сообщение';
export const CONV_LOAD_FAILED = 'Не удалось загрузить беседы.';
export const CONV_EMPTY = 'Бесед пока нет';
export const FOREIGN_BADGE = 'Чужая беседа';
/** Своя беседа в ленте расследования (живая проверка ф.52, 2026-12-24): с текстом удалённых. */
export const OWN_INVESTIGATION_BADGE = 'Своя беседа · расследование';

export const OPEN_TITLE = 'Это чужая беседа.';
export const OPEN_TITLE_OWN = 'Это ваша беседа. В ленте расследования видны удалённые сообщения.';
export const OPEN_BUTTON = 'Открыть беседу';
export const TOAST_OPEN_LOGGED = 'Просмотр записан в журнал аудита';
export const TOAST_OPEN_FAILED = 'Не удалось открыть беседу. Повторите.';
export function openConversationLine(title: string): string {
  return `Беседа: ${title}`;
}
export function openParticipantsLine(participants: string): string {
  return `Участники: ${participants}. Просмотр запишется в журнал аудита.`;
}

// ---- заявки в «Расследовании» (фаза 56, UI-SPEC §8.1, §10) ----

export const LIST_SWITCH_LABEL = 'Что показать';
export const LIST_CONVERSATIONS = 'Беседы';
export const LIST_REQUESTS = 'Заявки';
export const REQ_SEARCH = 'Номер заявки или участник';
export const COL_REQUEST = 'Заявка';
export const REQUEST_DELETED_BADGE = 'Заявка удалена';
export const REQ_LOAD_FAILED = 'Не удалось загрузить заявки.';
export const REQ_EMPTY = 'Переписки по заявкам пока нет';
export const REQ_NOTHING_FOUND_BODY = 'Измените запрос.';
/** Переписка не перенесена: слова те же, что во вкладке «Чат» заявки (RequestChatNotice). */
export const NOT_MIGRATED_TITLE = 'Переписка ещё не перенесена';
export const NOT_MIGRATED_TEXT =
  'После обновления не удалось перенести сообщения в новый чат. Прежняя переписка сохранена, с заявкой можно работать как обычно. Trackly попробует перенести её снова при следующем запуске.';
export const NOT_MIGRATED_ADMIN = 'Причина записана в журнал работы программы.';

export const OPEN_TITLE_REQUEST = 'Это переписка по заявке.';
export const OPEN_TITLE_REQUEST_DELETED = 'Это переписка удалённой заявки.';
export const OPEN_REQUEST_BUTTON = 'Открыть переписку';
export const TOAST_OPEN_REQUEST_FAILED = 'Не удалось открыть переписку. Повторите.';

export const BACK_TO_REQUESTS = 'К списку заявок';
export const REQUEST_FEED_LABEL = 'Переписка по заявке';
export const REQUEST_FEED_EMPTY = 'Сообщений пока нет';
export const REQUEST_DELETE_NOTE = 'Во «Вложениях» заявки они тоже останутся.';
export function requestAuthorLine(name: string): string {
  return `Автор: ${name}`;
}
export function requestMergedLine(id: number): string {
  return `Сообщения перенесены в заявку №${id}`;
}

// ---- чужая лента (§5.4) ----

export const BACK_TO_LIST = 'К списку бесед';
export const REFRESH_BUTTON = 'Обновить';
export const MEMBERS_BUTTON = 'Участники';
export const FEED_LABEL = 'Сообщения беседы';
export const DELETE_CONFIRM_TITLE = 'Удалить сообщение?';

// ---- удалённые сообщения (§3) ----

export const DELETED_SEARCH = 'Беседа или автор';
export const COL_AUTHOR = 'Автор';
export const COL_DELETED_AT = 'Удалено';
export const COL_ATTACHMENTS = 'Вложения';
export const DELETED_LOAD_FAILED = 'Не удалось загрузить удалённые сообщения.';
export const DELETED_EMPTY = 'Удалённых сообщений нет';
export const DELETED_EMPTY_BODY =
  'Здесь появятся сообщения, которые удалили авторы или администратор.';
export const SHOW_BUTTON = 'Показать';
export const HIDE_BUTTON = 'Скрыть';
export const MESSAGE_LOAD_FAILED = 'Не удалось загрузить сообщение.';
export const DELETED_TEXT_LABEL = 'Текст удалённого сообщения';
export const PURGE_BUTTON = 'Удалить навсегда';
export const PURGE_CONFIRM_TITLE = 'Удалить навсегда?';
export const PURGE_CONFIRM_TEXT =
  'Сообщение и его вложения будут стёрты без возможности восстановления. Пересланные копии не удаляются. Действие запишется в журнал аудита.';
/** Сообщение заявки: его файлы видны и во «Вложениях» заявки (Фаза 56, UI-SPEC §10.4). */
export const PURGE_CONFIRM_TEXT_REQUEST =
  'Сообщение и его вложения будут стёрты без возможности восстановления, в том числе из «Вложений» заявки. Пересланные копии не удаляются. Действие запишется в журнал аудита.';
export const TOAST_PURGED = 'Сообщение удалено навсегда';
export const TOAST_ALREADY_PURGED = 'Сообщение уже удалено навсегда';
export const TOAST_PURGE_FAILED = 'Не удалось удалить навсегда. Повторите.';

// ---- комнаты и выбор Автора (§4) ----

export const ROOMS_SEARCH = 'Название комнаты';
export const ROOMS_STATE_FILTER = 'Состояние';
export const COL_ROOM = 'Комната';
export const COL_MEMBER_COUNT = 'Участников';
export const COL_STATE = 'Состояние';
export const ROOMS_LOAD_FAILED = 'Не удалось загрузить комнаты.';
export const ROOMS_EMPTY = 'Комнат пока нет';
export const ROOMS_EMPTY_BODY = 'Комнаты появятся здесь, когда их создадут в чате.';
export const NO_AUTHOR_BADGE = 'нет Автора';
export function roomActionsLabel(title: string): string {
  return `Действия: ${title}`;
}
export const ARCHIVE_CONFIRM_TITLE = 'Архивировать комнату?';
export function archiveConfirmText(title: string): string {
  return `Комната «${title}» станет доступна только для чтения. История сохранится. Вернуть комнату из архива можно здесь же.`;
}
export const TOAST_ARCHIVED = 'Комната перенесена в архив';
export const TOAST_ARCHIVE_FAILED = 'Не удалось архивировать комнату. Повторите.';
export const TOAST_UNARCHIVED = 'Комната возвращена из архива';
export const TOAST_UNARCHIVE_FAILED = 'Не удалось вернуть комнату из архива. Повторите.';
export const TOAST_ROOM_CHANGED = 'Состояние комнаты изменилось. Список обновлён.';
// 55.1, D-04: комната «для всех» (UI-SPEC §5.3, §9).
export const BADGE_EVERYONE = 'Для всех';
export const OPEN_TO_ALL_CONFIRM_TITLE = 'Открыть комнату для всех?';
export function openToAllConfirmText(title: string): string {
  return `Комнату «${title}» и всю её историю увидят все сотрудники, в том числе новые. Добавлять и исключать участников станет нельзя. Вернуть комнату в прежний вид нельзя.`;
}
export const TOAST_OPENED_TO_ALL = 'Комната открыта для всех';
export const TOAST_OPEN_TO_ALL_FAILED = 'Не удалось открыть комнату для всех';

export const ASSIGN_BUTTON = 'Назначить';
export const AUTHOR_FIELD = 'Автор';
export const NEW_AUTHOR_FIELD = 'Новый Автор';
export const AUTHOR_PLACEHOLDER = 'Начните вводить фамилию';
export const PEOPLE_LOAD_FAILED = 'Не удалось загрузить список сотрудников.';
export const TOAST_AUTHOR_ASSIGNED = 'Автор назначен';
export const TOAST_ASSIGN_FAILED = 'Не удалось назначить Автора. Повторите.';

// ---- журнал (§6) ----

export const COL_WHEN = 'Когда';
export const COL_WHO = 'Кто';
export const COL_ACTION = 'Действие';
export const JOURNAL_LOAD_FAILED = 'Не удалось загрузить журнал.';
export const JOURNAL_EMPTY = 'Записей пока нет';
export const JOURNAL_EMPTY_BODY = 'Здесь появятся действия администраторов в модерации чата.';
