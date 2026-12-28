//! Файлы аватарок (Phase 55.3): `<каталог БД>/avatars`, отдельно от вложений.
//!
//! Имена плоские: `<ключ>-src.jpg`, `<ключ>-l.jpg`, `<ключ>-s.jpg`; пока файл
//! пишется, к имени добавлено `.tmp`. Путь строится только из ключа, прошедшего
//! `valid_key`, а массовое удаление касается только имён, разобранных
//! `parse_name`. Операции синхронные: звать из `spawn_blocking`.

use std::collections::HashSet;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, SystemTime};

use tempfile::NamedTempFile;
use trackly_core::error::AppError;

const TMP_SUFFIX: &str = ".tmp";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AvatarKind {
    Source,
    Large,
    Small,
}

impl AvatarKind {
    const ALL: [Self; 3] = [Self::Source, Self::Large, Self::Small];

    /// Вид из адреса картинки.
    pub fn from_url(s: &str) -> Option<Self> {
        match s {
            "source" => Some(Self::Source),
            "large" => Some(Self::Large),
            "small" => Some(Self::Small),
            _ => None,
        }
    }

    fn suffix(self) -> &'static str {
        match self {
            Self::Source => "src",
            Self::Large => "l",
            Self::Small => "s",
        }
    }

    fn file_name(self, key: &str) -> String {
        format!("{key}-{}.jpg", self.suffix())
    }
}

/// `^[0-9a-f]{32}$`.
pub fn valid_key(k: &str) -> bool {
    k.len() == 32 && k.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

struct ParsedName<'a> {
    key: &'a str,
    temporary: bool,
}

/// Единственный разбор имён перед удалением: `None` — файл не наш, не трогать.
fn parse_name(name: &str) -> Option<ParsedName<'_>> {
    let (base, temporary) = match name.strip_suffix(TMP_SUFFIX) {
        Some(base) => (base, true),
        None => (name, false),
    };
    let (key, suffix) = base.strip_suffix(".jpg")?.split_once('-')?;
    if !valid_key(key) || !AvatarKind::ALL.iter().any(|k| k.suffix() == suffix) {
        return None;
    }
    Some(ParsedName { key, temporary })
}

/// Обычные файлы каталога с именами по маске; симлинки и чужие имена пропущены.
fn list_own(dir: &Path) -> io::Result<Vec<(String, fs::Metadata)>> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if parse_name(&name).is_none() {
            continue;
        }
        let meta = match fs::symlink_metadata(entry.path()) {
            Ok(m) => m,
            // Файл стёрли между чтением каталога и этим местом.
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
        };
        if meta.file_type().is_file() {
            out.push((name, meta));
        }
    }
    Ok(out)
}

/// Сколько раз повторить операцию над занятым файлом; паузы 50, 100 и 150 мс.
const HELD_RETRIES: u64 = 3;

/// На Windows файл может держать антивирус: переименование тогда даёт отказ в
/// доступе, удаление — ещё и `ERROR_SHARING_VIOLATION` (32).
fn held(e: &io::Error) -> bool {
    e.kind() == io::ErrorKind::PermissionDenied || (cfg!(windows) && e.raw_os_error() == Some(32))
}

fn held_pause(attempt: u64) {
    thread::sleep(Duration::from_millis(50 * attempt));
}

/// `remove_if_present` с повтором для занятого файла.
fn remove_patiently(path: &Path) -> io::Result<bool> {
    let mut attempt = 0;
    loop {
        match remove_if_present(path) {
            Err(e) if held(&e) && attempt < HELD_RETRIES => {
                attempt += 1;
                held_pause(attempt);
            }
            result => return result,
        }
    }
}

/// `Ok(false)` — файла уже не было.
fn remove_if_present(path: &Path) -> io::Result<bool> {
    match fs::remove_file(path) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

/// Временный файл `<имя>.tmp`; удаляется сам, если его не переименовали.
fn create_temp(dir: &Path, name: &str) -> io::Result<NamedTempFile> {
    tempfile::Builder::new()
        .prefix(name)
        .suffix(TMP_SUFFIX)
        .rand_bytes(0)
        .tempfile_in(dir)
}

/// Переименование с повтором для занятого файла.
/// `overwrite == false` — готовый файл с этим именем считается ошибкой.
fn persist(mut temp: NamedTempFile, dest: &Path, overwrite: bool) -> io::Result<()> {
    let mut attempt = 0;
    loop {
        let result = if overwrite {
            temp.persist(dest)
        } else {
            temp.persist_noclobber(dest)
        };
        match result {
            Ok(_) => return Ok(()),
            Err(e) if held(&e.error) && attempt < HELD_RETRIES => {
                attempt += 1;
                temp = e.file;
                held_pause(attempt);
            }
            Err(e) => return Err(e.error),
        }
    }
}

fn storage_err(what: &str, e: &io::Error) -> AppError {
    AppError::Validation {
        field: "avatars".to_string(),
        message: format!("{what}: {e}"),
    }
}

#[derive(Debug, Clone)]
pub struct AvatarStore {
    root: PathBuf,
}

impl AvatarStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn ensure_dirs(&self) -> Result<(), AppError> {
        fs::create_dir_all(&self.root)
            .map_err(|e| storage_err("Не удалось создать каталог аватарок", &e))
    }

    pub fn path(&self, key: &str, kind: AvatarKind) -> Result<PathBuf, AppError> {
        if !valid_key(key) {
            return Err(AppError::Validation {
                field: "key".to_string(),
                message: "Некорректный ключ аватарки".to_string(),
            });
        }
        Ok(self.root.join(kind.file_name(key)))
    }

    /// Пишет три файла целиком или не оставляет ни одного. Ключ обязан быть
    /// новым: занятое имя — ошибка, прежний файл не меняется.
    pub fn write(
        &self,
        key: &str,
        source: &[u8],
        large: &[u8],
        small: &[u8],
    ) -> Result<(), AppError> {
        let files = [
            (self.path(key, AvatarKind::Source)?, source),
            (self.path(key, AvatarKind::Large)?, large),
            (self.path(key, AvatarKind::Small)?, small),
        ];
        let mut created: Vec<&Path> = Vec::new();
        let result = (|| -> io::Result<()> {
            fs::create_dir_all(&self.root)?;
            let mut temps = Vec::with_capacity(files.len());
            for ((_, bytes), kind) in files.iter().zip(AvatarKind::ALL) {
                let mut temp = create_temp(&self.root, &kind.file_name(key))?;
                temp.write_all(bytes)?;
                temp.as_file().sync_all()?;
                temps.push(temp);
            }
            for (temp, (dest, _)) in temps.into_iter().zip(&files) {
                persist(temp, dest, false)?;
                created.push(dest);
            }
            Ok(())
        })();
        result.map_err(|e| {
            for p in &created {
                if let Err(re) = remove_patiently(p) {
                    tracing::warn!(error = %re, "не удалось убрать файл незавершённой аватарки");
                }
            }
            storage_err("Не удалось сохранить фото", &e)
        })
    }

    /// Стирает исходник и обе копии. Отсутствие файла — успех; ошибка на одном
    /// не мешает стереть остальные, возвращается первая.
    pub fn remove(&self, key: &str) -> io::Result<()> {
        if !valid_key(key) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "некорректный ключ аватарки",
            ));
        }
        let mut first_err = None;
        for kind in AvatarKind::ALL {
            if let Err(e) = remove_patiently(&self.root.join(kind.file_name(key))) {
                first_err.get_or_insert(e);
            }
        }
        first_err.map_or(Ok(()), Err)
    }

    /// Убирает файлы, чей ключ не в `live` и которым больше `older_than`:
    /// незавершённые загрузки и фото, которые не удалось стереть сразу.
    /// `only` — папка общая с другой базой: стирать только эти ключи, остальные файлы
    /// могут быть её фото. Возвращает число удалённых файлов.
    pub fn sweep(
        &self,
        live: &HashSet<String>,
        only: Option<&HashSet<String>>,
        older_than: Duration,
    ) -> io::Result<usize> {
        let now = SystemTime::now();
        let mut removed = 0;
        let mut first_err = None;
        for (name, meta) in list_own(&self.root)? {
            let orphan = parse_name(&name).is_some_and(|p| {
                !live.contains(p.key) && only.is_none_or(|keys| keys.contains(p.key))
            });
            // Время неизвестно или в будущем — считаем файл свежим.
            let old = meta
                .modified()
                .ok()
                .and_then(|m| now.duration_since(m).ok())
                .is_some_and(|age| age > older_than);
            if !orphan || !old {
                continue;
            }
            match remove_if_present(&self.root.join(&name)) {
                Ok(true) => removed += 1,
                Ok(false) => {}
                Err(e) => {
                    first_err.get_or_insert(e);
                }
            }
        }
        first_err.map_or(Ok(removed), Err)
    }
}

/// Копирует `name` из `src` в `dest` через временный файл.
/// `Ok(false)` — фото успели стереть, копировать нечего.
fn mirror_file(src: &Path, dest: &Path, name: &str) -> io::Result<bool> {
    let mut input = match fs::File::open(src.join(name)) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e),
    };
    // Остаток прерванной копии занял бы имя временного файла.
    remove_if_present(&dest.join(format!("{name}{TMP_SUFFIX}")))?;
    let mut temp = create_temp(dest, name)?;
    io::copy(&mut input, &mut temp)?;
    temp.as_file().sync_all()?;
    persist(temp, &dest.join(name), true)?;
    Ok(true)
}

/// Обновляет копию фото в `dest`: докопирует живые и удаляет стёртые (D-18).
/// `live` и `erased` — ключи стоящих и стёртых фото из БД. Остальное в `dest` не
/// трогает: там могут лежать фото другой базы, которая делает копии в ту же папку.
///
/// Живой ключ без файла в `src` значит, что файлы потеряны (вернули одну БД без
/// `avatars`): в `dest` может лежать последняя копия, она остаётся.
///
/// `src` читается целиком до первого изменения в `dest`: если он не читается,
/// `dest` остаётся прежним. Нет `src` — `Ok((0, 0))`. Ошибка на отдельном файле
/// не останавливает остальные, возвращается первая. `src` и `dest` — один каталог
/// (копия в папку самой БД): ничего не делает.
pub fn mirror_avatars(
    src: &Path,
    dest: &Path,
    live: &HashSet<String>,
    erased: &HashSet<String>,
) -> io::Result<(usize, usize)> {
    let Some(mut photos) = photos_to_copy(src, dest)? else {
        return Ok((0, 0));
    };
    photos.retain(|(name, _)| parse_name(name).is_some_and(|p| live.contains(p.key)));

    let found: HashSet<&str> = photos.iter().map(|(name, _)| name.as_str()).collect();
    let lost = live
        .iter()
        .filter(|key| {
            AvatarKind::ALL
                .iter()
                .any(|kind| !found.contains(kind.file_name(key).as_str()))
        })
        .count();
    if lost > 0 {
        tracing::warn!(
            count = lost,
            "у части фото нет файлов рядом с БД; их прежние копии сохранены"
        );
    }

    fs::create_dir_all(dest)?;
    let mut first_err = None;

    // Сначала стереть: сбой копирования не должен оставлять стёртые фото.
    let mut removed = 0;
    for (name, _) in list_own(dest)? {
        // Вместе с фото уходит и остаток его прерванной копии.
        let ours =
            parse_name(&name).is_some_and(|p| erased.contains(p.key) && !live.contains(p.key));
        if !ours {
            continue;
        }
        match remove_if_present(&dest.join(&name)) {
            Ok(true) => removed += 1,
            Ok(false) => {}
            Err(e) => {
                first_err.get_or_insert(e);
            }
        }
    }

    let copied = copy_missing(src, dest, &photos, &mut first_err);
    first_err.map_or(Ok((copied, removed)), Err)
}

/// Докопирует в `dest` все фото из `src`, ничего не удаляя, и возвращает число
/// файлов. Нет `src` или это тот же каталог — `Ok(0)`.
pub fn add_avatars(src: &Path, dest: &Path) -> io::Result<usize> {
    let Some(photos) = photos_to_copy(src, dest)? else {
        return Ok(0);
    };
    fs::create_dir_all(dest)?;
    let mut first_err = None;
    let copied = copy_missing(src, dest, &photos, &mut first_err);
    first_err.map_or(Ok(copied), Err)
}

/// Готовые файлы фото и их размеры. `None` — нет `src` или `dest` тот же каталог.
fn photos_to_copy(src: &Path, dest: &Path) -> io::Result<Option<Vec<(String, u64)>>> {
    if let (Ok(a), Ok(b)) = (fs::canonicalize(src), fs::canonicalize(dest)) {
        if a == b {
            return Ok(None);
        }
    }
    let files = match list_own(src) {
        Ok(files) => files,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    Ok(Some(
        files
            .into_iter()
            .filter(|(name, _)| parse_name(name).is_some_and(|p| !p.temporary))
            .map(|(name, meta)| (name, meta.len()))
            .collect(),
    ))
}

/// Копирует файлы, которых в `dest` нет или чей размер другой.
fn copy_missing(
    src: &Path,
    dest: &Path,
    photos: &[(String, u64)],
    first_err: &mut Option<io::Error>,
) -> usize {
    let mut copied = 0;
    for (name, len) in photos {
        let present = fs::symlink_metadata(dest.join(name))
            .is_ok_and(|m| m.file_type().is_file() && m.len() == *len);
        if present {
            continue;
        }
        match mirror_file(src, dest, name) {
            Ok(true) => copied += 1,
            Ok(false) => {}
            Err(e) => {
                first_err.get_or_insert(e);
            }
        }
    }
    copied
}
