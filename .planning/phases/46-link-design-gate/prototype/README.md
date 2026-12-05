# Прототип Link (фаза 46)

## 1. Что это

Канон дизайна Trackly Link для Фаз 48–52 (D-01). Зеркало прототипа в приватном артефакте
служит только для просмотра; при расхождении права файл в репозитории.

Файлы: `rubezh-1.html` (Рубеж 1: направления дизайн-системы, логотипы, наборы эмодзи; размер
315341 Б, около 308 КБ) и `index.html` (Рубеж 2: полный прототип всех поверхностей; размер
487805 Б, около 476 КБ).

Итог Рубежа 1: три направления (А «Сланец», Б «Терракота», В «Малина») и три логотипа
переключаются в «Настройки → Оформление» и в пульте; по умолчанию направление А «Сланец» и
логотип 3, эмодзи только Twemoji.

## 2. Как открыть

Двойной щелчок по `rubezh-1.html` или `index.html` (`file://`). Сборка и сеть не нужны,
каждый файл самодостаточен. Пульт прототипа — не часть интерфейса, это только средства
просмотра: карта экранов (S-01…S-23 и их варианты), тема, направление (А/Б/В), логотип (1–3),
размер окна (1000×700 и 720×500), роль (администратор/сотрудник), связь (в сети, подключение,
нет связи), уведомления (включены, вид, звук, режим скрытия), событие (вызвать тост или
уведомление), состояние (окно свёрнуто, пустые и ошибочные состояния).

## 2а. Как проходить

Рекомендуемый порядок чек-листа Рубежа 2 (UI-SPEC §17.2): открыть беседу; написать с
форматированием; ответить; поставить реакцию правым кликом; «Информация»; переслать;
закрепить; найти сообщение и перейти; создать комнату через «Написать»; исключить участника;
получить тост и своё уведомление; «Прочитано»; меню трея; настройки; «О программе»;
служебные экраны; чат в браузерном Trackly за обе роли; модерация: удалить навсегда,
назначить Создателя, архивировать, включить расследование и открыть чужую беседу. Каждый
экран смотреть в обеих темах и на обоих размерах окна.

## 3. Карта экранов

Якоря хэша только ASCII: `#s-NN` и `#r1-N`. Зарезервированные просмотрщиком слова (например
settings, sidebar, customize, upgrade, downloads, comment-*) как якорь использовать нельзя.

| Экран | Якорь | Файл | Содержание |
|---|---|---|---|
| S-01 | `#s-01` | `index.html` | Каркас окна: логотип, вкладка «Чат», переключатель темы, учётная запись |
| S-02 | `#s-02` | `index.html` | Сайдбар: поиск, «Написать», закреплённые, список бесед |
| S-03 | `#s-03` | `index.html` | Диалог «Написать» |
| S-04 | `#s-04` | `index.html` | Шапка беседы, меню беседы, панель «Участники» |
| S-05 | `#s-05` | `index.html` | Лента: группы, дни, системные строки, правки, статусы, форматирование, реакции |
| S-06 | `#s-06` | `index.html` | Плашка закреплённого сообщения |
| S-07 | `#s-07` | `index.html` | Редактор: компактный, «Aa», плавающее меню, ссылка, @, эмодзи, вложения |
| S-08 | `#s-08` | `index.html` | Облачко реакций и контекстное меню |
| S-09 | `#s-09` | `index.html` | Полный выбор эмодзи с поиском по-русски |
| S-10 | `#s-10` | `index.html` | «Информация о сообщении» |
| S-11 | `#s-11` | `index.html` | «Переслать сообщение» |
| S-12 | `#s-12` | `index.html` | Подтверждения: удалить, исключить, покинуть комнату |
| S-13 | `#s-13` | `index.html` | Просмотр вложения |
| S-14 | `#s-14` | `index.html` | Поиск: беседы, люди, сообщения |
| S-15 | `#s-15` | `index.html` | Внутренний тост |
| S-16 | `#s-16` | `index.html` | Своё всплывающее уведомление Link |
| S-17 | `#s-17` | `index.html` | Иконка трея и меню трея |
| S-18 | `#s-18` | `index.html` | «Настройки» Link: уведомления, оформление |
| S-19 | `#s-19` | `index.html` | «О программе» с диагностикой |
| S-20 | `#s-20` | `index.html` | Служебные экраны: подключение, первая настройка, сертификат, вход, нет связи |
| S-21 | `#s-21` | `index.html` | Пустые и ошибочные состояния |
| S-22 | `#s-22` | `index.html` | Чат в браузерном Trackly: роль администратора/менеджера и сотрудника |
| S-23 | `#s-23` | `index.html` | Раздел «Link» → «Модерация» |
| R1-1 | `#r1-1` | `rubezh-1.html` | Один экран в трёх направлениях ДС (А / Б / В), светлая и тёмная темы |
| R1-2 | `#r1-2` | `rubezh-1.html` | Три логотипа: 16px, 32px, в шапке, состояния трея |
| R1-3 | `#r1-3` | `rubezh-1.html` | Два набора эмодзи: облачко, реакции, фрагмент выбора |
| R1-4 | `#r1-4` | `rubezh-1.html` | Блок выбора: направление, логотип, эмодзи |

## 4. Ограничения артефакта (по guide)

- Страница до 16 MiB, ориентир не более 2 МБ.
- Изображения только `data:` и `blob:`, поэтому эмодзи и иконки — inline SVG `<symbol>`.
  Картинки через `data:` в разметке не используются: гейт требует именно `<symbol>`.
- `fetch` на чужие хосты запрещён; внешних скриптов, стилей, шрифтов и `@import` нет.
- `alert`, `confirm`, `prompt`, печать, загрузки и чтение буфера в песочнице игнорируются:
  диалоги рисуются в DOM, «Скопировать диагностику» вызывает `navigator.clipboard.writeText`
  в `try/catch` с видимым откатом.
- `localStorage` может бросать исключение: состояние держится в памяти.
- Звук играет только из обработчика клика.
- Тема: просмотрщик может задать `data-theme` или ничего; собственный переключатель
  имеет приоритет.

## 5. Атрибуция эмодзи

- Twemoji, репозиторий jdecked/twemoji, версия v17.0.3. Графика под лицензией CC-BY 4.0,
  © авторы Twemoji; код под MIT. Текст лицензии на сайте Creative Commons.
  Видимая строка в «О программе»: «Эмодзи: Twemoji, лицензия CC-BY 4.0».
- Fluent Emoji (microsoft/fluentui-emoji, лицензия MIT, © Microsoft) встроен только в
  `rubezh-1.html`, где сравнивались два набора; `index.html` использует один Twemoji и
  Fluent не содержит. Вариант Flat (Color весит 1042 КБ на 64 символа, Flat — 134 КБ).
  Полный текст лицензии:

```
MIT License

Copyright (c) Microsoft Corporation.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE
```

- Twemoji v17.0.3 (тег репозитория jdecked/twemoji): код под MIT, графика под CC-BY 4.0;
  правообладатели в LICENSE: Jason Sofonia & Justine De Caires, Twitter.

## 6. Проверки

```
node scripts/check-prototype.mjs --all
node scripts/check-prototype.mjs --final
node scripts/check-prototype.mjs --contrast
node scripts/check-prototype.mjs --selftest
node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256 <файлы>
```

Selftest и `--all` запускает CI (шаг Root gate selftests в `ci-fast.yml`); `--final`
запускается в плане 46-13. Гейты выполняются и на Node 20 (как в CI), и на локальной версии.

## 7. Приватность

Только вымышленные данные: «Иванов И.И.», «Петров П.П.», «Сидорова А.В.», «Кузнецов Д.О.»,
комнаты «Отдел снабжения» и «Склад — смена», сервер `trackly.example.local`, компьютер
`PC-EXAMPLE-01`. Скриншоты PNG/JPG и любые бинарные файлы в репозиторий не коммитить
(гейт класса V-11 краснеет). Реальных ФИО, названия организации, адресов и реквизитов
нет и быть не должно.
