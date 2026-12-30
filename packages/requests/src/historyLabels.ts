// Общий словарь подписей событий заявки: «История» (RequestDetail) берёт entryText, «Чат» -
// eventText, слова в них одни (UI-SPEC §9.1). Сырые коды не показываются (REP-07).

/** Структурный минимум записи истории. */
export interface HistoryLabelInput {
  action: string;
  notes?: string | null;
  actorName?: string | null;
  relatedRequestId?: number | null;
}

export function actionLabel(action: string): string {
  const labels: Record<string, string> = {
    create: 'Создана',
    accept: 'Принята в работу',
    complete: 'Выполнена',
    reject: 'Отклонена',
    cancel: 'Отменена',
    'custom:create': 'Создана',
    'custom:accept': 'Принята в работу',
    'custom:complete': 'Выполнена',
    'custom:reject': 'Отклонена',
    'custom:cancel': 'Отменена',
    // Завершение ремонта (сервер пишет custom:repair_complete) — та же «Выполнена», что в чате.
    repair_complete: 'Выполнена',
    'custom:repair_complete': 'Выполнена',
    // «Регистрация в AD»: одобрение Администратором.
    ad_register_approve: 'Одобрена',
  };
  return labels[action] ?? 'Изменение заявки';
}

// D-35: id целевой заявки для записи «объединена с…»; иначе null.
export function mergedIntoId(e: HistoryLabelInput): number | null {
  if (e.action.replace(/^custom:/, '') !== 'repair_merged_into') return null;
  return e.relatedRequestId ?? null;
}

/**
 * Строка «Истории» = text + (ФИО с разделителем) + suffix. suffix — хвост после ФИО (у части событий
 * примечание идёт после ФИО, у части — до него, поэтому порядок сохраняется дословно).
 */
export function entryParts(e: HistoryLabelInput): {
  text: string;
  who: string | null;
  suffix: string;
} {
  const code = e.action.replace(/^custom:/, '');
  const note = e.notes?.trim() ? e.notes.trim() : null;
  const who = e.actorName ? e.actorName : null;
  const q = (v: string | null) => (v ? `«${v}»` : '');
  switch (code) {
    case 'repair_accept':
      return {
        text: 'Принята в работу',
        who,
        suffix: note ? `; Устройство перемещено: ${q(note)}` : '',
      };
    case 'repair_move':
      return { text: `Устройство перемещено${note ? `: ${q(note)}` : ''}`, who, suffix: '' };
    case 'repair_send':
      return { text: `Устройство передано в сервис${note ? ` ${q(note)}` : ''}`, who, suffix: '' };
    case 'repair_receive':
      return { text: 'Устройство возвращено из сервиса', who, suffix: '' };
    case 'repair_cancel':
      return { text: 'Ремонт отменён', who, suffix: '' };
    case 'repair_join':
      return { text: 'Присоединился к заявке', who, suffix: note ? `; ${note}` : '' };
    case 'repair_merge':
      return {
        text: 'К заявке присоединена другая заявка',
        who,
        suffix: note ? `; ${note}` : '',
      };
    case 'repair_merged_into':
      return { text: 'Заявка объединена с другой', who, suffix: '' };
    case 'repair_assign_device':
      return { text: 'Указано устройство', who, suffix: '' };
    default:
      if (code.startsWith('repair_') && code !== 'repair_complete') {
        return { text: 'Изменение заявки', who, suffix: '' };
      }
      return { text: actionLabel(e.action), who, suffix: note ? `; ${note}` : '' };
  }
}

// REP-07: строка «Истории» без даты; ФИО через «; ».
export function entryText(e: HistoryLabelInput): string {
  const p = entryParts(e);
  return `${p.text}${p.who ? `; ${p.who}` : ''}${p.suffix}`;
}

/** Событие для ленты на модели чата (Фаза 56). */
export interface EventTextInput {
  action: string;
  notes?: string | null;
  placePath?: string | null;
  relatedRequestId?: number | null;
  attachment?: { name: string } | null;
}

export interface EventText {
  text: string;
  /** Вторая строка. */
  second: string | null;
  /** «заявкой №23» после `text`: слово в нужном падеже. */
  requestLabel: string | null;
  /** Имя файла рисуется после `text`; false - файла нет или его имя уже внутри фразы. */
  fileAfter: boolean;
}

/**
 * Тексты ленты (56-UI-SPEC §2.3). Автор и время сюда не входят. `notes` результата и отмены не
 * выводятся: комментарий специалиста приходит отдельно, у последнего результата.
 */
export function eventText(e: EventTextInput): EventText {
  const t = (text: string, more: Partial<EventText> = {}): EventText => ({
    text,
    second: null,
    requestLabel: null,
    fileAfter: false,
    ...more,
  });
  const note = e.notes?.trim() || null;
  const place = e.placePath?.trim() || null;
  const name = e.attachment?.name.trim() || null;
  const related = e.relatedRequestId ?? null;
  const fileAfter = name !== null;
  // Сообщение с файлом стёрли навсегда: имени в записи больше нет (подписи - как в AttachmentHistory).
  const erased = e.attachment && name === null ? ', имя стёрто' : '';
  switch (e.action.replace(/^custom:/, '')) {
    case 'create':
      return t('Создана');
    case 'accept':
      return t('Принята в работу');
    case 'repair_accept':
      return t('Принята в работу', {
        second: place ? `Устройство перемещено: «${place}»` : null,
      });
    case 'repair_send':
      return t(`Устройство передано в сервис${place ? ` «${place}»` : ''}`);
    case 'repair_receive':
      return t('Устройство возвращено из сервиса');
    case 'complete':
    case 'repair_complete':
      return t('Выполнена');
    case 'reject':
      return t('Отклонена');
    case 'cancel':
      return t('Отменена');
    case 'repair_cancel':
      return t('Ремонт отменён');
    case 'repair_merged_into':
      return related === null
        ? t('Заявка объединена с другой')
        : t('Объединена с', { requestLabel: `заявкой №${related}` });
    case 'delete':
      return t('Заявка удалена');
    case 'repair_move':
      return t(`Устройство перемещено${place ? `: «${place}»` : ''}`);
    case 'repair_assign_device':
      return t('Указано устройство');
    case 'repair_join':
      return t('Присоединился к заявке', { second: note });
    case 'repair_merge':
      return related === null
        ? t('К заявке присоединена другая заявка', { second: note })
        : t('К заявке присоединена', { second: note, requestLabel: `заявка №${related}` });
    case 'attachment_added':
      return t(`Приложен файл${erased}`, { fileAfter });
    case 'attachment_deleted':
      return t(`Удалён файл${erased}`, { fileAfter });
    case 'attachment_restored':
      return t(`Восстановлен файл${erased}`, { fileAfter });
    case 'attachment_purged':
      return t(name ? `Файл «${name}» удалён навсегда` : `Файл удалён навсегда${erased}`);
    default:
      return t('Изменение заявки');
  }
}
