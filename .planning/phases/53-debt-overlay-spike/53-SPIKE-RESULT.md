# Фаза 53: результат спайка окна «поверх всех»

Заполняется по `53-HUMAN-UAT.md` (план 53-12). Допустимые значения ячейки: `перекрывает`, `нет`,
`UNVERIFIED`. Без живой проверки остаётся `UNVERIFIED`. Для строк S-15, S-16, S-17 «перекрывает»
означает: окно ведёт себя так, как описано в ожидаемом результате чек-листа.

## Предварительные наблюдения (не заменяют прогон по чек-листу)

- macOS, release-сборка, один монитор (прогон 53-10): кнопка «Закрыть тест» один раз закрыла окно
  (нажал пользователь). Windows и несколько мониторов не проверялись.

## Результаты живой проверки (пользователь, в чате, 2026-12-26)

Дословно: «Объявление поверх окон пройдено успешно. С двумя мониторами проверю позже, давай
продолжать разработку.» На уточняющий вопрос «где и поверх чего окно проверено и сработало?» выбраны
варианты:

- «Windows»: окно перекрыло обычные окна и панель задач на Windows (один монитор);
- «macOS»: окно перекрыло обычные окна и строку меню на Mac (один монитор);
- «Чужой полный экран»: перекрыло полноэкранное приложение / слайд-шоу в отмеченных ОС (Windows и
  macOS).

Вариант «RDS» не выбран. Сборка, скриншоты и значения из `spike-overlay.log` не переданы.

## Таблица «сценарий × ОС»

| № | Сценарий | macOS | Windows | RDS | Linux X11 | Linux Wayland | Состояние ОС (из лога) |
|---|----------|-------|---------|-----|-----------|---------------|------------------------|
| S-01 | Обычное окно другой программы | перекрывает | перекрывает | UNVERIFIED | UNVERIFIED | UNVERIFIED | |
| S-02 | Панель задач (Windows) или строка меню и Dock (macOS) | перекрывает ¹ | перекрывает | UNVERIFIED | UNVERIFIED | UNVERIFIED | |
| S-03 | Чужой полноэкранный режим | перекрывает | перекрывает | UNVERIFIED | UNVERIFIED | UNVERIFIED | |
| S-04 | PowerPoint, слайд-шоу ² | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | |
| S-05 | Эксклюзивный полноэкранный Direct3D | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | |
| S-06 | Демонстрация экрана в конференции (видно ли окно участникам) | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | |
| S-07 | Блокировка экрана | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | |
| S-08 | Запрос UAC (macOS: запрос пароля администратора) | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | |
| S-09 | Два монитора с разным масштабом ³ | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | |
| S-10 | Монитор подключён во время показа (покрыт ли новый) ³ | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | |
| S-11 | RDS, активный сеанс | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | |
| S-12 | RDS, отключённый сеанс | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | |
| S-13 | RDS, переподключение | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | |
| S-14 | RDS, прозрачность затемнения | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | |
| S-15 | Фокус при наборе текста | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | |
| S-16 | Alt+F4 / Cmd+W / Cmd+Q, Enter, пробел, Esc | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | |
| S-17 | Win+D, Alt+Tab (macOS: Cmd+Tab, Mission Control) | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | |
| S-18 | Прозрачность в release без `macos-private-api` | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | |

¹ Для macOS пользователь назвал обычные окна и строку меню; панель Dock отдельно не названа.

² Сообщено вместе с S-03 как «полноэкранное приложение / слайд-шоу», PowerPoint отдельно не
подтверждён.

³ Пользователь проверит позже (два монитора). Все результаты S-01..S-03 получены на одном мониторе.

Строки, не имеющие смысла для ОС (RDS для macOS, `macos-private-api` для Windows), остаются
`UNVERIFIED` и на гарантию не влияют.

## Linux: вывод из исследования

Оба столбца Linux остаются `UNVERIFIED`: стенда в этой фазе нет (D-02), живая проверка перенесена в
фазу 62. По исследованию (`53-RESEARCH.md`, `.planning/research/PITFALLS.md`, Pitfall 6): на Wayland
приложение не управляет ни положением окна, ни его уровнем, поэтому гарантии «поверх всех» там нет;
на X11 поведение зависит от оконного менеджера. На Linux спайк не включает прозрачность и не
определяет состояние ОС (`not_detected` в логе).

## Отложенный показ (PRS-06): что пишет лог

| Состояние | Windows (`quns`, `input_desktop`) | RDS | macOS (`screen_locked`, `presentation`, `fullscreen`) |
|-----------|-----------------------------------|-----|------------------------------------------------------|
| Обычная работа | UNVERIFIED | UNVERIFIED | UNVERIFIED |
| Экран заблокирован | UNVERIFIED | UNVERIFIED | UNVERIFIED |
| Презентация (слайд-шоу) | UNVERIFIED | UNVERIFIED | UNVERIFIED |
| Демонстрация экрана в конференции | UNVERIFIED | UNVERIFIED | UNVERIFIED |
| Полноэкранное приложение | UNVERIFIED | UNVERIFIED | UNVERIFIED |
| Эксклюзивный Direct3D | UNVERIFIED | UNVERIFIED | UNVERIFIED |
| Отключённый сеанс | UNVERIFIED | UNVERIFIED | UNVERIFIED |

**Выводы на сейчас:** по логу не проверено ни одно состояние — значения из `spike-overlay.log` не
передавались. Какие состояния реально определяются для отложенного показа, пока неизвестно; блок D
чек-листа остаётся за человеком и нужен до `/gsd-plan-phase 61`.

Демонстрацию экрана код отдельно не определяет ни на одной ОС: фиксируется только то, что в это
время показывают `quns` или `presentation`.

## Предлагаемая формулировка PRS-10

Составлена по заполненной таблице. В `.planning/REQUIREMENTS.md` не внесена, ждёт утверждения.

> «Поверх всех окон» гарантируется на Windows и macOS: Настойчивое окно перекрывает обычные окна других программ, панель задач Windows, строку меню macOS и чужое полноэкранное приложение (проверено на одном мониторе). Не гарантируется (исключения ОС): экран блокировки, запрос UAC (macOS — запрос пароля администратора), эксклюзивный полноэкранный Direct3D, Linux Wayland. Не проверено и в гарантию пока не входит: RDS, несколько мониторов и подключение монитора во время показа, панель Dock, слайд-шоу PowerPoint и Keynote, демонстрация экрана в конференции, фокус ввода и системные клавиши, Linux X11

Отличия от действующего текста:

- RDS убран из гарантии: ни один сценарий S-11..S-14 не проверен.
- Экран блокировки, UAC, эксклюзивный Direct3D и Wayland — исключения из исследования, живьём не
  проверялись; в гарантию они не входят в любом случае.
- Всё из перечня «не проверено» можно перевести в гарантию только после живой проверки.

## Решение по NSPanel (macOS)

NSPanel не требуется (S-03 macOS перекрывает). `tauri-nspanel` и `macos-private-api` не добавляются,
код `crates/link-app` не менялся. Проверено на одном мониторе.

## Утверждение

Не утверждено.
