//! Генератор файлов значков Link (55.4 D-15) из той же геометрии, что у трея.
//!
//! Запуск из корня: `cargo run --release -p link-app --example gen_app_icons`.
//! Совпадение файлов с отрисовкой проверяет `tests/app_icons.rs`.

#[path = "../tests/common/app_icons.rs"]
mod set;

use std::error::Error;
use std::fs;
use std::path::Path;

use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{ExtendedColorType, ImageEncoder};

fn png(rgba: &[u8], size: u32) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut out = Vec::new();
    PngEncoder::new_with_quality(&mut out, CompressionType::Best, FilterType::Adaptive)
        .write_image(rgba, size, size, ExtendedColorType::Rgba8)?;
    Ok(out)
}

fn main() -> Result<(), Box<dyn Error>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("icons");
    fs::create_dir_all(root.join("app/mac"))?;
    for (name, size, rgba) in set::pngs() {
        fs::write(root.join(&name), png(&rgba, size)?)?;
    }
    for (name, frames) in set::icos() {
        let mut dir = ico::IconDir::new(ico::ResourceType::Icon);
        for (size, rgba) in frames {
            let img = ico::IconImage::from_rgba_data(size, size, rgba);
            // PNG только у 256: компилятор ресурсов и старые окна ждут BMP в малых кадрах.
            dir.add_entry(if size == 256 {
                ico::IconDirEntry::encode_as_png(&img)?
            } else {
                ico::IconDirEntry::encode_as_bmp(&img)?
            });
        }
        dir.write(fs::File::create(root.join(&name))?)?;
    }
    let mut body = Vec::new();
    for (kind, size) in set::ICNS {
        let data = png(&set::icns_tile(size), size)?;
        body.extend_from_slice(&kind);
        body.extend_from_slice(&(data.len() as u32 + 8).to_be_bytes());
        body.extend_from_slice(&data);
    }
    let mut icns = b"icns".to_vec();
    icns.extend_from_slice(&(body.len() as u32 + 8).to_be_bytes());
    icns.extend_from_slice(&body);
    fs::write(root.join("icon.icns"), icns)?;
    Ok(())
}
