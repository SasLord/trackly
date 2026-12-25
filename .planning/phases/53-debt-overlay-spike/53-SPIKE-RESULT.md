# Фаза 53: результат спайка окна «поверх всех»

Заполняется по `53-HUMAN-UAT.md` (план 53-12). Допустимые значения ячейки: `перекрывает`, `нет`,
`UNVERIFIED`. Без живой проверки остаётся `UNVERIFIED`. Для строк S-15, S-16, S-17 «перекрывает»
означает: окно ведёт себя так, как описано в ожидаемом результате чек-листа.

## Предварительные наблюдения (не заменяют прогон по чек-листу)

- macOS, release-сборка, один монитор (прогон 53-10): кнопка «Закрыть тест» один раз закрыла окно
  (нажал пользователь). Windows и несколько мониторов не проверялись.

## Таблица «сценарий × ОС»

| № | Сценарий | macOS | Windows | RDS | Linux X11 | Linux Wayland | Состояние ОС (из лога) |
|---|----------|-------|---------|-----|-----------|---------------|------------------------|
| S-01 | Обычное окно другой программы | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | |
| S-02 | Панель задач (Windows) или строка меню и Dock (macOS) | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | |
| S-03 | Чужой полноэкранный режим | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | |
| S-04 | PowerPoint, слайд-шоу | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | |
| S-05 | Эксклюзивный полноэкранный Direct3D | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | |
| S-06 | Демонстрация экрана в конференции (видно ли окно участникам) | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | |
| S-07 | Блокировка экрана | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | |
| S-08 | Запрос UAC (macOS: запрос пароля администратора) | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | |
| S-09 | Два монитора с разным масштабом | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | |
| S-10 | Монитор подключён во время показа (покрыт ли новый) | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | |
| S-11 | RDS, активный сеанс | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | |
| S-12 | RDS, отключённый сеанс | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | |
| S-13 | RDS, переподключение | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | |
| S-14 | RDS, прозрачность затемнения | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | |
| S-15 | Фокус при наборе текста | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | |
| S-16 | Alt+F4 / Cmd+W / Cmd+Q, Enter, пробел, Esc | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | |
| S-17 | Win+D, Alt+Tab (macOS: Cmd+Tab, Mission Control) | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | |
| S-18 | Прозрачность в release без `macos-private-api` | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | UNVERIFIED | |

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

Демонстрацию экрана код отдельно не определяет ни на одной ОС: фиксируется только то, что в это
время показывают `quns` или `presentation`.

## Предлагаемая формулировка PRS-10

Черновик из исследования, до живой проверки. Окончательный текст составляется в плане 53-12 строго
по заполненной таблице и вносится в `.planning/REQUIREMENTS.md` только после утверждения
пользователем:

> Настойчивое окно показывается на всех мониторах поверх других окон настолько, насколько позволяет
> ОС. Гарантии нет: экран блокировки, запрос UAC, эксклюзивный полноэкранный Direct3D, Linux Wayland
> и то, что покажет спайк.

## Решение по NSPanel (macOS)

Не принято: зависит от строки S-03.

## Утверждение

Не утверждено.
