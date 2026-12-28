//! Media layer for attachments: content-signature sniffing (D-08), thumbnails
//! (D-11), streaming SHA-256 and the HEIC→JPEG hook (D-10, D-24).
//!
//! Everything here is synchronous and database-free; the service wraps heavy
//! calls in `spawn_blocking`. The declared MIME / extension is never trusted:
//! the signature decides, the extension is only a hint for plain text.

// Consumed by the attachment service (plans 41.3-05..08); not wired yet.
#![allow(dead_code)]

use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Seek};
use std::path::Path;

use image::codecs::jpeg::JpegEncoder;
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageError, ImageReader, Limits, RgbImage};
use sha2::{Digest, Sha256};

/// Coarse class of an accepted file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaKind {
    Photo,
    Pdf,
    Office,
    Archive,
    Text,
    Video,
    Audio,
}

/// Result of a successful signature check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sniffed {
    pub mime: &'static str,
    pub kind: MediaKind,
    /// Can be shown inline (photos, PDF). HEIC is not viewable until converted.
    pub viewable: bool,
    pub is_heic: bool,
    /// Canonical extension for the type (hint only; never used for paths).
    pub ext_hint: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaReject {
    Empty,
    TypeNotAllowed,
}

const OLE2_MAGIC: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
const SEVENZ_MAGIC: [u8; 6] = [0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C];

fn ext_of(file_name: &str) -> String {
    file_name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default()
}

fn s(mime: &'static str, kind: MediaKind, viewable: bool, ext: &'static str) -> Sniffed {
    Sniffed {
        mime,
        kind,
        viewable,
        is_heic: false,
        ext_hint: ext,
    }
}

/// Executables and active content: rejected whatever the name says.
fn is_denied(head: &[u8]) -> bool {
    if head.starts_with(b"MZ")
        || head.starts_with(&[0x7F, b'E', b'L', b'F'])
        || head.starts_with(b"#!")
    {
        return true;
    }
    // Mach-O (thin, both endiannesses) and fat/universal.
    if matches!(
        head.get(..4),
        Some([0xFE, 0xED, 0xFA, 0xCE])
            | Some([0xFE, 0xED, 0xFA, 0xCF])
            | Some([0xCE, 0xFA, 0xED, 0xFE])
            | Some([0xCF, 0xFA, 0xED, 0xFE])
            | Some([0xCA, 0xFE, 0xBA, 0xBE])
    ) {
        return true;
    }
    // Text-ish active content (HTML / SVG / script) — look at the first 1 KiB.
    let window = &head[..head.len().min(1024)];
    let lower: Vec<u8> = window.iter().map(|b| b.to_ascii_lowercase()).collect();
    let trimmed = {
        let mut t: &[u8] = &lower;
        if t.starts_with(&[0xEF, 0xBB, 0xBF]) {
            t = &t[3..];
        }
        while let Some((first, rest)) = t.split_first() {
            if first.is_ascii_whitespace() {
                t = rest;
            } else {
                break;
            }
        }
        t
    };
    if trimmed.starts_with(b"<svg")
        || trimmed.starts_with(b"<html")
        || trimmed.starts_with(b"<!doctype html")
        || trimmed.starts_with(b"<script")
    {
        return true;
    }
    if trimmed.starts_with(b"<?xml") && lower.windows(4).any(|w| w == b"<svg") {
        return true;
    }
    false
}

/// Audio and video a webview can play (55.4 D-01); the signature decides.
/// AVI, MKV, Theora and other containers are not recognised here.
fn sniff_media(head: &[u8]) -> Option<Sniffed> {
    let video = |mime, ext| Some(s(mime, MediaKind::Video, true, ext));
    let audio = |mime, ext| Some(s(mime, MediaKind::Audio, true, ext));
    let has = |needle: &[u8]| {
        head[..head.len().min(16 * 1024)]
            .windows(needle.len())
            .any(|w| w == needle)
    };
    if head.get(4..8) == Some(b"ftyp") {
        return match ftyp_mime(head)? {
            "audio/mp4" => audio("audio/mp4", "m4a"),
            "video/quicktime" => video("video/quicktime", "mov"),
            _ => video("video/mp4", "mp4"),
        };
    }
    if infer::video::is_webm(head) {
        let sound_only = (has(b"A_OPUS") || has(b"A_VORBIS")) && !has(b"V_VP") && !has(b"V_AV1");
        return if sound_only {
            audio("audio/webm", "weba")
        } else {
            video("video/webm", "webm")
        };
    }
    if head.starts_with(b"OggS") {
        return if has(b"OpusHead") || has(b"\x01vorbis") || has(b"\x7fFLAC") || has(b"Speex   ") {
            if has(b"\x80theora") {
                None
            } else {
                audio("audio/ogg", "ogg")
            }
        } else {
            None
        };
    }
    if head.starts_with(b"fLaC") {
        return audio("audio/flac", "flac");
    }
    if infer::audio::is_wav(head) {
        return audio("audio/wav", "wav");
    }
    if is_id3(head) {
        return audio("audio/mpeg", "mp3");
    }
    // Raw stream: one sync word is only two or three bytes and matches CP1251
    // text ("ясно", "ярлык", "явка"), so the next frame must be where the first
    // one says it is.
    if starts_with_two_frames(head, adts_frame_len, 0xFC) {
        return audio("audio/aac", "aac");
    }
    if starts_with_two_frames(head, mp3_frame_len, 0x0C) {
        return audio("audio/mpeg", "mp3");
    }
    None
}

fn mime_of_brand(brand: &[u8]) -> Option<&'static str> {
    match brand {
        b"M4A " | b"M4B " => Some("audio/mp4"),
        b"qt  " => Some("video/quicktime"),
        b"isom" | b"iso2" | b"iso3" | b"iso4" | b"iso5" | b"iso6" | b"avc1" | b"dash" | b"mp41"
        | b"mp42" | b"mp4v" | b"mmp4" | b"MSNV" | b"M4V " | b"M4VH" | b"M4VP" => Some("video/mp4"),
        _ => None,
    }
}

/// Type by the `ftyp` box: the main brand, then the compatible ones. Still
/// images (HEIF, AVIF, CR3) and protected files share the box and also list
/// general brands, so any of their marks refuses the file.
fn ftyp_mime(head: &[u8]) -> Option<&'static str> {
    let main = head.get(8..12)?;
    if let Some(mime) = mime_of_brand(main) {
        return Some(mime);
    }
    let len = u32::from_be_bytes(head.get(..4)?.try_into().ok()?) as usize;
    let compatible = head.get(16..len.min(head.len())).unwrap_or(&[]);
    let foreign = |b: &[u8]| {
        matches!(
            b,
            b"mif1"
                | b"msf1"
                | b"miaf"
                | b"heic"
                | b"heix"
                | b"hevc"
                | b"hevx"
                | b"avif"
                | b"avis"
                | b"crx "
                | b"aax "
                | b"aaxc"
                | b"M4P "
        )
    };
    if foreign(main) || compatible.chunks_exact(4).any(foreign) {
        return None;
    }
    compatible.chunks_exact(4).find_map(mime_of_brand)
}

/// ID3v2 header: version 2..4 and a synchsafe size (high bits clear).
fn is_id3(head: &[u8]) -> bool {
    matches!(head, [b'I', b'D', b'3', 2..=4, rev, _, a, b, c, d, ..]
        if *rev != 0xFF && (a | b | c | d) & 0x80 == 0)
}

/// `len_of` reads a frame header; `mask` picks the bits of the third byte that
/// stay the same from frame to frame.
fn starts_with_two_frames(head: &[u8], len_of: fn(&[u8]) -> Option<usize>, mask: u8) -> bool {
    let Some(next) = len_of(head).and_then(|n| head.get(n..)) else {
        return false;
    };
    len_of(next).is_some() && next[1] == head[1] && next[2] & mask == head[2] & mask
}

/// Length of an AAC ADTS frame.
fn adts_frame_len(h: &[u8]) -> Option<usize> {
    let [0xFF, b1, b2, b3, b4, b5, ..] = *h else {
        return None;
    };
    if b1 & 0xF6 != 0xF0 || (b2 >> 2) & 0x0F > 12 {
        return None;
    }
    let len = (usize::from(b3 & 3) << 11) | (usize::from(b4) << 3) | usize::from(b5 >> 5);
    (len > 7).then_some(len)
}

/// Length of an MPEG Layer III frame (MPEG 1, 2 and 2.5).
fn mp3_frame_len(h: &[u8]) -> Option<usize> {
    const V1: [usize; 14] = [
        32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
    ];
    const V2: [usize; 14] = [8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160];
    let [0xFF, b1, b2, _, ..] = *h else {
        return None;
    };
    let version = (b1 >> 3) & 3;
    if b1 & 0xE6 != 0xE2 || version == 1 {
        return None;
    }
    // Index 0 is the free format, 15 is not allowed.
    let rate = usize::from(b2 >> 4).checked_sub(1)?;
    let base = *[44_100usize, 48_000, 32_000].get(usize::from((b2 >> 2) & 3))?;
    let (kbps, hz, samples) = match version {
        3 => (*V1.get(rate)?, base, 144),
        2 => (*V2.get(rate)?, base / 2, 72),
        _ => (*V2.get(rate)?, base / 4, 72),
    };
    Some(samples * kbps * 1000 / hz + usize::from((b2 >> 1) & 1))
}

/// Tracks of an ISO media file: `(has video, has sound)`. `None` when the
/// structure cannot be read (the caller then keeps the type of the brand).
/// Only box headers are read, so a large file costs a few seeks; `moov` may sit
/// at the very end.
fn mp4_tracks<R: Read + Seek>(src: &mut R) -> Option<(bool, bool)> {
    let end = src.seek(io::SeekFrom::End(0)).ok()?;
    let mut budget = 10_000u32;
    // Nothing after `moov` is needed: some recorders leave stray bytes there.
    let (moov, moov_end) = find_boxes(src, 0, end, b"moov", 1, &mut budget)?
        .first()
        .copied()?;
    let (mut video, mut sound) = (false, false);
    for (trak, trak_end) in find_boxes(src, moov, moov_end, b"trak", usize::MAX, &mut budget)? {
        for (mdia, mdia_end) in find_boxes(src, trak, trak_end, b"mdia", usize::MAX, &mut budget)? {
            for (hdlr, hdlr_end) in
                find_boxes(src, mdia, mdia_end, b"hdlr", usize::MAX, &mut budget)?
            {
                if hdlr_end - hdlr < 12 {
                    return None;
                }
                let mut b = [0u8; 12];
                src.seek(io::SeekFrom::Start(hdlr)).ok()?;
                src.read_exact(&mut b).ok()?;
                video |= &b[8..] == b"vide";
                sound |= &b[8..] == b"soun";
            }
        }
    }
    Some((video, sound))
}

/// Bodies `(start, end)` of the first `most` boxes `name` directly inside
/// `from..to`.
fn find_boxes<R: Read + Seek>(
    src: &mut R,
    from: u64,
    to: u64,
    name: &[u8; 4],
    most: usize,
    budget: &mut u32,
) -> Option<Vec<(u64, u64)>> {
    let mut out = Vec::new();
    let mut at = from;
    while to - at >= 8 {
        *budget = budget.checked_sub(1)?;
        let mut h = [0u8; 8];
        src.seek(io::SeekFrom::Start(at)).ok()?;
        src.read_exact(&mut h).ok()?;
        let mut header = 8;
        let size = match u32::from_be_bytes([h[0], h[1], h[2], h[3]]) {
            0 => to - at,
            1 => {
                let mut big = [0u8; 8];
                src.read_exact(&mut big).ok()?;
                header = 16;
                u64::from_be_bytes(big)
            }
            n => u64::from(n),
        };
        if size < header || size > to - at {
            return None;
        }
        if &h[4..] == name {
            out.push((at + header, at + size));
            if out.len() >= most {
                break;
            }
        }
        at += size;
    }
    Some(out)
}

/// MP4 with a general brand may hold only sound (voice recorders and phones
/// write such M4A). It is audio then, with the general size limit.
pub fn refine_mp4<R: Read + Seek>(sniffed: Sniffed, src: &mut R) -> Sniffed {
    if sniffed.mime == "video/mp4" && mp4_tracks(src) == Some((false, true)) {
        return s("audio/mp4", MediaKind::Audio, true, "m4a");
    }
    sniffed
}

/// Extensions Windows opens by running the content (scripts, HTML, shortcuts).
const ACTIVE_EXTS: [&str; 38] = [
    "exe",
    "com",
    "scr",
    "pif",
    "cpl",
    "msi",
    "msp",
    "mst",
    "dll",
    "bat",
    "cmd",
    "ps1",
    "psm1",
    "vbs",
    "vbe",
    "vb",
    "js",
    "jse",
    "mjs",
    "wsf",
    "wsh",
    "wsc",
    "sct",
    "hta",
    "htm",
    "html",
    "xhtml",
    "mht",
    "mhtml",
    "svg",
    "xml",
    "lnk",
    "url",
    "scf",
    "reg",
    "chm",
    "jar",
    "application",
];
const MEDIA_EXTS: [&str; 20] = [
    "mp4", "m4v", "mov", "qt", "3gp", "3g2", "f4v", "webm", "weba", "mp3", "mpga", "m4a", "m4b",
    "aac", "wav", "wave", "ogg", "oga", "opus", "flac",
];
const PHOTO_EXTS: [&str; 9] = [
    "jpg", "jpeg", "jpe", "jfif", "png", "gif", "webp", "heic", "heif",
];

/// The type is decided by content, so the name must not promise another one: a
/// saved `запись.hta` with MP3 inside would be run by Windows. The canonical
/// extension is appended, the original name stays readable. Office files and
/// archives keep their own extensions (PPTX is a ZIP) unless it is active.
pub fn fit_extension(name: &str, sniffed: &Sniffed) -> String {
    let ext = ext_of(name.trim_end_matches(['.', ' ']));
    let ends_clean = !name.ends_with(['.', ' ']);
    let known: &[&str] = match sniffed.kind {
        MediaKind::Video | MediaKind::Audio => &MEDIA_EXTS,
        MediaKind::Photo => &PHOTO_EXTS,
        MediaKind::Pdf => &["pdf"],
        MediaKind::Text => &["txt", "csv", "log"],
        MediaKind::Office | MediaKind::Archive => {
            if !ACTIVE_EXTS.contains(&ext.as_str()) {
                return name.to_string();
            }
            &[]
        }
    };
    if ends_clean && known.contains(&ext.as_str()) {
        return name.to_string();
    }
    let keep = 255 - 1 - sniffed.ext_hint.len();
    let stem: String = name.chars().take(keep).collect();
    format!("{stem}.{}", sniffed.ext_hint)
}

/// Classifies a file by content.
///
/// `head` is the first bytes (pass at least 32 KiB when available); `full` is
/// the complete buffer, needed only for OLE2 (DOC/XLS), whose class lives in a
/// directory entry that can sit anywhere in the file. A truncated buffer is
/// never misclassified: without `full` an OLE2 file is rejected.
pub fn sniff(head: &[u8], full: Option<&[u8]>, file_name: &str) -> Result<Sniffed, MediaReject> {
    if head.is_empty() {
        return Err(MediaReject::Empty);
    }
    if is_denied(head) {
        return Err(MediaReject::TypeNotAllowed);
    }

    if infer::image::is_jpeg(head) {
        return Ok(s("image/jpeg", MediaKind::Photo, true, "jpg"));
    }
    if infer::image::is_png(head) {
        return Ok(s("image/png", MediaKind::Photo, true, "png"));
    }
    if infer::image::is_gif(head) {
        return Ok(s("image/gif", MediaKind::Photo, true, "gif"));
    }
    if infer::image::is_webp(head) {
        // D-09: stored as is, viewable like JPEG/PNG.
        return Ok(s("image/webp", MediaKind::Photo, true, "webp"));
    }
    if infer::image::is_heif(head) {
        return Ok(Sniffed {
            mime: "image/heic",
            kind: MediaKind::Photo,
            viewable: false,
            is_heic: true,
            ext_hint: "heic",
        });
    }
    if infer::image::is_avif(head) {
        return Err(MediaReject::TypeNotAllowed);
    }
    if head.starts_with(b"%PDF-") {
        return Ok(s("application/pdf", MediaKind::Pdf, true, "pdf"));
    }
    if head.starts_with(&OLE2_MAGIC) {
        let buf = full.unwrap_or(&[]);
        if infer::doc::is_doc(buf) {
            return Ok(s("application/msword", MediaKind::Office, false, "doc"));
        }
        if infer::doc::is_xls(buf) {
            return Ok(s(
                "application/vnd.ms-excel",
                MediaKind::Office,
                false,
                "xls",
            ));
        }
        return Err(MediaReject::TypeNotAllowed);
    }
    if infer::doc::is_docx(head) {
        return Ok(s(
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            MediaKind::Office,
            false,
            "docx",
        ));
    }
    if infer::doc::is_xlsx(head) {
        return Ok(s(
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            MediaKind::Office,
            false,
            "xlsx",
        ));
    }
    if infer::odf::is_odt(head) {
        return Ok(s(
            "application/vnd.oasis.opendocument.text",
            MediaKind::Office,
            false,
            "odt",
        ));
    }
    if infer::odf::is_ods(head) {
        return Ok(s(
            "application/vnd.oasis.opendocument.spreadsheet",
            MediaKind::Office,
            false,
            "ods",
        ));
    }
    if head.starts_with(&SEVENZ_MAGIC) {
        return Ok(s(
            "application/x-7z-compressed",
            MediaKind::Archive,
            false,
            "7z",
        ));
    }
    if infer::archive::is_zip(head) {
        return Ok(s("application/zip", MediaKind::Archive, false, "zip"));
    }

    if let Some(m) = sniff_media(head) {
        return Ok(m);
    }

    // Text last: only by whitelisted extension and only if it looks like text.
    let ext = ext_of(file_name);
    if matches!(ext.as_str(), "txt" | "csv" | "log") {
        let probe = &head[..head.len().min(8 * 1024)];
        if !probe.contains(&0) {
            return Ok(s("text/plain", MediaKind::Text, false, "txt"));
        }
    }
    Err(MediaReject::TypeNotAllowed)
}

// ---------------------------------------------------------------- hashing

/// Lowercase hex of a hash computed while the body was received.
pub fn finish_sha256(hasher: Sha256) -> String {
    hex(&hasher.finalize())
}

/// Lowercase hex SHA-256 of a file, streamed in 8 KiB chunks.
pub fn sha256_file(path: &Path) -> io::Result<String> {
    let mut f = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 8 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex(&hasher.finalize()))
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(out, "{b:02x}");
    }
    out
}

// -------------------------------------------------------------- thumbnails

pub const THUMB_MAX_W: u32 = 272;
pub const THUMB_MAX_H: u32 = 192;
const THUMB_QUALITY: u8 = 80;
pub(crate) const MAX_DIMENSION: u32 = 16_384;
pub(crate) const MAX_ALLOC: u64 = 512 * 1024 * 1024;

#[derive(Debug)]
pub enum ThumbError {
    Io(io::Error),
    Decode(String),
    /// Declared size is over the decoding limits.
    Limits(String),
}

impl std::fmt::Display for ThumbError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ThumbError::Io(e) => write!(f, "io: {e}"),
            ThumbError::Decode(e) | ThumbError::Limits(e) => write!(f, "decode: {e}"),
        }
    }
}

impl std::error::Error for ThumbError {}

impl From<io::Error> for ThumbError {
    fn from(e: io::Error) -> Self {
        ThumbError::Io(e)
    }
}

fn decode_err(e: ImageError) -> ThumbError {
    match e {
        ImageError::Limits(_) => ThumbError::Limits(e.to_string()),
        _ => ThumbError::Decode(e.to_string()),
    }
}

fn limits() -> Limits {
    let mut l = Limits::default();
    l.max_image_width = Some(MAX_DIMENSION);
    l.max_image_height = Some(MAX_DIMENSION);
    l.max_alloc = Some(MAX_ALLOC);
    l
}

/// What is known about an image before any pixel is decoded.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ImageHeader {
    /// Size after the EXIF orientation is applied.
    pub width: u32,
    pub height: u32,
    /// The EXIF orientation swaps width and height.
    pub exif_swaps_sides: bool,
    /// Size of the decoded pixel buffer.
    pub decoded_bytes: u64,
}

/// Decodes an image with the limits installed first. `use_exif` sees the
/// header and either refuses the image or says whether to apply the EXIF
/// orientation; pixels are decoded only after it returns.
pub(crate) fn decode_upright<R, F>(src: R, use_exif: F) -> Result<DynamicImage, ThumbError>
where
    R: BufRead + Seek,
    F: FnOnce(ImageHeader) -> Result<bool, ThumbError>,
{
    let mut decoder = ImageReader::new(src)
        .with_guessed_format()?
        .into_decoder()
        .map_err(decode_err)?;
    decoder.set_limits(limits()).map_err(decode_err)?;
    let orientation = decoder.orientation().map_err(decode_err)?;
    let exif_swaps_sides = matches!(
        orientation,
        Orientation::Rotate90
            | Orientation::Rotate270
            | Orientation::Rotate90FlipH
            | Orientation::Rotate270FlipH
    );
    let (w, h) = decoder.dimensions();
    let (width, height) = if exif_swaps_sides { (h, w) } else { (w, h) };
    let apply = use_exif(ImageHeader {
        width,
        height,
        exif_swaps_sides,
        decoded_bytes: decoder.total_bytes(),
    })?;
    let mut img = DynamicImage::from_decoder(decoder).map_err(decode_err)?;
    if apply {
        img.apply_orientation(orientation);
    }
    Ok(img)
}

/// Flattens alpha onto white.
pub(crate) fn flatten_white(img: &DynamicImage) -> RgbImage {
    let rgba = img.to_rgba8();
    let mut rgb = RgbImage::new(rgba.width(), rgba.height());
    for (out, px) in rgb.pixels_mut().zip(rgba.pixels()) {
        let a = u32::from(px[3]);
        for c in 0..3 {
            let v = (u32::from(px[c]) * a + 255 * (255 - a) + 127) / 255;
            out[c] = v as u8;
        }
    }
    rgb
}

/// Builds a JPEG thumbnail (<= 272x192, EXIF orientation applied, alpha
/// flattened on white, q80). Limits are installed before any pixel decoding;
/// failure leaves no output file. GIF contributes its first frame only.
pub fn make_thumbnail(src: &Path, dest: &Path) -> Result<(), ThumbError> {
    let mut img = decode_upright(BufReader::new(File::open(src)?), |_| Ok(true))?;
    if img.width() > THUMB_MAX_W || img.height() > THUMB_MAX_H {
        img = img.thumbnail(THUMB_MAX_W, THUMB_MAX_H);
    }

    let rgb = flatten_white(&img);
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, THUMB_QUALITY)
        .encode_image(&rgb)
        .map_err(decode_err)?;

    let mut tmp = dest.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = std::path::PathBuf::from(tmp);
    if let Err(e) = std::fs::write(&tmp, &out).and_then(|()| std::fs::rename(&tmp, dest)) {
        let _ = std::fs::remove_file(&tmp);
        return Err(ThumbError::Io(e));
    }
    Ok(())
}

// -------------------------------------------------------------------- HEIC

/// For attachments every variant maps to the upstream code `heic_failed` (D-24); the
/// «сохраните как JPEG» text is UI-side copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeicError {
    /// Built without the `heic` feature.
    Unavailable,
    /// libheif could not decode the image.
    Failed,
    /// More pixels than the server decodes.
    TooManyPixels,
}

/// Checked on the header, before any pixel is decoded.
#[cfg(any(feature = "heic", test))]
fn check_heic_size(w: u32, h: u32) -> Result<(), HeicError> {
    const MAX_PIXELS: u64 = 100_000_000;
    if w == 0 || h == 0 {
        return Err(HeicError::Failed);
    }
    if u64::from(w) * u64::from(h) > MAX_PIXELS {
        return Err(HeicError::TooManyPixels);
    }
    Ok(())
}

#[cfg(not(feature = "heic"))]
pub fn heic_to_jpeg(_bytes: &[u8]) -> Result<Vec<u8>, HeicError> {
    Err(HeicError::Unavailable)
}

/// HEIC → JPEG q90 via libheif. libheif applies irot/imir itself, so no EXIF
/// is carried over. Final verification on Windows happens in plan 41.3-06.
#[cfg(feature = "heic")]
pub fn heic_to_jpeg(bytes: &[u8]) -> Result<Vec<u8>, HeicError> {
    use image::ExtendedColorType;
    use libheif_rs::{ColorSpace, HeifContext, LibHeif, RgbChroma};

    let ctx = HeifContext::read_from_bytes(bytes).map_err(|_| HeicError::Failed)?;
    let handle = ctx.primary_image_handle().map_err(|_| HeicError::Failed)?;
    let (w, h) = (handle.width(), handle.height());
    check_heic_size(w, h)?;
    let lib = LibHeif::new();
    let img = lib
        .decode(&handle, ColorSpace::Rgb(RgbChroma::Rgb), None)
        .map_err(|_| HeicError::Failed)?;
    let planes = img.planes();
    let inter = planes.interleaved.ok_or(HeicError::Failed)?;
    let mut rgb = Vec::with_capacity(w as usize * h as usize * 3);
    for y in 0..h as usize {
        let start = y * inter.stride;
        let row = inter
            .data
            .get(start..start + w as usize * 3)
            .ok_or(HeicError::Failed)?;
        rgb.extend_from_slice(row);
    }
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, 90)
        .encode(&rgb, w, h, ExtendedColorType::Rgb8)
        .map_err(|_| HeicError::Failed)?;
    Ok(out)
}

/// Shared byte generators (also used by integration tests).
#[cfg(test)]
#[path = "../../tests/attachments_support/mod.rs"]
mod fx;

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::fx;
    use super::*;

    fn kind(b: &[u8], name: &str) -> Result<Sniffed, MediaReject> {
        sniff(b, Some(b), name)
    }

    #[test]
    fn heic_size_has_its_own_reason() {
        assert_eq!(check_heic_size(10_000, 10_000), Ok(()));
        assert_eq!(
            check_heic_size(10_001, 10_000),
            Err(HeicError::TooManyPixels)
        );
        assert_eq!(check_heic_size(0, 10), Err(HeicError::Failed));
    }

    #[test]
    fn photos_are_viewable() {
        for (b, mime) in [
            (fx::tiny_jpeg(), "image/jpeg"),
            (fx::tiny_png(), "image/png"),
            (fx::tiny_gif(), "image/gif"),
            (fx::tiny_webp(), "image/webp"),
        ] {
            let r = kind(&b, "x.bin").unwrap();
            assert_eq!(r.mime, mime);
            assert_eq!(r.kind, MediaKind::Photo);
            assert!(r.viewable);
            assert!(!r.is_heic);
        }
    }

    #[test]
    fn webp_kept_as_is_and_viewable() {
        let r = kind(&fx::tiny_webp(), "photo.webp").unwrap();
        assert!(r.viewable && !r.is_heic);
        assert_eq!(r.ext_hint, "webp");
    }

    #[test]
    fn pdf_viewable_office_and_archives_not() {
        let r = kind(&fx::tiny_pdf(), "a.pdf").unwrap();
        assert_eq!((r.mime, r.viewable), ("application/pdf", true));
        for (b, ext) in [
            (fx::docx(), "docx"),
            (fx::xlsx(), "xlsx"),
            (fx::odt(), "odt"),
            (fx::ods(), "ods"),
        ] {
            let r = kind(&b, "f.dat").unwrap();
            assert_eq!(r.ext_hint, ext, "{ext}");
            assert_eq!(r.kind, MediaKind::Office);
            assert!(!r.viewable);
        }
        assert_eq!(
            kind(&fx::plain_zip(), "a.zip").unwrap().mime,
            "application/zip"
        );
        assert_eq!(
            kind(&fx::sevenz_header(), "a.7z").unwrap().mime,
            "application/x-7z-compressed"
        );
    }

    #[test]
    fn ole2_needs_full_buffer_and_truncated_is_not_doc() {
        let doc = fx::ole2_doc_minimal();
        assert_eq!(sniff(&doc, Some(&doc), "a.doc").unwrap().ext_hint, "doc");
        let xls = fx::ole2_minimal(false);
        assert_eq!(sniff(&xls, Some(&xls), "a.xls").unwrap().ext_hint, "xls");
        // Head only / truncated buffer: never classified as doc.
        assert_eq!(
            sniff(&doc[..512], None, "a.doc"),
            Err(MediaReject::TypeNotAllowed)
        );
        assert_eq!(
            sniff(&doc[..512], Some(&doc[..512]), "a.doc"),
            Err(MediaReject::TypeNotAllowed)
        );
    }

    #[test]
    fn text_by_extension_only() {
        let cp1251 = [0xCF, 0xF0, 0xE8, 0xE2, 0xE5, 0xF2, b'\n']; // not UTF-8
        assert_eq!(kind(&cp1251, "n.txt").unwrap().mime, "text/plain");
        assert_eq!(kind(b"a;b;c\n1;2;3\n", "t.csv").unwrap().mime, "text/plain");
        assert_eq!(kind(b"line\n", "x.log").unwrap().mime, "text/plain");
        for name in ["a.bat", "a.ps1", "a.js", "a.html", "a.svg", "noext"] {
            assert_eq!(
                kind(b"echo hi\n", name),
                Err(MediaReject::TypeNotAllowed),
                "{name}"
            );
        }
        assert_eq!(kind(b"ab\0cd", "n.txt"), Err(MediaReject::TypeNotAllowed));
    }

    #[test]
    fn extension_lies_signature_wins() {
        for b in [
            fx::pe_stub(),
            fx::elf_stub(),
            fx::macho_stub(),
            fx::script_stub(),
            fx::svg_stub(),
            fx::html_stub(),
        ] {
            for name in ["x.pdf", "x.txt", "x.jpg"] {
                assert_eq!(kind(&b, name), Err(MediaReject::TypeNotAllowed), "{name}");
            }
        }
        assert_eq!(
            kind(b"  <HTML>hi", "a.txt"),
            Err(MediaReject::TypeNotAllowed)
        );
        assert_eq!(
            kind(b"<?xml version=\"1.0\"?><svg/>", "a.txt"),
            Err(MediaReject::TypeNotAllowed)
        );
        let r = kind(&fx::tiny_png(), "a.pdf").unwrap();
        assert_eq!(r.mime, "image/png");
    }

    #[test]
    fn heic_flagged_avif_rejected_empty() {
        let r = kind(&fx::heic_stub(), "IMG.HEIC").unwrap();
        assert!(r.is_heic && !r.viewable);
        assert_eq!(
            kind(&fx::avif_stub(), "a.avif"),
            Err(MediaReject::TypeNotAllowed)
        );
        assert_eq!(kind(b"", "a.txt"), Err(MediaReject::Empty));
    }

    fn tmp() -> tempfile::TempDir {
        tempfile::TempDir::new().unwrap()
    }

    fn thumb_of(
        bytes: &[u8],
    ) -> (
        tempfile::TempDir,
        std::path::PathBuf,
        Result<(), ThumbError>,
    ) {
        let d = tmp();
        let src = d.path().join("src.bin");
        std::fs::write(&src, bytes).unwrap();
        let dest = d.path().join("out.jpg");
        let r = make_thumbnail(&src, &dest);
        (d, dest, r)
    }

    #[test]
    fn thumb_fits_and_keeps_aspect() {
        let (_d, dest, r) = thumb_of(&fx::png_sized(1000, 500));
        r.unwrap();
        let img = image::open(&dest).unwrap();
        assert!(img.width() <= THUMB_MAX_W && img.height() <= THUMB_MAX_H);
        assert_eq!(img.width(), 272);
        assert!((img.height() as i32 - 136).abs() <= 1);
    }

    #[test]
    fn thumb_applies_exif_orientation() {
        let (_d, dest, r) = thumb_of(&fx::jpeg_with_orientation(600, 300, 6));
        r.unwrap();
        let img = image::open(&dest).unwrap();
        assert!(
            img.height() > img.width(),
            "{}x{}",
            img.width(),
            img.height()
        );
        assert!(img.height() <= THUMB_MAX_H);
    }

    #[test]
    fn thumb_bomb_is_error_without_output() {
        let (_d, dest, r) = thumb_of(&fx::png_claiming(20_000, 20_000));
        assert!(r.is_err());
        assert!(!dest.exists());
    }

    #[test]
    fn thumb_garbage_is_error_not_panic() {
        let (_d, dest, r) = thumb_of(b"definitely not an image");
        assert!(r.is_err());
        assert!(!dest.exists());
    }

    #[test]
    fn thumb_flattens_alpha_on_white() {
        let (_d, dest, r) = thumb_of(&fx::png_transparent(16, 16));
        r.unwrap();
        let img = image::open(&dest).unwrap().to_rgb8();
        let p = img.get_pixel(8, 8);
        assert!(p.0.iter().all(|&c| c > 240), "{p:?}");
    }

    #[test]
    fn sha256_known_value_streaming() {
        let d = tmp();
        let p = d.path().join("f");
        std::fs::write(&p, b"abc").unwrap();
        assert_eq!(
            sha256_file(&p).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let big = vec![b'a'; 100_000];
        std::fs::write(&p, &big).unwrap();
        let direct = hex(&Sha256::digest(&big));
        assert_eq!(sha256_file(&p).unwrap(), direct);
    }

    #[cfg(not(feature = "heic"))]
    #[test]
    fn heic_unavailable_without_feature() {
        assert_eq!(heic_to_jpeg(b"...").unwrap_err(), HeicError::Unavailable);
    }

    #[test]
    fn media_signatures() {
        let ftyp = |brand: &[u8; 4]| [b"\x00\x00\x00\x18ftyp".as_slice(), brand, &[0; 16]].concat();
        let ebml = |doc: &[u8], codec: &[u8]| {
            let mut v = [b"\x1a\x45\xdf\xa3".as_slice(), doc, codec].concat();
            v.resize(400, 0);
            v
        };
        let webm = b"\x42\x82\x84webm".as_slice();
        let ogg = |codec: &[u8]| [b"OggS".as_slice(), &[0; 24], codec, &[0; 16]].concat();
        let wav = b"RIFF\x00\x00\x00\x00WAVEfmt ".to_vec();
        for (bytes, mime) in [
            (ftyp(b"isom"), "video/mp4"),
            (ftyp(b"M4V "), "video/mp4"),
            (ftyp(b"qt  "), "video/quicktime"),
            (ftyp(b"M4A "), "audio/mp4"),
            (ebml(webm, b"V_VP9 A_OPUS"), "video/webm"),
            (ebml(webm, b"A_OPUS"), "audio/webm"),
            (ogg(b"OpusHead"), "audio/ogg"),
            (ogg(b"\x01vorbis"), "audio/ogg"),
            (b"fLaC\x00\x00".to_vec(), "audio/flac"),
            (wav, "audio/wav"),
            (b"ID3\x04\x00\x00\x00\x00\x02\x01".to_vec(), "audio/mpeg"),
            (mp3_frames(3), "audio/mpeg"),
            (adts_frames(3), "audio/aac"),
        ] {
            let got = sniff(&bytes, None, "x.txt").expect(mime);
            assert_eq!(got.mime, mime);
            assert!(got.viewable);
        }
        for (what, bytes) in [
            ("avi", b"RIFF\x00\x00\x00\x00AVI LIST\x00".to_vec()),
            ("mkv", ebml(b"\x42\x82\x88matroska", b"V_MPEG4")),
            ("theora", ogg(b"\x80theora \x01vorbis")),
            (
                "wmv",
                vec![0x30, 0x26, 0xB2, 0x75, 0x8E, 0x66, 0xCF, 0x11, 0xA6, 0xD9],
            ),
            ("unknown brand", ftyp(b"zzzz")),
        ] {
            assert!(sniff(&bytes, None, "x.mp4").is_err(), "{what}");
        }
        // UTF-16 text is not an MPEG frame.
        assert!(sniff(&[0xFF, 0xFE, 0x41, 0x00], None, "a.mp3").is_err());
    }

    /// MPEG 1 Layer III, 128 kbit/s, 44.1 kHz: 417 bytes per frame.
    fn mp3_frames(n: usize) -> Vec<u8> {
        let mut f = [0u8; 417];
        f[..4].copy_from_slice(&[0xFF, 0xFB, 0x90, 0x00]);
        f.repeat(n)
    }

    /// ADTS, 100 bytes per frame.
    fn adts_frames(n: usize) -> Vec<u8> {
        let mut f = [0u8; 100];
        f[..7].copy_from_slice(&[0xFF, 0xF1, 0x50, 0x80, 0x0C, 0x80, 0x00]);
        f.repeat(n)
    }

    #[test]
    fn mpeg_frame_lengths() {
        assert_eq!(mp3_frame_len(&[0xFF, 0xFB, 0x90, 0x00]), Some(417));
        // Padding bit adds one byte; MPEG 2 at 22.05 kHz, 64 kbit/s.
        assert_eq!(mp3_frame_len(&[0xFF, 0xFB, 0x92, 0x00]), Some(418));
        assert_eq!(mp3_frame_len(&[0xFF, 0xF3, 0x80, 0x00]), Some(208));
        assert_eq!(mp3_frame_len(&[0xFF, 0xFB, 0x00, 0x00]), None);
        assert_eq!(adts_frame_len(&adts_frames(1)), Some(100));
    }

    #[test]
    fn cp1251_text_is_not_audio() {
        // "ясно", "ярлык", "явка" and a line that starts with "ID3".
        for start in [
            [0xFF, 0xF1, 0xED, 0xEE],
            [0xFF, 0xF0, 0xEB, 0xFB],
            [0xFF, 0xE2, 0xEA, 0xE0],
            *b"ID3 ",
        ] {
            let mut text = start.to_vec();
            text.extend(b" 12.05 \xef\xf0\xe8\xed\xff\xf2\xee;\r\n".repeat(900));
            for name in ["a.txt", "a.csv", "a.log"] {
                assert_eq!(sniff(&text, None, name).unwrap().mime, "text/plain");
            }
            assert!(sniff(&text, None, "a.mp3").is_err());
        }
    }

    #[test]
    fn compatible_brands_decide_when_the_main_one_is_unknown() {
        let ftyp = |main: &[u8; 4], compat: &[u8]| {
            let len = (16 + compat.len()) as u32;
            let mut v = len.to_be_bytes().to_vec();
            v.extend_from_slice(b"ftyp");
            v.extend_from_slice(main);
            v.extend_from_slice(&[0; 4]);
            v.extend_from_slice(compat);
            // Outside the box: must not be read as a brand.
            v.extend_from_slice(b"isom");
            v
        };
        let mime = |v: &[u8]| sniff(v, None, "x").map(|s| s.mime);
        assert_eq!(mime(&ftyp(b"3gp5", b"3gp5isom")), Ok("video/mp4"));
        assert_eq!(mime(&ftyp(b"XAVC", b"XAVCmp42")), Ok("video/mp4"));
        assert!(mime(&ftyp(b"zzzz", b"zzzz")).is_err());
        assert!(mime(&ftyp(b"crx ", b"crx isom")).is_err());
        assert!(mime(&ftyp(b"zzzz", b"mif1isom")).is_err());
    }

    fn bx(name: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut v = ((body.len() + 8) as u32).to_be_bytes().to_vec();
        v.extend_from_slice(name);
        v.extend_from_slice(body);
        v
    }

    fn mp4_with(tracks: &[&[u8; 4]]) -> Vec<u8> {
        let traks: Vec<u8> = tracks
            .iter()
            .flat_map(|h| {
                let hdlr = bx(b"hdlr", &[&[0u8; 8][..], *h, &[0; 13]].concat());
                bx(b"trak", &bx(b"mdia", &hdlr))
            })
            .collect();
        [
            bx(b"ftyp", b"mp42\0\0\0\0mp42isom"),
            bx(b"mdat", &[7; 50_000]),
            bx(b"moov", &traks),
        ]
        .concat()
    }

    #[test]
    fn mp4_without_a_picture_is_audio() {
        let refine = |v: &[u8]| {
            let s = sniff(&v[..v.len().min(32 * 1024)], None, "x").unwrap();
            refine_mp4(s, &mut io::Cursor::new(v)).mime
        };
        assert_eq!(refine(&mp4_with(&[b"soun"])), "audio/mp4");
        assert_eq!(refine(&mp4_with(&[b"soun", b"vide"])), "video/mp4");
        assert_eq!(refine(&mp4_with(&[])), "video/mp4");
        // Stray bytes after `moov` do not matter.
        let tail = [mp4_with(&[b"soun"]), vec![0xFF; 11]].concat();
        assert_eq!(refine(&tail), "audio/mp4");
        // Cut or damaged: stays video.
        let whole = mp4_with(&[b"soun"]);
        assert_eq!(refine(&whole[..whole.len() - 5]), "video/mp4");
        let mut wild = bx(b"ftyp", b"mp42\0\0\0\0");
        wild.extend_from_slice(&[0, 0, 0, 1, b'm', b'o', b'o', b'v']);
        wild.extend_from_slice(&[0xFF; 8]);
        assert_eq!(refine(&wild), "video/mp4");
        assert_eq!(refine(&bx(b"ftyp", b"isom\0\0\0\0")), "video/mp4");
    }

    #[test]
    fn active_extension_never_survives() {
        let mp3 = sniff(&mp3_frames(3), None, "x").unwrap();
        for ext in ["hta", "bat", "js", "HTA", "hta.", "hta ", "png"] {
            let name = format!("запись.{ext}");
            assert_eq!(fit_extension(&name, &mp3), format!("{name}.mp3"));
        }
        for name in ["песня.mp3", "песня.M4A", "видео.mov"] {
            assert_eq!(fit_extension(name, &mp3), name);
        }
        assert_eq!(fit_extension("запись", &mp3), "запись.mp3");
        assert_eq!(fit_extension(&"я".repeat(255), &mp3).chars().count(), 255);

        let zip = s("application/zip", MediaKind::Archive, false, "zip");
        assert_eq!(fit_extension("доклад.pptx", &zip), "доклад.pptx");
        assert_eq!(fit_extension("доклад.hta", &zip), "доклад.hta.zip");
        let pdf = s("application/pdf", MediaKind::Pdf, true, "pdf");
        assert_eq!(fit_extension("акт.js", &pdf), "акт.js.pdf");
        let jpg = s("image/jpeg", MediaKind::Photo, true, "jpg");
        assert_eq!(fit_extension("фото.jpeg", &jpg), "фото.jpeg");
    }
}
