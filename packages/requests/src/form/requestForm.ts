// Правила формы «Новая заявка» (D-05): одни для Trackly и Link. Чистый модуль без рун.
import type { RepairDeviceOptionDto } from '../types';

export type RequestFormType = 'cartridge_replace' | 'repair' | 'free_form';

export interface RequestFormState {
  requestType: RequestFormType;
  printerDeviceId: number | null;
  /** null - не выбрано; OTHER_DEVICE_KEY - «Другое»; иначе id устройства строкой. */
  repairChoice: string | null;
  categoryId: number | null;
  description: string;
}

/** Вариант «Другое»: заявка на ремонт без устройства. */
export const OTHER_DEVICE_KEY = 'other';

export const FORM_TEXTS = {
  printer: {
    label: 'Принтер',
    placeholder: 'Выберите принтер',
    required: 'Выберите принтер',
    loading: 'Загрузка принтеров…',
    empty:
      'Нет доступных принтеров: принтер должен быть связан с вашей группой. Обратитесь к Специалисту.',
    forbidden: 'Этот принтер недоступен: он не связан с вашей группой. Выберите другой.',
  },
  comment: { label: 'Комментарий', placeholder: 'Опишите проблему (необязательно)' },
  device: {
    label: 'Устройство',
    placeholder: 'Выберите устройство',
    search: 'Название или инв. номер',
    required: 'Выберите устройство.',
    other: 'Другое',
    inRepair: 'уже в ремонте',
    joinHint:
      'По этому устройству уже есть заявка на ремонт. Ваше описание добавится в неё, и вы будете видеть её у себя.',
  },
  fault: {
    label: 'Описание неисправности',
    placeholder: 'Что случилось с устройством',
    required: 'Опишите неисправность.',
  },
  category: {
    label: 'Категория',
    none: 'Без категории',
    search: 'Поиск категории',
    loading: 'Загрузка категорий…',
  },
  description: {
    label: 'Описание',
    placeholder: 'Опишите вашу заявку',
    required: 'Опишите вашу заявку',
  },
  submit: {
    send: 'Отправить заявку',
    create: 'Создать заявку',
    join: 'Присоединиться к заявке',
  },
  done: { sent: 'Заявка отправлена', joined: 'Вы присоединились к заявке на ремонт' },
  failed: {
    network: 'Не удалось отправить: нет связи с сервером. Повторите попытку.',
    networkRepair:
      'Связь прервалась. Заявка могла уже создаться: проверьте список, прежде чем отправлять ещё раз.',
    other: 'Не удалось создать заявку. Повторите попытку.',
  },
} as const;

export interface RepairPickOption {
  id: string;
  label: string;
  sub?: string;
  meta?: string;
  section?: string;
}

/** Устройства по типу и названию; «Другое» всегда последнее, и при пустом поиске. */
export function repairOptions(
  list: readonly RepairDeviceOptionDto[],
  query = '',
): RepairPickOption[] {
  const q = query.trim().toLowerCase();
  const matched = list.filter(
    (d) =>
      !q ||
      d.name.toLowerCase().includes(q) ||
      (d.inventoryNo ?? '').toLowerCase().includes(q) ||
      d.typeName.toLowerCase().includes(q),
  );
  const sorted = [...matched].sort(
    (a, b) => a.typeName.localeCompare(b.typeName, 'ru') || a.name.localeCompare(b.name, 'ru'),
  );
  return [
    ...sorted.map((d) => ({
      id: String(d.id),
      label: d.name,
      sub: d.inventoryNo ?? undefined,
      meta: d.inRepair ? FORM_TEXTS.device.inRepair : undefined,
      section: d.typeName,
    })),
    { id: OTHER_DEVICE_KEY, label: FORM_TEXTS.device.other },
  ];
}

/** Выбранное устройство; null у «Другое» и пока ничего не выбрано. */
export function selectedRepairDevice(
  choice: string | null,
  list: readonly RepairDeviceOptionDto[],
): RepairDeviceOptionDto | null {
  if (choice === null || choice === OTHER_DEVICE_KEY) return null;
  return list.find((d) => String(d.id) === choice) ?? null;
}

/** Отправка присоединит к открытой заявке на это устройство; её номер вернёт сервер. */
export function joinsOpenRepair(
  state: Pick<RequestFormState, 'requestType' | 'repairChoice'>,
  list: readonly RepairDeviceOptionDto[],
): boolean {
  return (
    state.requestType === 'repair' &&
    selectedRepairDevice(state.repairChoice, list)?.inRepair === true
  );
}

export type RequestFormField = 'printer' | 'device' | 'description';
export type RequestFormErrors = Partial<Record<RequestFormField, string>>;

/** Пустой объект - форму можно отправлять. */
export function validateRequestForm(state: RequestFormState): RequestFormErrors {
  const errors: RequestFormErrors = {};
  const noText = state.description.trim() === '';
  if (state.requestType === 'repair') {
    if (state.repairChoice === null) errors.device = FORM_TEXTS.device.required;
    if (noText) errors.description = FORM_TEXTS.fault.required;
  } else if (state.requestType === 'cartridge_replace') {
    if (state.printerDeviceId === null) errors.printer = FORM_TEXTS.printer.required;
  } else if (noText) {
    errors.description = FORM_TEXTS.description.required;
  }
  return errors;
}

export function submitLabel(
  state: Pick<RequestFormState, 'requestType' | 'repairChoice'>,
  list: readonly RepairDeviceOptionDto[],
): string {
  if (state.requestType !== 'repair') return FORM_TEXTS.submit.send;
  return joinsOpenRepair(state, list) ? FORM_TEXTS.submit.join : FORM_TEXTS.submit.create;
}
