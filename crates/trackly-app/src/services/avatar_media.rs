//! Конвейер аватарки (ф.55.3, D-07, D-08, D-11): байты файла и кадр превращаются
//! в три JPEG (исходник, 512 и 128 px) или в код отказа.
//!
//! Готовой картинке клиента сервер не доверяет: файл декодируется и кодируется
//! заново из пикселей, поэтому EXIF, GPS и посторонние данные в хранилище не
//! попадают. Функции синхронные, без ввода-вывода и журнала; вызывать их нужно
//! из `spawn_blocking`.
//!
//! Правила обязаны совпадать с клиентом (`packages/link-design/src/imageDecode.ts`):
//! ориентация WebP берётся так, как её читает крейт `image` (блок с префиксом
//! «Exif\0\0» не поворачивает фото), стороны после уменьшения округляются до
//! ближайшего, `too_small` считается после уменьшения.

use std::borrow::Cow;
use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::{self, FilterType};
use image::{ImageError, RgbImage};

use super::attachment_media::{
    decode_upright, flatten_white, heic_to_jpeg, sniff, HeicError, ImageHeader, MediaReject,
    ThumbError, MAX_ALLOC, MAX_DIMENSION,
};

pub const AVATAR_MAX_BYTES: u64 = 20 * 1024 * 1024;
/// Проверяется общими пределами декодера.
pub const AVATAR_MAX_SIDE: u32 = MAX_DIMENSION;
pub const AVATAR_MAX_PIXELS: u64 = 100_000_000;
/// Большая сторона хранимого исходника.
pub const AVATAR_SOURCE_SIDE: u32 = 1600;
/// Наименьшая короткая сторона исходника и наименьший диаметр кадра.
pub const AVATAR_MIN_SIDE: u32 = 96;
pub const AVATAR_LARGE: u32 = 512;
pub const AVATAR_SMALL: u32 = 128;

const JPEG_QUALITY: u8 = 88;
/// Допуск кадра на округление клиента, точки фото.
const CROP_SLACK: f64 = 1.0;

/// Кадр в долях фото, ПОВЁРНУТОГО на `rotation` (W x H).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CropParams {
    /// Центр кружка / W.
    pub cx: f64,
    /// Центр кружка / H.
    pub cy: f64,
    /// Диаметр / min(W, H).
    pub size: f64,
    /// Поворот по часовой от вертикального исходника: 0, 90, 180 или 270.
    pub rotation: u16,
}

/// Почему файл не подходит.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AvatarReject {
    TooLarge,
    Empty,
    Gif,
    TypeNotAllowed,
    Broken,
    TooSmall,
    TooManyPixels,
    HeicUnsupported,
    HeicFailed,
}

impl AvatarReject {
    /// Код для клиента; текст подбирает интерфейс.
    pub fn code(self) -> &'static str {
        match self {
            Self::TooLarge => "too_large",
            Self::Empty => "empty",
            Self::Gif => "gif",
            Self::TypeNotAllowed => "type_not_allowed",
            Self::Broken => "broken",
            Self::TooSmall => "too_small",
            Self::TooManyPixels => "too_many_pixels",
            Self::HeicUnsupported => "heic_unsupported",
            Self::HeicFailed => "heic_failed",
        }
    }
}

impl From<ThumbError> for AvatarReject {
    fn from(e: ThumbError) -> Self {
        match e {
            ThumbError::Limits(_) => Self::TooManyPixels,
            ThumbError::Io(_) | ThumbError::Decode(_) => Self::Broken,
        }
    }
}

impl From<HeicError> for AvatarReject {
    fn from(e: HeicError) -> Self {
        match e {
            HeicError::Unavailable => Self::HeicUnsupported,
            HeicError::Failed => Self::HeicFailed,
            HeicError::TooManyPixels => Self::TooManyPixels,
        }
    }
}

/// Вертикальный исходник без поворота пользователя.
#[derive(Debug)]
pub struct SourceImage {
    /// Байты для хранения.
    pub jpeg: Vec<u8>,
    pub upright: RgbImage,
}

/// Готовые квадратные копии кадра, JPEG.
#[derive(Debug)]
pub struct Faces {
    pub large: Vec<u8>,
    pub small: Vec<u8>,
}

/// Кадр не относится к этому фото; тихо он не исправляется.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidCrop;

fn encode_jpeg(img: &RgbImage) -> Result<Vec<u8>, ImageError> {
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, JPEG_QUALITY).encode_image(img)?;
    Ok(out)
}

/// Проверяет и декодирует присланный файл, уменьшает его до рабочего размера.
///
/// `view` — размеры фото, которое видел пользователь. Если EXIF переставляет
/// стороны, а у пользователя они стояли иначе (альбом против портрета), EXIF не
/// применяется: кадр выбран по увиденному.
pub fn prepare_source(bytes: &[u8], view: Option<(u32, u32)>) -> Result<SourceImage, AvatarReject> {
    if bytes.len() as u64 > AVATAR_MAX_BYTES {
        return Err(AvatarReject::TooLarge);
    }
    // Имя пустое: тип решает только содержимое (D-11).
    let kind = sniff(bytes, None, "").map_err(|e| match e {
        MediaReject::Empty => AvatarReject::Empty,
        MediaReject::TypeNotAllowed => AvatarReject::TypeNotAllowed,
    })?;
    let bytes = match kind.mime {
        "image/jpeg" | "image/png" | "image/webp" => Cow::Borrowed(bytes),
        "image/heic" => Cow::Owned(heic_to_jpeg(bytes)?),
        "image/gif" => return Err(AvatarReject::Gif),
        _ => return Err(AvatarReject::TypeNotAllowed),
    };

    let mut img = decode_upright(Cursor::new(&bytes[..]), |head| {
        let pixels = u64::from(head.width) * u64::from(head.height);
        if pixels > AVATAR_MAX_PIXELS || head.decoded_bytes > MAX_ALLOC {
            return Err(ThumbError::Limits("avatar is too large".into()));
        }
        Ok(!contradicts_view(&head, view))
    })?;

    let (w, h) = (img.width(), img.height());
    let scale = (f64::from(AVATAR_SOURCE_SIDE) / f64::from(w.max(h))).min(1.0);
    let fit = |side: u32| (f64::from(side) * scale).round() as u32;
    let (to_w, to_h) = (fit(w), fit(h));
    // После уменьшения: панорама 16000x300 даёт 1600x30 и для кадра не годится.
    if to_w.min(to_h) < AVATAR_MIN_SIDE {
        return Err(AvatarReject::TooSmall);
    }
    if (to_w, to_h) != (w, h) {
        img = img.resize_exact(to_w, to_h, FilterType::Lanczos3);
    }
    let upright = flatten_white(&img);
    let jpeg = encode_jpeg(&upright).map_err(|_| AvatarReject::Broken)?;
    Ok(SourceImage { jpeg, upright })
}

/// EXIF переставил стороны, и фото легло не так, как его видел пользователь.
fn contradicts_view(head: &ImageHeader, view: Option<(u32, u32)>) -> bool {
    view.is_some_and(|(vw, vh)| {
        head.exif_swaps_sides
            && ((head.width > head.height && vw < vh) || (head.width < head.height && vw > vh))
    })
}

/// Хранимый исходник для правки кадра: байты остаются прежними.
pub fn source_from_stored(jpeg: &[u8]) -> Result<SourceImage, AvatarReject> {
    let img = decode_upright(Cursor::new(jpeg), |_| Ok(false))?;
    Ok(SourceImage {
        jpeg: jpeg.to_vec(),
        upright: flatten_white(&img),
    })
}

/// Квадрат кадра `(x, y, side)` в точках. `w`, `h` — размеры фото уже ПОСЛЕ
/// поворота `crop.rotation`. Зеркало в клиенте — `cropRectPx`.
pub fn crop_rect(w: u32, h: u32, crop: &CropParams) -> Result<(u32, u32, u32), InvalidCrop> {
    if !matches!(crop.rotation, 0 | 90 | 180 | 270) {
        return Err(InvalidCrop);
    }
    let (fw, fh) = (f64::from(w), f64::from(h));
    let d = crop.size * fw.min(fh);
    let x = crop.cx * fw - d / 2.0;
    let y = crop.cy * fh - d / 2.0;
    let inside = [x, y, d].iter().all(|v| v.is_finite())
        && d >= f64::from(AVATAR_MIN_SIDE) - CROP_SLACK
        && x >= -CROP_SLACK
        && y >= -CROP_SLACK
        && x + d <= fw + CROP_SLACK
        && y + d <= fh + CROP_SLACK;
    if !inside {
        return Err(InvalidCrop);
    }
    let side = (d.round() as u32).min(w).min(h);
    let x = (x.max(0.0).round() as u32).min(w - side);
    let y = (y.max(0.0).round() as u32).min(h - side);
    Ok((x, y, side))
}

/// Поворачивает исходник, вырезает кадр и готовит обе копии.
pub fn render_faces(src: &SourceImage, crop: &CropParams) -> Result<Faces, InvalidCrop> {
    let (w, h) = src.upright.dimensions();
    let (w, h) = match crop.rotation {
        90 | 270 => (h, w),
        _ => (w, h),
    };
    let (x, y, side) = crop_rect(w, h, crop)?;
    let turned = match crop.rotation {
        90 => Cow::Owned(imageops::rotate90(&src.upright)),
        180 => Cow::Owned(imageops::rotate180(&src.upright)),
        270 => Cow::Owned(imageops::rotate270(&src.upright)),
        _ => Cow::Borrowed(&src.upright),
    };
    let face = imageops::crop_imm(turned.as_ref(), x, y, side, side).to_image();
    let copy = |to: u32| {
        // Запись квадрата 512 или 128 px в память отказать не может.
        encode_jpeg(&imageops::resize(&face, to, to, FilterType::Lanczos3)).map_err(|_| InvalidCrop)
    };
    Ok(Faces {
        large: copy(AVATAR_LARGE)?,
        small: copy(AVATAR_SMALL)?,
    })
}
