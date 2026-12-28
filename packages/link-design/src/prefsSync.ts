// Синхронизация настроек Link с сервером (Phase 51, D-19/D-21; U-CR-02, U-WR-05). Чистый TS без
// транспорта: чтение и запись внедряются, поэтому поведение исполняется гейтом
// check-link-prefs-mirror на стенде без окна Link.
//
// Модель: `confirmed` — последнее значение, подтверждённое сервером (ответ записи или чтения);
// поверх него накладываются patch'и ещё не завершённых записей. Отсюда три свойства:
//   - сигнал scope=prefs, который сервер шлёт и самому пишущему, не отменяет запись в очереди
//     и не откатывает переключатель: чтение меняет только `confirmed`, оптимистичные patch'и
//     остаются сверху, пока их запись не ответит;
//   - ошибка записи снимает только её patch: показывается подтверждённое сервером значение
//     плюс остальные ожидающие записи, а не оптимистичное значение более ранней неудачной;
//   - ответ чтения, начатого до завершения какой-либо записи, устарел и не применяется; после
//     опустошения очереди такое чтение повторяется, чтобы подхватить итог с сервера.
// Сброс (выход пользователя) — отдельная эпоха: записи прежнего пользователя не исполняются.
import { DEFAULT_PREFS, normalizePrefs, type LinkPrefs } from './prefs';

export interface PrefsSyncApi {
  get(): Promise<unknown>;
  set(patch: Partial<LinkPrefs>): Promise<unknown>;
}

export interface PrefsSyncState {
  prefs: LinkPrefs;
  /** Последняя запись не удалась и её значение снято; сбрасывается успешной записью. */
  failed: boolean;
  /** Значения пришли с сервера; до первого ответа и после сброса показаны умолчания. */
  loaded: boolean;
}

export interface PrefsSync {
  current(): PrefsSyncState;
  refresh(): Promise<void>;
  set(patch: Partial<LinkPrefs>): Promise<void>;
  reset(): void;
}

interface Pending {
  id: number;
  patch: Partial<LinkPrefs>;
}

export function createPrefsSync(
  api: PrefsSyncApi,
  onChange: (s: PrefsSyncState) => void,
): PrefsSync {
  let confirmed: LinkPrefs = DEFAULT_PREFS;
  let failed = false;
  let loaded = false;
  let resetEpoch = 0;
  let readSeq = 0;
  /** Число завершённых записей: чтение, во время которого запись ответила, устарело. */
  let writesDone = 0;
  let refreshAfterDrain = false;
  let nextId = 0;
  let pending: Pending[] = [];
  let queue: Promise<void> = Promise.resolve();

  const view = (): LinkPrefs =>
    pending.length === 0
      ? confirmed
      : normalizePrefs(pending.reduce<LinkPrefs>((acc, p) => ({ ...acc, ...p.patch }), confirmed));
  const emit = () => onChange({ prefs: view(), failed, loaded });

  async function refresh(): Promise<void> {
    const my = ++readSeq;
    const re = resetEpoch;
    const writes = writesDone;
    try {
      const raw = await api.get();
      if (re !== resetEpoch || my !== readSeq) return;
      if (writes !== writesDone) {
        // Запись ответила, пока шло чтение: ответ может быть старше её. Перечитать позже.
        if (pending.length === 0) void refresh();
        else refreshAfterDrain = true;
        return;
      }
      confirmed = normalizePrefs(raw);
      loaded = true;
      emit();
    } catch {
      // сеть недоступна: остаётся прежнее значение
    }
  }

  function settle(id: number): void {
    pending = pending.filter((p) => p.id !== id);
    writesDone += 1;
    if (pending.length === 0 && refreshAfterDrain) {
      refreshAfterDrain = false;
      void refresh();
    }
  }

  return {
    current: () => ({ prefs: view(), failed, loaded }),
    refresh,
    set(patch: Partial<LinkPrefs>): Promise<void> {
      const re = resetEpoch;
      const id = ++nextId;
      pending.push({ id, patch });
      emit();
      const job = queue.then(async () => {
        if (re !== resetEpoch) return; // выход пользователя между вызовом и записью
        try {
          const reply = await api.set(patch);
          if (re !== resetEpoch) return;
          confirmed = normalizePrefs(reply);
          loaded = true;
          failed = false;
        } catch {
          if (re !== resetEpoch) return;
          failed = true;
        }
        settle(id);
        emit();
      });
      queue = job;
      return job;
    },
    reset(): void {
      resetEpoch += 1;
      readSeq += 1;
      pending = [];
      refreshAfterDrain = false;
      queue = Promise.resolve();
      confirmed = DEFAULT_PREFS;
      failed = false;
      loaded = false;
      emit();
    },
  };
}
