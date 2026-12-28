//! Конвейер аватарки (55.3-02): кадр, ориентация, отказы, отсутствие метаданных.
//! Все картинки синтетические.

mod attachments_support;

use attachments_support as fx;
use image::RgbImage;
use trackly_app::services::avatar_media::{
    crop_rect, prepare_source, render_faces, source_from_stored, AvatarReject, CropParams, Faces,
    InvalidCrop, SourceImage, AVATAR_LARGE, AVATAR_MAX_BYTES, AVATAR_SMALL, AVATAR_SOURCE_SIDE,
};

/// Углы по порядку: левый верхний, правый верхний, правый нижний, левый нижний.
type Corners = [usize; 4];

/// Какой угол ФАЙЛА виден в каждом углу вертикального фото для EXIF 1-8.
const EXIF: [Corners; 8] = [
    [0, 1, 2, 3], // 1: как есть
    [1, 0, 3, 2], // 2: зеркало слева направо
    [2, 3, 0, 1], // 3: 180
    [3, 2, 1, 0], // 4: зеркало сверху вниз
    [0, 3, 2, 1], // 5: зеркало по главной диагонали
    [3, 0, 1, 2], // 6: 90 по часовой
    [2, 1, 0, 3], // 7: зеркало по побочной диагонали
    [1, 2, 3, 0], // 8: 270 по часовой
];

/// Какой угол вертикального фото виден после поворота пользователя по часовой.
const TURN: [(u16, Corners); 4] = [
    (0, [0, 1, 2, 3]),
    (90, [3, 0, 1, 2]),
    (180, [2, 3, 0, 1]),
    (270, [1, 2, 3, 0]),
];

const W: u32 = 480;
const H: u32 = 320;

fn center() -> CropParams {
    CropParams {
        cx: 0.5,
        cy: 0.5,
        size: 1.0,
        rotation: 0,
    }
}

fn decode(jpeg: &[u8]) -> RgbImage {
    assert!(jpeg.starts_with(&[0xFF, 0xD8, 0xFF]), "не JPEG");
    image::load_from_memory(jpeg).expect("decode").to_rgb8()
}

fn is_near(got: [u8; 3], want: [u8; 3]) -> bool {
    got.iter().zip(want).all(|(a, b)| a.abs_diff(b) <= 12)
}

fn has(bytes: &[u8], needle: &[u8]) -> bool {
    bytes.windows(needle.len()).any(|w| w == needle)
}

fn reject(bytes: &[u8]) -> AvatarReject {
    prepare_source(bytes, None).expect_err("файл должен быть отклонён")
}

/// Исходник стоит так, как требует EXIF.
fn assert_upright(src: &SourceImage, exif: Corners, what: &str) {
    let (w, h) = src.upright.dimensions();
    let (r, b) = (w - w / 4, h - h / 4);
    for (at, (x, y)) in [(w / 4, h / 4), (r, h / 4), (r, b), (w / 4, b)]
        .into_iter()
        .enumerate()
    {
        let (got, want) = (src.upright.get_pixel(x, y).0, fx::CORNERS[exif[at]]);
        assert!(
            is_near(got, want),
            "{what}, угол {at}: {got:?} вместо {want:?}"
        );
    }
}

/// Кружок у двух соседних углов при каждом повороте показывает цвет ожидаемого угла файла;
/// двух углов достаточно, чтобы отличить любой поворот и любое зеркало.
fn assert_corners(src: &SourceImage, exif: Corners, what: &str) {
    for (rotation, turn) in TURN {
        let (sw, sh) = src.upright.dimensions();
        let (w, h) = if rotation % 180 == 90 {
            (sh, sw)
        } else {
            (sw, sh)
        };
        let size = 0.4;
        let r = size * f64::from(w.min(h)) / 2.0;
        let (near_x, near_y) = (r / f64::from(w), r / f64::from(h));
        let spots = [(near_x, near_y), (1.0 - near_x, near_y)];
        for (at, (cx, cy)) in spots.into_iter().enumerate() {
            let crop = CropParams {
                cx,
                cy,
                size,
                rotation,
            };
            let faces = render_faces(src, &crop).expect("кадр допустим");
            let want = fx::CORNERS[exif[turn[at]]];
            for (jpeg, side) in [(&faces.large, AVATAR_LARGE), (&faces.small, AVATAR_SMALL)] {
                let got = decode(jpeg).get_pixel(side / 2, side / 2).0;
                assert!(
                    is_near(got, want),
                    "{what}, поворот {rotation}, угол {at}, копия {side}: {got:?} вместо {want:?}"
                );
            }
        }
    }
}

// [1]
#[test]
fn exif_and_user_rotation_show_expected_corner() {
    for (i, exif) in EXIF.into_iter().enumerate() {
        let o = i as u16 + 1;
        for (kind, bytes) in [
            ("JPEG", fx::corners_jpeg(W, H, o)),
            ("WebP", fx::corners_webp(W, H, fx::exif_with_gps(o))),
        ] {
            let src = prepare_source(&bytes, None).expect("файл годен");
            let want = if o >= 5 { (H, W) } else { (W, H) };
            assert_eq!(src.upright.dimensions(), want, "{kind}, EXIF {o}");
            assert_upright(&src, exif, &format!("{kind}, EXIF {o}"));
            if kind == "JPEG" {
                assert_corners(&src, exif, &format!("{kind}, EXIF {o}"));
            }
        }
    }
}

/// Клиент такой блок тоже не применяет (`takeWebpOrientation`, проба W6c).
#[test]
fn webp_exif_with_prefix_is_not_rotated() {
    let exif = [b"Exif\0\0".as_slice(), &fx::exif_with_gps(6)].concat();
    let src = prepare_source(&fx::corners_webp(W, H, exif), None).unwrap();
    assert_eq!(src.upright.dimensions(), (W, H));
    assert_upright(&src, EXIF[0], "WebP с префиксом");
}

// [2]
#[test]
fn crop_rect_matches_golden_fixture() {
    let raw = include_str!("../../../ui/scripts/fixtures/avatar-crop-golden.json");
    let root: serde_json::Value = serde_json::from_str(raw).expect("фикстура разбирается");
    let cases = root["cases"].as_array().expect("cases");
    assert!(cases.len() >= 14, "в фикстуре не меньше 14 случаев");
    let int = |v: &serde_json::Value| u32::try_from(v.as_u64().expect("целое")).unwrap();
    let mut refused = 0;
    for c in cases {
        let rotation = u16::try_from(int(&c["rotation"])).unwrap();
        let crop = CropParams {
            cx: c["cx"].as_f64().unwrap(),
            cy: c["cy"].as_f64().unwrap(),
            size: c["size"].as_f64().unwrap(),
            rotation,
        };
        let (sw, sh) = (int(&c["srcW"]), int(&c["srcH"]));
        let (w, h) = if matches!(rotation, 90 | 270) {
            (sh, sw)
        } else {
            (sw, sh)
        };
        let want = if c["valid"].as_bool().unwrap() {
            let r = &c["rect"];
            Ok((int(&r["x"]), int(&r["y"]), int(&r["side"])))
        } else {
            assert!(c.get("rect").is_none(), "{}", c["name"]);
            refused += 1;
            Err(InvalidCrop)
        };
        assert_eq!(crop_rect(w, h, &crop), want, "{}", c["name"]);
    }
    assert!(refused >= 4);
}

/// Таких чисел в JSON не бывает, но с сервера их проверка не снимается (T-55.3-07).
#[test]
fn crop_with_non_finite_numbers_is_refused() {
    let src = prepare_source(&fx::png_sized(200, 200), None).unwrap();
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, f64::MAX] {
        for crop in [
            CropParams {
                cx: bad,
                ..center()
            },
            CropParams {
                cy: bad,
                ..center()
            },
            CropParams {
                size: bad,
                ..center()
            },
        ] {
            assert_eq!(crop_rect(200, 200, &crop), Err(InvalidCrop), "{crop:?}");
            assert!(render_faces(&src, &crop).is_err(), "{crop:?}");
        }
    }
}

// [3]
#[test]
fn unusable_files_are_refused_with_reason() {
    use AvatarReject::*;

    assert_eq!(reject(b""), Empty);
    let limit = AVATAR_MAX_BYTES as usize;
    let mut big = fx::jpeg_sized(200, 200);
    big.resize(limit, 0);
    assert!(prepare_source(&big, None).is_ok(), "ровно 20 МиБ можно");
    big.push(0);
    assert_eq!(reject(&big), TooLarge);

    assert_eq!(reject(&fx::tiny_gif()), Gif);
    for other in [
        fx::tiny_pdf(),
        b"photo.jpg".to_vec(),
        fx::svg_stub(),
        fx::html_stub(),
        fx::avif_stub(),
        fx::plain_zip(),
    ] {
        assert_eq!(reject(&other), TypeNotAllowed);
    }

    assert_eq!(reject(&fx::jpeg_sized(200, 200)[..40]), Broken);
    assert_eq!(reject(b"\xFF\xD8\xFF\xE0 not a jpeg"), Broken);
    // Заголовок без данных: до размеров дело не доходит, но и памяти не нужно.
    assert_eq!(reject(&fx::png_claiming(20_000, 20_000)), Broken);

    // Размеры проверяются до пикселей: сторона, число точек, память на точки.
    for (w, h) in [(20_000, 20_000), (16_385, 100), (10_001, 10_000)] {
        assert_eq!(
            reject(&fx::png_claiming_with_data(w, h)),
            TooManyPixels,
            "{w}x{h}"
        );
    }
    assert_eq!(reject(&fx::png_claiming_with_data(10_000, 10_000)), Broken);

    assert_eq!(reject(&fx::png_sized(95, 300)), TooSmall);
    assert!(prepare_source(&fx::png_sized(96, 300), None).is_ok());
    assert_eq!(reject(&fx::jpeg_sized(16_000, 300)), TooSmall);

    let heic = if cfg!(feature = "heic") {
        HeicFailed
    } else {
        HeicUnsupported
    };
    assert_eq!(reject(&fx::heic_stub()), heic);
}

#[test]
fn reject_codes_are_stable() {
    use AvatarReject::*;
    let codes = [
        TooLarge,
        Empty,
        Gif,
        TypeNotAllowed,
        Broken,
        TooSmall,
        TooManyPixels,
        HeicUnsupported,
        HeicFailed,
    ]
    .map(AvatarReject::code);
    assert_eq!(
        codes,
        [
            "too_large",
            "empty",
            "gif",
            "type_not_allowed",
            "broken",
            "too_small",
            "too_many_pixels",
            "heic_unsupported",
            "heic_failed",
        ]
    );
}

// [4]
#[test]
fn output_sizes_and_source_is_never_enlarged() {
    // 2001 * 1600 / 3000 = 1067.2; 1001 * 1600 / 2000 = 800.8: округление, не отсечение.
    for (from, to) in [
        ((3000, 2001), (AVATAR_SOURCE_SIDE, 1067)),
        ((1001, 2000), (801, AVATAR_SOURCE_SIDE)),
        ((AVATAR_SOURCE_SIDE, 900), (AVATAR_SOURCE_SIDE, 900)),
        ((200, 150), (200, 150)),
    ] {
        let src = prepare_source(&fx::jpeg_sized(from.0, from.1), None).unwrap();
        assert_eq!(src.upright.dimensions(), to, "{from:?}");
        assert_eq!(decode(&src.jpeg).dimensions(), to, "{from:?}");
        let Faces { large, small } = render_faces(&src, &center()).unwrap();
        assert_eq!(decode(&large).dimensions(), (512, 512));
        assert_eq!(decode(&small).dimensions(), (128, 128));
    }
}

/// Правка кадра без новой загрузки (D-07): байты исходника не перекодируются.
#[test]
fn stored_source_gives_the_same_frame() {
    let src = prepare_source(&fx::corners_jpeg(W, H, 6), None).unwrap();
    let again = source_from_stored(&src.jpeg).unwrap();
    assert_eq!(again.jpeg, src.jpeg);
    assert_eq!(again.upright.dimensions(), (H, W));
    assert_upright(&again, EXIF[5], "хранимый исходник");
    assert_eq!(
        source_from_stored(b"junk").unwrap_err(),
        AvatarReject::Broken
    );
}

// [5]
#[test]
fn outputs_carry_no_metadata() {
    for bytes in [
        fx::corners_jpeg(W, H, 6),
        fx::corners_webp(W, H, fx::exif_with_gps(6)),
    ] {
        assert!(has(&bytes, fx::EXIF_CAMERA), "в образце есть метаданные");
        let src = prepare_source(&bytes, None).unwrap();
        let faces = render_faces(&src, &center()).unwrap();
        for out in [&src.jpeg, &faces.large, &faces.small] {
            assert!(!has(out, b"Exif"));
            assert!(!has(out, fx::EXIF_CAMERA));
            assert!(!has(out, &[0xFF, 0xE1]), "сегмент APP1");
        }
    }
}

// [6]
#[test]
fn transparent_becomes_white() {
    let src = prepare_source(&fx::png_transparent(200, 200), None).unwrap();
    let faces = render_faces(&src, &center()).unwrap();
    for out in [&src.jpeg, &faces.large, &faces.small] {
        assert!(decode(out).pixels().all(|p| is_near(p.0, [255, 255, 255])));
    }
}

// [7]
#[test]
fn view_with_swapped_sides_turns_exif_off() {
    let bytes = fx::corners_jpeg(W, H, 6);
    // Пользователь видел портрет, как и сервер.
    let src = prepare_source(&bytes, Some((H, W))).unwrap();
    assert_upright(&src, EXIF[5], "view совпал");
    // Пользователь видел альбом: его браузер EXIF не применил.
    let src = prepare_source(&bytes, Some((W, H))).unwrap();
    assert_eq!(src.upright.dimensions(), (W, H));
    assert_upright(&src, EXIF[0], "view переставлен");
    // EXIF 3 сторон не меняет, поэтому view о нём ничего не говорит.
    let src = prepare_source(&fx::corners_jpeg(W, H, 3), Some((H, W))).unwrap();
    assert_upright(&src, EXIF[2], "поворот 180");
}

#[test]
fn heic_failures_keep_their_reasons() {
    use trackly_app::services::attachment_media::HeicError;
    for (error, code) in [
        (HeicError::Unavailable, "heic_unsupported"),
        (HeicError::Failed, "heic_failed"),
        (HeicError::TooManyPixels, "too_many_pixels"),
    ] {
        assert_eq!(AvatarReject::from(error).code(), code);
    }
}
