#!/usr/bin/env bash
# Чистит результаты компиляции Rust в основной папке и во всех рабочих копиях (git worktree).
#
#   scripts/clean-builds.sh            удалить все результаты компиляции
#   scripts/clean-builds.sh --light    только incremental (обычно самое крупное; пересборка быстрее)
#   scripts/clean-builds.sh --dry-run  показать размеры, ничего не удалять
#
# НЕ `cargo clean`: в режиме разработки рядом с программой, в target/debug, лежат рабочая база
# trackly.db, вложения, шаблоны и сертификат. Скрипт удаляет только перечисленные в DIRS каталоги.
set -euo pipefail

DIRS=(incremental deps build examples .fingerprint)
DRY=0
for a in "$@"; do
  case "$a" in
    --light) DIRS=(incremental) ;;
    --dry-run) DRY=1 ;;
    -h | --help) sed -n '2,9s/^# \{0,1\}//p' "$0"; exit 0 ;;
    *) echo "Неизвестный параметр: $a (см. --help)" >&2; exit 2 ;;
  esac
done

if [ "$DRY" = 0 ] && pgrep -x 'cargo|rustc' >/dev/null; then
  echo "Сейчас идёт сборка (cargo/rustc). Дождитесь её окончания и запустите снова." >&2
  exit 1
fi

cd "$(dirname "$0")"
free_gb() { df -k . | awk 'NR==2 { printf "%d", $4 / 1048576 }'; }
before=$(free_gb)

list=()
while IFS= read -r root; do
  target="$root/target"
  # Ссылку не трогаем: она может вести куда угодно.
  if [ ! -d "$target" ] || [ -L "$target" ]; then continue; fi
  for profile in "$target"/{debug,release} "$target"/*/{debug,release}; do
    if [ ! -d "$profile" ] || [ -L "$profile" ]; then continue; fi
    for d in "${DIRS[@]}"; do
      dir="$profile/$d"
      if [ ! -d "$dir" ] || [ -L "$dir" ]; then continue; fi
      # Страховка: база внутри каталога компиляции — чужие данные, такой каталог пропускаем.
      if [ -n "$(find "$dir" -name '*.db' -print -quit)" ]; then
        echo "ПРОПУЩЕНО, внутри есть база: $dir" >&2
        continue
      fi
      list+=("$dir")
    done
  done
done < <(git worktree list --porcelain | sed -n 's/^worktree //p')

if [ "${#list[@]}" = 0 ]; then
  echo "Чистить нечего. Свободно ${before} ГБ."
  exit 0
fi

du -sh "${list[@]}"
if [ "$DRY" = 1 ]; then
  echo "Проверка без удаления. Свободно ${before} ГБ."
  exit 0
fi

rm -rf -- "${list[@]}"
echo "Готово. Свободно было ${before} ГБ, стало $(free_gb) ГБ."
