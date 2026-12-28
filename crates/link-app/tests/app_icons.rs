//! Файлы значков совпадают с отрисовкой (55.4 D-15). Если тест красный после правки знака:
//! `cargo run --release -p link-app --example gen_app_icons`.

#[path = "common/app_icons.rs"]
mod set;

use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("icons")
}

/// Прозрачные пиксели сравниваются только по альфе: BMP и PNG вправе хранить под ними что угодно.
fn assert_same(name: &str, got: &[u8], want: &[u8]) {
    assert_eq!(got.len(), want.len(), "{name}: размер");
    let diff = got
        .chunks_exact(4)
        .zip(want.chunks_exact(4))
        .filter(|(g, w)| g[3] != w[3] || (w[3] != 0 && g != w))
        .count();
    assert_eq!(diff, 0, "{name}: отличается пикселей {diff}");
}

#[test]
fn png_files_match_the_renderer() {
    for (name, size, want) in set::pngs() {
        let img = image::open(root().join(&name))
            .unwrap_or_else(|e| panic!("{name}: {e}"))
            .to_rgba8();
        assert_eq!((img.width(), img.height()), (size, size), "{name}");
        assert_same(&name, img.as_raw(), &want);
    }
}

#[test]
fn ico_files_match_the_renderer() {
    for (name, frames) in set::icos() {
        let f = std::fs::File::open(root().join(&name)).unwrap_or_else(|e| panic!("{name}: {e}"));
        let dir = ico::IconDir::read(f).unwrap();
        assert_eq!(dir.entries().len(), frames.len(), "{name}");
        for (entry, (size, want)) in dir.entries().iter().zip(frames) {
            let img = entry.decode().unwrap();
            assert_eq!(img.width(), size, "{name}");
            assert_same(&format!("{name} {size}"), img.rgba_data(), &want);
        }
    }
}

#[test]
fn icns_holds_every_size() {
    let b = std::fs::read(root().join("icon.icns")).unwrap();
    let be = |i: usize| u32::from_be_bytes(b[i..i + 4].try_into().unwrap()) as usize;
    assert_eq!(&b[..4], b"icns");
    assert_eq!(be(4), b.len());
    let mut at = 8;
    for (kind, size) in set::ICNS {
        assert_eq!(&b[at..at + 4], &kind);
        let len = be(at + 4);
        let img = image::load_from_memory(&b[at + 8..at + len]).unwrap();
        assert_eq!(img.width(), size);
        // Большие кадры сверяются размером: рисует их тот же код, что 32 и 128.
        if size <= 128 {
            assert_same("icon.icns", img.to_rgba8().as_raw(), &set::icns_tile(size));
        }
        at += len;
    }
    assert_eq!(at, b.len());
}

/// Прежняя картинка (не из отрисовки) в каталоге не осталась.
#[test]
fn no_icon_files_outside_the_set() {
    let mut known: Vec<String> = set::pngs().into_iter().map(|p| p.0).collect();
    known.extend(set::icos().into_iter().map(|i| i.0));
    known.extend(["icon.icns", "masks/README.md"].map(String::from));
    let mut stack = vec![root()];
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            let rel = p.strip_prefix(root()).unwrap().to_string_lossy();
            let rel = rel.replace('\\', "/");
            assert!(
                rel == ".DS_Store" || known.contains(&rel),
                "{rel}: файла нет в наборе"
            );
        }
    }
}
