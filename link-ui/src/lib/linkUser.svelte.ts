// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Пользователь Link для хоста чата и вложений (U-WR-11). Хранится в $state, поэтому
// `$derived(getChatHost().userId())` в ChatShell пересчитывается при входе и смене пользователя
// (get(store) зависимостью руны не является). В offline остаётся последний известный: связь
// пропала, сеанс тот же — свои сообщения не должны рисоваться чужими. Сбрасывается в состояниях
// без сеанса (вход, отзыв, настройка, несовпадение сертификата).
import { linkStore } from './linkState';

const me = $state({ id: null as number | null });
let started = false;

/** Подписка на состояние Link; повторный вызов — без второй подписки. */
export function startLinkUser(): void {
  if (started) return;
  started = true;
  linkStore.subscribe((s) => {
    const st = s.state;
    if (st.kind === 'connected') me.id = st.user.id;
    else if (st.kind !== 'offline' && st.kind !== 'starting') me.id = null;
  });
}

/** id пользователя Link (реактивно); до первого входа — null. */
export function linkUserId(): number | null {
  return me.id;
}
