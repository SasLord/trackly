// Слова чата заявки, одни на Trackly и Link (Фаза 57, D-01; 56-UI-SPEC §7, §8).
import type { PeopleSource } from '@trackly/chat/policies/mentionList';
import type { ThreadTexts } from '@trackly/chat/policies/threadModels';

export const THREAD_TEXT = {
  loading: 'Загрузка переписки…',
  loadError: 'Не удалось загрузить переписку.',
  retry: 'Повторить',
  denied: 'Нет доступа к переписке этой заявки.',
  fileMissing: 'Файл не найден на диске.',
  fileError: 'Не удалось открыть файл. Попробуйте ещё раз.',
} as const;

/** Вместо ленты, пока старая переписка не перенесена. */
export const NOT_MIGRATED_TEXT = {
  title: 'Переписка ещё не перенесена',
  body: 'После обновления не удалось перенести сообщения в новый чат. Прежняя переписка сохранена, с заявкой можно работать как обычно. Trackly попробует перенести её снова при следующем запуске.',
  admin: 'Причина записана в журнал работы программы.',
} as const;

/** Подсказка «@». */
export const PEOPLE_TEXT: Omit<PeopleSource, 'load'> = {
  emptyText: 'Никого не найдено среди тех, у кого есть доступ к заявке',
  groups: ['Участвуют в заявке', 'Другие специалисты'],
};

/** `mergedInto` - заявка, куда перенесли сообщения; null - не переносили. */
export function requestThreadTexts(mergedInto: number | null): ThreadTexts {
  return {
    feedLabel: 'Переписка по заявке',
    divider: 'Новое',
    placeholder: 'Написать сообщение…',
    emptyTitle:
      mergedInto === null ? 'Сообщений пока нет' : `Сообщения перенесены в заявку №${mergedInto}`,
    emptyBody:
      mergedInto === null
        ? 'Напишите, если нужно что-то уточнить по заявке. Можно приложить фото или файл.'
        : null,
    forwardNote: 'Получатели увидят сообщение, даже если у них нет доступа к заявке.',
    deleteFilesNote: 'Файлы останутся во «Вложениях» заявки.',
    removedFileHint: 'Убранный файл исчезнет и из «Вложений» заявки.',
    loading: THREAD_TEXT.loading,
    loadError: THREAD_TEXT.loadError,
    closedDraft: 'Заявка закрыта. Черновик удалён.',
    closedEdit: 'Заявка закрыта. Правка не сохранена.',
    closedPending: 'Заявка закрыта — сообщение не отправлено',
  };
}
