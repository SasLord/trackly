//! Файлы аватарок (55.3-04): запись, стирание, уборка, зеркало резервной копии.

use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime};

use tempfile::TempDir;
use trackly_app::services::avatar_store::{mirror_avatars, valid_key, AvatarKind, AvatarStore};

const K1: &str = "0123456789abcdef0123456789abcdef";
const K2: &str = "fedcba9876543210fedcba9876543210";
const K3: &str = "33333333333333333333333333333333";
const HOUR: Duration = Duration::from_secs(3600);
const KINDS: [AvatarKind; 3] = [AvatarKind::Source, AvatarKind::Large, AvatarKind::Small];

fn store() -> (TempDir, AvatarStore) {
    let dir = TempDir::new().unwrap();
    let store = AvatarStore::new(dir.path().join("avatars"));
    store.ensure_dirs().unwrap();
    (dir, store)
}

fn put(store: &AvatarStore, key: &str) {
    store.write(key, b"source", b"large", b"small").unwrap();
}

fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    v.sort();
    v
}

fn files_of(key: &str) -> Vec<String> {
    ["l", "s", "src"]
        .iter()
        .map(|s| format!("{key}-{s}.jpg"))
        .collect()
}

/// Сдвигает время файла в прошлое.
fn age(path: &Path, by: Duration) {
    fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(SystemTime::now() - by)
        .unwrap();
}

#[test]
fn write_then_read_three_kinds_and_remove_all() {
    let (_d, s) = store();
    put(&s, K1);
    put(&s, K2);
    for (kind, bytes) in KINDS.into_iter().zip([&b"source"[..], b"large", b"small"]) {
        assert_eq!(fs::read(s.path(K1, kind).unwrap()).unwrap(), bytes);
    }
    let mut both = files_of(K1);
    both.extend(files_of(K2));
    assert_eq!(names(s.root()), both, "временных файлов не осталось");

    s.remove(K1).unwrap();
    assert_eq!(names(s.root()), files_of(K2));
    s.remove(K1).expect("повторное стирание - успех");
}

#[test]
fn bad_keys_are_rejected_everywhere() {
    let (d, s) = store();
    let k31 = &K1[..31];
    let k33 = format!("{K1}0");
    let upper = K1.to_uppercase();
    let slash = format!("{}/a", &K1[..30]);
    for bad in ["", "..", "../../etc/passwd", k31, &k33, &upper, &slash] {
        assert!(!valid_key(bad), "{bad}");
        for kind in KINDS {
            assert!(s.path(bad, kind).is_err(), "path {bad}");
        }
        assert!(s.write(bad, b"a", b"b", b"c").is_err(), "write {bad}");
        assert!(s.remove(bad).is_err(), "remove {bad}");
    }
    assert!(valid_key(K1));
    assert!(names(s.root()).is_empty());
    assert_eq!(names(d.path()), ["avatars"]);
}

#[test]
fn failed_third_file_leaves_nothing_behind() {
    // Сбой при создании третьего временного файла.
    let (_d, s) = store();
    let blocker = format!("{K1}-s.jpg.tmp");
    fs::create_dir(s.root().join(&blocker)).unwrap();
    assert!(s.write(K1, b"a", b"b", b"c").is_err());
    assert_eq!(names(s.root()), [blocker]);

    // Сбой при переименовании: первые два файла уже на месте.
    let (_d, s) = store();
    let blocker = format!("{K1}-s.jpg");
    fs::create_dir(s.root().join(&blocker)).unwrap();
    assert!(s.write(K1, b"a", b"b", b"c").is_err());
    assert_eq!(names(s.root()), [blocker]);
}

#[test]
fn write_does_not_replace_an_existing_photo() {
    let (_d, s) = store();
    put(&s, K1);
    assert!(s.write(K1, b"x", b"y", b"z").is_err());
    assert_eq!(names(s.root()), files_of(K1));
    let src = s.path(K1, AvatarKind::Source).unwrap();
    assert_eq!(fs::read(src).unwrap(), b"source");
}

#[test]
fn remove_continues_after_an_error() {
    let (_d, s) = store();
    put(&s, K1);
    // Каталог вместо исходника стереть как файл нельзя.
    let src = s.path(K1, AvatarKind::Source).unwrap();
    fs::remove_file(&src).unwrap();
    fs::create_dir(&src).unwrap();
    assert!(s.remove(K1).is_err());
    assert_eq!(names(s.root()), [format!("{K1}-src.jpg")]);
}

#[test]
fn sweep_removes_only_old_orphans() {
    const FRESH: &str = "11111111111111111111111111111111";
    let (_d, s) = store();
    for key in [K1, K2, FRESH] {
        put(&s, key);
    }
    let tmp = s.root().join(format!("{K2}-src.jpg.tmp"));
    let notes = s.root().join("notes.txt");
    let foreign_kind = s.root().join(format!("{K2}-xl.jpg"));
    let foreign_tmp = s.root().join("notes.tmp");
    for p in [&tmp, &notes, &foreign_kind, &foreign_tmp] {
        fs::write(p, b"x").unwrap();
        age(p, 2 * HOUR);
    }
    for key in [K1, K2] {
        for kind in KINDS {
            age(&s.path(key, kind).unwrap(), 2 * HOUR);
        }
    }

    let live = HashSet::from([K1.to_string()]);
    assert_eq!(
        s.sweep(&live, None, HOUR).unwrap(),
        4,
        "три файла K2 и временный"
    );

    let mut expected = files_of(K1);
    expected.extend(files_of(FRESH));
    expected.extend([
        format!("{K2}-xl.jpg"),
        "notes.tmp".to_string(),
        "notes.txt".to_string(),
    ]);
    expected.sort();
    assert_eq!(names(s.root()), expected);
}

#[cfg(unix)]
#[test]
fn sweep_and_mirror_skip_symlinks() {
    let (d, s) = store();
    let outside = d.path().join("outside.jpg");
    fs::write(&outside, b"x").unwrap();
    age(&outside, 2 * HOUR);
    let link = format!("{K1}-src.jpg");
    std::os::unix::fs::symlink(&outside, s.root().join(&link)).unwrap();

    // Нулевой порог: от удаления ссылку спасает только её тип, а не возраст.
    std::thread::sleep(Duration::from_millis(20));
    assert_eq!(s.sweep(&HashSet::new(), None, Duration::ZERO).unwrap(), 0);
    assert_eq!(names(s.root()), [link.as_str()]);

    let dest = d.path().join("backup");
    assert_eq!(
        mirror_avatars(s.root(), &dest, &keys(&[K1]), &keys(&[])).unwrap(),
        (0, 0)
    );
    assert!(names(&dest).is_empty(), "ссылка из источника не копируется");

    std::os::unix::fs::symlink(&outside, dest.join(&link)).unwrap();
    assert_eq!(
        mirror_avatars(s.root(), &dest, &keys(&[]), &keys(&[K1])).unwrap(),
        (0, 0)
    );
    assert_eq!(names(&dest), [link], "ссылка в приёмнике не удаляется");
    assert!(outside.is_file());
}

/// Удаление ждёт, пока файл отпустят (на Windows его держит антивирус). Здесь
/// отказ в доступе даёт каталог без права записи.
#[cfg(unix)]
#[test]
fn remove_waits_out_a_short_denial() {
    use std::os::unix::fs::PermissionsExt;
    let (_d, s) = store();
    put(&s, K1);
    let mode = |m| fs::set_permissions(s.root(), fs::Permissions::from_mode(m)).unwrap();
    mode(0o555);
    let result = std::thread::scope(|scope| {
        scope.spawn(|| {
            std::thread::sleep(Duration::from_millis(80));
            mode(0o755);
        });
        s.remove(K1)
    });
    result.unwrap();
    assert!(names(s.root()).is_empty());
}

fn keys(list: &[&str]) -> HashSet<String> {
    list.iter().map(|k| k.to_string()).collect()
}

#[test]
fn mirror_copies_missing_and_erases_removed_photos() {
    let (d, s) = store();
    let dest = d.path().join("backup").join("avatars");
    put(&s, K1);
    put(&s, K2);
    put(&s, K3);
    fs::write(s.root().join(format!("{K1}-l.jpg.tmp")), b"part").unwrap();
    fs::write(s.root().join("notes.txt"), b"x").unwrap();
    let live = keys(&[K1, K2]);
    let mirror = |live: &HashSet<String>, erased: &[&str]| {
        mirror_avatars(s.root(), &dest, live, &keys(erased))
    };
    assert_eq!(mirror(&live, &[]).unwrap(), (6, 0), "K3 в БД не стоит");
    assert_eq!(mirror(&live, &[]).unwrap(), (0, 0));

    fs::write(dest.join("keep.txt"), b"x").unwrap();
    // Остаток прерванной копии стёртого фото.
    fs::write(dest.join(format!("{K1}-src.jpg.tmp")), b"part").unwrap();
    fs::write(dest.join(format!("{K2}-src.jpg.tmp")), b"part").unwrap();
    fs::remove_file(dest.join(format!("{K2}-src.jpg"))).unwrap();
    s.remove(K1).unwrap();
    assert_eq!(mirror(&keys(&[K2]), &[K1]).unwrap(), (1, 4));

    let mut expected = files_of(K2);
    expected.push("keep.txt".to_string());
    expected.sort();
    assert_eq!(names(&dest), expected);
    assert_eq!(
        fs::read(dest.join(format!("{K2}-src.jpg"))).unwrap(),
        b"source"
    );
}

/// S-01: в папке копий лежат фото другой базы, эта база о них не знает.
#[test]
fn mirror_leaves_photos_of_another_database() {
    let (d, s) = store();
    let dest = d.path().join("backup");
    let other = AvatarStore::new(dest.clone());
    other.ensure_dirs().unwrap();
    put(&other, K2);
    put(&s, K1);
    let done = mirror_avatars(s.root(), &dest, &keys(&[K1]), &keys(&[K3])).unwrap();
    assert_eq!(done, (3, 0));
    let mut expected = files_of(K1);
    expected.extend(files_of(K2));
    expected.sort();
    assert_eq!(names(&dest), expected);
}

/// Вернули одну БД: каталог фото пуст, а строки на них ссылаются.
#[test]
fn mirror_keeps_the_last_copy_of_live_photos() {
    let (d, s) = store();
    let dest = d.path().join("backup");
    put(&s, K1);
    put(&s, K2);
    mirror_avatars(s.root(), &dest, &keys(&[K1, K2]), &keys(&[])).unwrap();
    s.remove(K1).unwrap();
    s.remove(K2).unwrap();

    let live = keys(&[K1]);
    // Ключ сразу в обоих наборах считается живым.
    let erased = keys(&[K1, K2]);
    assert_eq!(
        mirror_avatars(s.root(), &dest, &live, &erased).unwrap(),
        (0, 3)
    );
    assert_eq!(names(&dest), files_of(K1), "K2 стёрт и в БД не стоит");
}

#[test]
fn unreadable_or_missing_source_leaves_the_copy_alone() {
    let (d, s) = store();
    let dest = d.path().join("backup");
    put(&s, K1);
    let (none, k1) = (keys(&[]), keys(&[K1]));
    mirror_avatars(s.root(), &dest, &k1, &none).unwrap();

    // Файл на месте каталога не читается как каталог на любой ОС.
    let broken = d.path().join("broken");
    fs::write(&broken, b"x").unwrap();
    assert!(mirror_avatars(&broken, &dest, &none, &k1).is_err());
    assert_eq!(names(&dest), files_of(K1));

    let missing = d.path().join("missing");
    assert_eq!(mirror_avatars(&missing, &dest, &none, &k1).unwrap(), (0, 0));
    assert_eq!(names(&dest), files_of(K1));
    let untouched = d.path().join("untouched");
    assert_eq!(
        mirror_avatars(&missing, &untouched, &none, &k1).unwrap(),
        (0, 0)
    );
    assert!(!untouched.exists());
}

/// Копия или перенос в папку самой БД: идущая загрузка не должна пострадать.
#[test]
fn mirror_onto_itself_changes_nothing() {
    let dir = tempfile::TempDir::new().unwrap();
    let tmp = dir.path().join(format!("{}-src.jpg.tmp", "a".repeat(32)));
    std::fs::write(&tmp, b"part").unwrap();
    let same = dir.path().join(".");
    assert_eq!(
        mirror_avatars(dir.path(), &same, &keys(&[]), &keys(&[&"a".repeat(32)])).unwrap(),
        (0, 0)
    );
    assert!(tmp.is_file());
}
