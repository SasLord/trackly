// Обёртка localStorage для локальных копий черновиков (D-03). Реализация подменяется в тестах;
// недоступное хранилище (приватный режим, квота) не роняет чат.

export interface ChatStorage {
  get(key: string): string | null;
  set(key: string, value: string): void;
  remove(key: string): void;
}

function browserStorage(): ChatStorage {
  return {
    get(key) {
      try {
        return globalThis.localStorage?.getItem(key) ?? null;
      } catch {
        return null;
      }
    },
    set(key, value) {
      try {
        globalThis.localStorage?.setItem(key, value);
      } catch {
        // хранилище недоступно или переполнено: копия просто не сохраняется
      }
    },
    remove(key) {
      try {
        globalThis.localStorage?.removeItem(key);
      } catch {
        // нечего удалять
      }
    },
  };
}

let impl: ChatStorage | null = null;

export function getStorage(): ChatStorage {
  if (!impl) impl = browserStorage();
  return impl;
}

/** Подмена хранилища (тесты); null возвращает localStorage. */
export function setStorage(s: ChatStorage | null): void {
  impl = s;
}

/** Виды локальных данных чата, привязанных к пользователю. */
const USER_KINDS = ['draft', 'pending'] as const;

/** Ключ локальных копий черновиков пользователя: единственный источник формы ключа. */
export function draftKey(userId: number): string {
  return `trackly:chat:draft:${userId}`;
}

/** Ключ очереди неотправленного пользователя (появится вместе с pending). */
export function pendingKey(userId: number): string {
  return `trackly:chat:pending:${userId}`;
}

let rememberedId: number | null = null;

/**
 * Запоминает id пользователя, под которым пишутся копии. Пока запомненный id не сброшен,
 * другой id не принимается: к моменту сброса хост уже отдаёт нового пользователя (или null),
 * стирать нужно именно прежнего.
 */
export function noteUser(userId: number | null): void {
  if (userId !== null && rememberedId === null) rememberedId = userId;
}

export function rememberedUser(): number | null {
  return rememberedId;
}

/** Стирает все локальные копии пользователя; безопасно для неизвестного id. */
export function purgeUser(userId: number | null): void {
  if (userId === null) return;
  const s = getStorage();
  for (const kind of USER_KINDS) s.remove(`trackly:chat:${kind}:${userId}`);
}

/** Сброс при смене пользователя: стирает копии ЗАПОМНЕННОГО id и забывает его. */
export function purgeRememberedUser(): void {
  purgeUser(rememberedId);
  rememberedId = null;
}
