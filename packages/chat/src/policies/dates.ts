// Время и подписи дней сайдбара и ленты (UI-SPEC §6.2, §7.3). ЛОКАЛЬНОЕ время, секунды unix.
// Чистый TS без импортов — Node-гейт исполняет файл настоящим кодом.

const MONTHS = [
  'января',
  'февраля',
  'марта',
  'апреля',
  'мая',
  'июня',
  'июля',
  'августа',
  'сентября',
  'октября',
  'ноября',
  'декабря',
];
const WEEKDAYS_FULL = [
  'Воскресенье',
  'Понедельник',
  'Вторник',
  'Среда',
  'Четверг',
  'Пятница',
  'Суббота',
];
const WEEKDAYS_SHORT = ['вс', 'пн', 'вт', 'ср', 'чт', 'пт', 'сб'];

const pad = (n: number): string => String(n).padStart(2, '0');

function startOfDay(sec: number): Date {
  const d = new Date(sec * 1000);
  return new Date(d.getFullYear(), d.getMonth(), d.getDate());
}

/** Разница в календарных днях: now - ts (локально). */
function diffDays(tsSec: number, nowSec: number): number {
  return Math.round((startOfDay(nowSec).getTime() - startOfDay(tsSec).getTime()) / 86_400_000);
}

/** Дней от понедельника текущей недели (пн = 0). */
function sinceMonday(sec: number): number {
  return (new Date(sec * 1000).getDay() + 6) % 7;
}

/** `ЧЧ:мм` в локальном времени. */
export function timeHHmm(sec: number): string {
  const d = new Date(sec * 1000);
  return `${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

/** Ключ дня `гггг-мм-дд` (локально). */
export function dayKey(sec: number): string {
  const d = new Date(sec * 1000);
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

export function sameDay(aSec: number, bSec: number): boolean {
  return dayKey(aSec) === dayKey(bSec);
}

/** Подпись времени в строке беседы: «14:32» / «вчера» / «пн» / «03.12» / «03.12.25». */
export function listTime(nowSec: number, tsSec: number): string {
  const diff = diffDays(tsSec, nowSec);
  if (diff <= 0) return timeHHmm(tsSec);
  if (diff === 1) return 'вчера';
  const d = new Date(tsSec * 1000);
  if (diff <= sinceMonday(nowSec)) return WEEKDAYS_SHORT[d.getDay()];
  const dm = `${pad(d.getDate())}.${pad(d.getMonth() + 1)}`;
  const now = new Date(nowSec * 1000);
  return d.getFullYear() === now.getFullYear() ? dm : `${dm}.${pad(d.getFullYear() % 100)}`;
}

/** Разделитель дня ленты: «Сегодня» / «Вчера» / «Среда, 3 декабря» / «3 декабря 2025». */
export function dayLabel(tsSec: number, nowSec: number): string {
  const diff = diffDays(tsSec, nowSec);
  if (diff === 0) return 'Сегодня';
  if (diff === 1) return 'Вчера';
  const d = new Date(tsSec * 1000);
  const base = `${d.getDate()} ${MONTHS[d.getMonth()]}`;
  if (d.getFullYear() === new Date(nowSec * 1000).getFullYear())
    return `${WEEKDAYS_FULL[d.getDay()]}, ${base}`;
  return `${base} ${d.getFullYear()}`;
}

/** Подряд идущие сообщения одного автора с разницей ≤ 5 минут — одна группа. */
export function sameGroup(prevSec: number, nextSec: number): boolean {
  return nextSec - prevSec <= 300;
}

/** Полная дата для `title` времени сообщения: «3 декабря 2026, 14:32» (локальное время, §7.1). */
export function fullDateTitle(tsSec: number): string {
  const d = new Date(tsSec * 1000);
  return `${d.getDate()} ${MONTHS[d.getMonth()]} ${d.getFullYear()}, ${timeHHmm(tsSec)}`;
}

/** «14 декабря» или «14 декабря 2025», если год другой. */
function dayMonth(tsSec: number, nowSec: number): string {
  const d = new Date(tsSec * 1000);
  const base = `${d.getDate()} ${MONTHS[d.getMonth()]}`;
  return d.getFullYear() === new Date(nowSec * 1000).getFullYear()
    ? base
    : `${base} ${d.getFullYear()}`;
}

/** Когда случилось: «сегодня, 14:35» / «вчера, 14:35» / «14 декабря» / «14 декабря 2025». */
export function happenedAt(tsSec: number, nowSec: number): string {
  const diff = diffDays(tsSec, nowSec);
  if (diff <= 0) return `сегодня, ${timeHHmm(tsSec)}`;
  if (diff === 1) return `вчера, ${timeHHmm(tsSec)}`;
  return dayMonth(tsSec, nowSec);
}

/** С какого времени длится: «с 14:35» / «со вчера» / «с 12 декабря» / «с 12 декабря 2025». */
export function sinceWhen(tsSec: number, nowSec: number): string {
  const diff = diffDays(tsSec, nowSec);
  if (diff <= 0) return `с ${timeHHmm(tsSec)}`;
  if (diff === 1) return 'со вчера';
  // «со второго», но «с двенадцатого».
  const prep = new Date(tsSec * 1000).getDate() === 2 ? 'со' : 'с';
  return `${prep} ${dayMonth(tsSec, nowSec)}`;
}
