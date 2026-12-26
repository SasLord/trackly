# Phase 55: Виды бесед и единый доступ - Discussion Log

> **Audit trail only.** Do not use as input to planning, research, or execution agents.
> Decisions are captured in CONTEXT.md — this log preserves the alternatives considered.

**Date:** 2026-12-26
**Phase:** 55-conversation-kinds-access
**Areas discussed:** Участники заявки, Ответ постороннему, Объём фазы

---

## Участники заявки

| Option | Description | Selected |
|--------|-------------|----------|
| Оставить участников | Админ, Менеджер, автор + `request_participants`, как сейчас | ✓ |
| Только автор и персонал | Участники теряют доступ | |

**User's choice:** Оставить участников. Критерий 1 ROADMAP уточнён.

## 403 или 404

| Option | Description | Selected |
|--------|-------------|----------|
| 404 везде | И в `chat_*`, и в новом вычислителе | ✓ |
| 404 только в новом | `chat_*` оставить с 403 до Фазы 56 | |

**User's choice:** 404 везде.

## Объём фазы

| Option | Description | Selected |
|--------|-------------|----------|
| Только каркас | request+announcement в enum, вычислитель, тест; беседы — в 56; announcement закрыт до 59 | ✓ |
| Ещё и создавать беседы | Пустые беседы для заявок уже в 55 | |
| Без announcement | Вторая перестройка таблицы в 59 | |

**User's choice:** Только каркас.

## Claude's Discretion
- Хранение личного состояния, форма API вычислителя, колонки/индексы, порядок перестройки.

## Deferred Ideas
- Создание бесед заявок и перенос истории — Фаза 56; доступ к объявлениям — Фаза 59.
