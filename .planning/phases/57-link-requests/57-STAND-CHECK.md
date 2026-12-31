# Фаза 57: проверка на стенде

Дата: 2026-12-31. Стенд - `stand_chat_access` (настоящий сервер, временная база, вымышленные люди и
тексты); как запустить, написано в `docs/TESTING.md`. Рабочая и dev-база не открывались, снимки
экрана в репозиторий не положены.

## 1. Скорость

`feed_and_search_speed`, сборка `--release`, Apple M3 Pro, 36 ГБ, macOS 27.2. 20 000 вымышленных
заявок, около 70 000 сообщений, 48 000 записей журнала. Пять вызовов подряд, порог медианы 300 мс.
Администратор здесь не читал ничего, Менеджер прочитал девять заявок из десяти.
Засев: 0.9 с; запуск с переносом переписки: 5.9 с.

| Вызов | Строк | Медиана, мс | Худшее, мс |
|---|---|---|---|
| requests_feed, admin, active, страница 1 | 50 | 22.9 | 25.3 |
| requests_feed, admin, active, страница 10 | 50 | 32.8 | 33.2 |
| requests_feed, admin, closed, страница 1 | 50 | 22.9 | 23.9 |
| requests_feed, admin, closed, страница 10 | 50 | 31.6 | 31.8 |
| requests_feed, admin, all, страница 1 | 50 | 33.1 | 33.3 |
| requests_feed, admin, all, страница 10 | 50 | 50.0 | 50.6 |
| requests_search, admin, «о» | 20 | 45.3 | 45.6 |
| requests_search, admin, «мон» | 20 | 37.9 | 38.1 |
| requests_search, admin, «118» | 20 | 35.8 | 36.3 |
| requests_search, admin, «ъъъ» | 0 | 31.8 | 32.0 |
| request_chat_search, admin, «ка» | 20 | 1.3 | 1.3 |
| request_chat_search, admin, «заб» | 20 | 7.0 | 7.7 |
| request_chat_search, admin, «кабель питания» | 20 | 9.8 | 10.4 |
| request_chat_unread, admin | 19922 | 179.5 | 180.1 |
| requests_feed, manager, active, страница 1 | 50 | 23.2 | 23.4 |
| requests_feed, manager, active, страница 10 | 50 | 33.0 | 33.6 |
| requests_feed, manager, closed, страница 1 | 50 | 22.3 | 22.4 |
| requests_feed, manager, closed, страница 10 | 50 | 31.1 | 31.7 |
| requests_feed, manager, all, страница 1 | 50 | 32.6 | 32.7 |
| requests_feed, manager, all, страница 10 | 50 | 49.6 | 49.9 |
| requests_search, manager, «о» | 20 | 45.4 | 45.7 |
| requests_search, manager, «мон» | 20 | 37.8 | 37.9 |
| requests_search, manager, «118» | 20 | 36.0 | 36.2 |
| requests_search, manager, «ъъъ» | 0 | 31.7 | 32.0 |
| request_chat_search, manager, «ка» | 20 | 1.3 | 1.4 |
| request_chat_search, manager, «заб» | 20 | 7.2 | 8.1 |
| request_chat_search, manager, «кабель питания» | 20 | 10.9 | 11.0 |
| request_chat_unread, manager | 2010 | 43.2 | 43.6 |
| requests_feed, employee, active, страница 1 | 50 | 11.2 | 11.8 |
| requests_feed, employee, active, страница 10 | 50 | 11.6 | 12.2 |
| requests_feed, employee, closed, страница 1 | 50 | 10.1 | 10.3 |
| requests_feed, employee, closed, страница 10 | 50 | 10.7 | 11.2 |
| requests_feed, employee, all, страница 1 | 50 | 12.2 | 12.3 |
| requests_feed, employee, all, страница 10 | 50 | 13.6 | 13.8 |
| requests_search, employee, «о» | 20 | 26.9 | 27.6 |
| requests_search, employee, «мон» | 20 | 31.4 | 31.9 |
| requests_search, employee, «118» | 20 | 35.3 | 35.6 |
| requests_search, employee, «ъъъ» | 0 | 31.8 | 32.1 |
| request_chat_search, employee, «ка» | 20 | 15.4 | 15.6 |
| request_chat_search, employee, «заб» | 20 | 4.9 | 5.4 |
| request_chat_search, employee, «кабель питания» | 20 | 8.1 | 8.5 |
| request_chat_unread, employee | 892 | 14.7 | 15.3 |

До исправления `request_chat_unread` Администратора занимал 793 мс, Менеджера 107 мс, Сотрудника 43 мс:
упоминания и реакции запрашивались отдельно по каждой заявке. Теперь - только там, где они возможны.
В засеве нет ответов и упоминаний; каждая заявка с ними добавляет три коротких запроса.

## 2. Миграция V081 на копии базы версии 80

`v081_on_copy_of_v80`: вымышленная база версии 80 (3000 заявок и сценарии стенда), копия поднята до 81.

- V081 на копии: 7 мс
- таблиц без изменений: 88, строк в них: 27762
- прежний выбор реакций перенесён в обе группы, остальные поводы включены, направление и время записи целы
- `integrity_check` - ok, исходный файл побайтно прежний
