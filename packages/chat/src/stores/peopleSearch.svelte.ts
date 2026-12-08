// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Поиск людей для секции «Люди» сайдбара (UI-SPEC §6.2.2). Запрос уходит через 250 мс после
// последнего ввода (серия нажатий — один запрос), не больше 20 записей. Ответ принимается,
// только если он последний и пришёл в той же сессии пользователя (токен гонок), и только
// правильной формы: массив объектов {userId, fullName}.
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import { getChatHost } from '../host';
import type { ImPerson } from '../types';

export const PEOPLE_DEBOUNCE_MS = 250;
export const PEOPLE_LIMIT = 20;
/** Выбор людей скрывает уже состоящих в комнате: берём предел сервера, чтобы список не опустел. */
export const PICKER_LIMIT = 50;

export const chatPeople = $state({
  /** Запрос, для которого лежит results (или который ещё в пути). */
  query: '',
  results: [] as ImPerson[],
  /** Запрос поставлен или в пути: «Ничего не найдено» до ответа не показываем. */
  loading: false,
  error: false,
});

let token = 0;
let timer: ReturnType<typeof setTimeout> | null = null;

function clearTimer(): void {
  if (timer !== null) {
    clearTimeout(timer);
    timer = null;
  }
}

function clearAll(): void {
  token += 1;
  clearTimer();
  chatPeople.query = '';
  chatPeople.results = [];
  chatPeople.loading = false;
  chatPeople.error = false;
}

registerUserScopedReset(clearAll);

function isPerson(p: unknown): p is ImPerson {
  return (
    !!p &&
    typeof p === 'object' &&
    typeof (p as ImPerson).userId === 'number' &&
    typeof (p as ImPerson).fullName === 'string'
  );
}

async function run(query: string, mine: number, limit: number): Promise<void> {
  try {
    const res = await getChatHost().call('im_people_search', { query, limit });
    if (mine !== token) return;
    if (!Array.isArray(res) || !res.every(isPerson)) {
      chatPeople.error = true;
      chatPeople.loading = false;
      return;
    }
    chatPeople.results = res;
    chatPeople.error = false;
    chatPeople.loading = false;
  } catch {
    if (mine !== token) return;
    chatPeople.error = true;
    chatPeople.loading = false;
  }
}

/**
 * Ставит запрос в очередь; пустой запрос сбрасывает всё и отменяет ответ в пути.
 * `allowEmpty` — выбор людей в диалоге: пустой запрос означает «весь список» (сервер ограничивает).
 */
export function searchPeople(raw: string, allowEmpty = false): void {
  const query = raw.trim();
  if (query === '' && !allowEmpty) {
    clearAll();
    return;
  }
  token += 1;
  const mine = token;
  clearTimer();
  chatPeople.query = query;
  chatPeople.loading = true;
  timer = setTimeout(() => {
    timer = null;
    void run(query, mine, allowEmpty ? PICKER_LIMIT : PEOPLE_LIMIT);
  }, PEOPLE_DEBOUNCE_MS);
}

/** Сбрасывает поиск (Esc, крестик). */
export function clearPeopleSearch(): void {
  clearAll();
}
