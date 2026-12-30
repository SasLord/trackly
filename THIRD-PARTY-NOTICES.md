# Уведомления о сторонних компонентах

## libheif и libde265 (LGPL-3.0)

Для конвертации фотографий HEIC в JPEG сборки Trackly для Windows с включённой
Cargo-фичей `heic` статически линкуют:

- **libheif**, лицензия LGPL-3.0 — https://github.com/strukturag/libheif
- **libde265**, лицензия LGPL-3.0 — https://github.com/strukturag/libde265

В сборки без фичи `heic` (по умолчанию, а также macOS и Linux) эти библиотеки
не входят; HEIC в них отклоняется с предложением сохранить файл как JPEG.
Кодировщик HEVC (x265, GPL) не используется.

Получение исходных кодов и пересборка: исходный код Trackly публичен (репозиторий
на GitHub). Шаги сборки с этими библиотеками (vcpkg, триплет
`x64-windows-static-md`, `cargo build -p trackly-app --features heic`)
приведены в `.github/workflows/heic-spike.yml`. Исходные коды библиотек доступны по
ссылкам выше; получатель вправе заменить версию библиотеки и пересобрать
приложение этой же командой.

Привязка к libheif на стороне Rust — крейты `libheif-rs` / `libheif-sys`
(MIT).

## tauri-plugin-window-state

Trackly Link запоминает размер и положение окна плагином **tauri-plugin-window-state**
(MIT OR Apache-2.0) — https://github.com/tauri-apps/plugins-workspace

## Feather Icons

Контур иконки `packages/link-design/icons/wrench.svg` — `tool` из набора **Feather Icons**
(MIT) — https://github.com/feathericons/feather, пересчитан с сетки 24×24 на 20×20.

```text
The MIT License (MIT)

Copyright (c) 2013-2023 Cole Bemis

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
SOFTWARE.
```
