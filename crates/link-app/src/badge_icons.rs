//! Рендер значков трея и overlay-точки панели задач (ALR-02, LNK-12).
//!
//! Чистые функции: форма знака 1..=3 (как в `LinkMark.svelte`, сетка 24x24), цвет и
//! состояние дают RGBA-буфер. Геометрия рисуется процедурно со сглаживанием 4x4.

/// Серый значок: «нет связи», «требуется вход», «сертификат изменился».
pub const GRAY: [u8; 3] = [0x8A, 0x8F, 0x99];

/// Состояние значка.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeState {
    /// Обычный знак.
    Normal,
    /// Знак и точка непрочитанного указанного цвета.
    Dot([u8; 3]),
    /// Серый знак без точки.
    Gray,
}

/// Цвета направления A|B|V: (знак на тёмной панели, точка трея). Прочее -> A.
pub fn direction_colors(direction: char) -> ([u8; 3], [u8; 3]) {
    match direction {
        'B' => ([0xE5, 0x84, 0x57], [0xD9, 0x65, 0x2F]),
        'V' => ([0xE2, 0x68, 0x9F], [0xD9, 0x3B, 0x78]),
        _ => ([0x34, 0xB3, 0xA6], [0x0B, 0x7A, 0x72]),
    }
}

const SS: u32 = 4;

type P = (f32, f32);

fn dist_seg(p: P, a: P, b: P) -> f32 {
    let (abx, aby) = (b.0 - a.0, b.1 - a.1);
    let len2 = abx * abx + aby * aby;
    let t = if len2 == 0.0 {
        0.0
    } else {
        (((p.0 - a.0) * abx + (p.1 - a.1) * aby) / len2).clamp(0.0, 1.0)
    };
    let (cx, cy) = (a.0 + t * abx, a.1 + t * aby);
    ((p.0 - cx).powi(2) + (p.1 - cy).powi(2)).sqrt()
}

fn near_polyline(p: P, pts: &[P], r: f32) -> bool {
    pts.windows(2).any(|w| dist_seg(p, w[0], w[1]) <= r)
}

fn in_rrect(p: P, x0: f32, y0: f32, x1: f32, y1: f32, r: f32) -> bool {
    if p.0 < x0 || p.0 > x1 || p.1 < y0 || p.1 > y1 {
        return false;
    }
    let cx = p.0.clamp(x0 + r, x1 - r);
    let cy = p.1.clamp(y0 + r, y1 - r);
    (p.0 - cx).powi(2) + (p.1 - cy).powi(2) <= r * r
}

fn in_tri(p: P, a: P, b: P, c: P) -> bool {
    let s = |u: P, v: P, w: P| (u.0 - w.0) * (v.1 - w.1) - (v.0 - w.0) * (u.1 - w.1);
    let (d1, d2, d3) = (s(p, a, b), s(p, b, c), s(p, c, a));
    !((d1 < 0.0 || d2 < 0.0 || d3 < 0.0) && (d1 > 0.0 || d2 > 0.0 || d3 > 0.0))
}

/// Дуга окружности как ломаная.
fn arc(cx: f32, cy: f32, r: f32, from_deg: f32, to_deg: f32) -> Vec<P> {
    let n = 16;
    (0..=n)
        .map(|i| {
            let a = (from_deg + (to_deg - from_deg) * i as f32 / n as f32).to_radians();
            (cx + r * a.cos(), cy + r * a.sin())
        })
        .collect()
}

fn link_path() -> Vec<P> {
    // M9.5 16 H8, дуга вокруг (8,12) слева, H16, дуга вокруг (16,12) справа.
    let mut v = vec![(9.5, 16.0), (8.0, 16.0)];
    v.extend(arc(8.0, 12.0, 4.0, 90.0, 270.0));
    v.push((16.0, 8.0));
    v.extend(arc(16.0, 12.0, 4.0, -90.0, 90.0));
    v
}

/// Квадратичная кривая Безье как ломаная: на крупном значке изломов не видно.
fn quad(v: &mut Vec<P>, c: P, b: P) {
    let a = v[v.len() - 1];
    let n = 16;
    v.extend((1..=n).map(|i| {
        let t = i as f32 / n as f32;
        let (x, y, z) = ((1.0 - t).powi(2), 2.0 * t * (1.0 - t), t * t);
        (x * a.0 + y * c.0 + z * b.0, x * a.1 + y * c.1 + z * b.1)
    }));
}

/// Буква «l» формы 3: M10.5 6.5 V14 Q10.5 16.3 12.7 16.3 Q14.7 16.3 15.3 14.6.
fn letter_path() -> Vec<P> {
    let mut v = vec![(10.5, 6.5), (10.5, 14.0)];
    quad(&mut v, (10.5, 16.3), (12.7, 16.3));
    quad(&mut v, (14.7, 16.3), (15.3, 14.6));
    v
}

/// Осевая линия штриха формы (у формы 2 штриха нет).
fn stroke_path(shape: u8) -> Vec<P> {
    if shape == 1 {
        link_path()
    } else {
        letter_path()
    }
}

/// Покрывает ли знак `shape` точку сетки 24x24.
fn glyph_covers(shape: u8, p: P, stroke: &[P]) -> bool {
    match shape {
        1 => {
            // Поворот на -45 градусов вокруг (12,12): в исходную систему точка идёт на +45.
            let (s, c) = 45f32.to_radians().sin_cos();
            let (dx, dy) = (p.0 - 12.0, p.1 - 12.0);
            let q = (12.0 + dx * c - dy * s, 12.0 + dx * s + dy * c);
            near_polyline(q, stroke, 1.5)
        }
        2 => {
            let a = in_rrect(p, 2.0, 2.5, 16.0, 13.5, 5.0)
                || in_tri(p, (8.0, 13.5), (3.5, 17.5), (4.4, 12.3));
            let b = in_rrect(p, 8.5, 8.0, 22.0, 18.0, 5.0)
                || in_tri(p, (16.2, 18.0), (21.0, 21.8), (20.3, 16.8));
            a != b
        }
        _ => {
            let body = in_rrect(p, 2.0, 2.0, 22.0, 19.0, 5.0)
                || in_tri(p, (4.8, 18.3), (4.0, 22.5), (10.0, 19.0));
            if !body {
                return false;
            }
            !near_polyline(p, stroke, 1.5)
        }
    }
}

fn clamp_shape(shape: u8) -> u8 {
    shape.clamp(1, 3)
}

fn clamp_size(size: u32) -> u32 {
    size.clamp(8, 256)
}

/// Параметры точки: центр, радиус и радиус выреза в пикселях значка.
fn dot_geometry(size: u32) -> (f32, f32, f32) {
    let s = size as f32;
    let r = s * 3.0 / 16.0;
    let cut = (s / 16.0).max(1.0);
    (s - r, r, r + cut)
}

struct Cover {
    glyph: f32,
    dot: f32,
}

fn sample(shape: u8, size: u32, with_dot: bool) -> Vec<Cover> {
    let stroke = stroke_path(shape);
    let (dcx, dcy, rcut) = dot_geometry(size);
    let r = rcut - (size as f32 / 16.0).max(1.0);
    let scale = 24.0 / size as f32;
    let mut out = Vec::with_capacity((size * size) as usize);
    for y in 0..size {
        for x in 0..size {
            let (mut g, mut d) = (0u32, 0u32);
            for sy in 0..SS {
                for sx in 0..SS {
                    let px = x as f32 + (sx as f32 + 0.5) / SS as f32;
                    let py = y as f32 + (sy as f32 + 0.5) / SS as f32;
                    let dd = ((px - dcx).powi(2) + (py - dcy).powi(2)).sqrt();
                    if with_dot && dd <= r {
                        d += 1;
                    } else if glyph_covers(shape, (px * scale, py * scale), &stroke)
                        && !(with_dot && dd <= rcut)
                    {
                        g += 1;
                    }
                }
            }
            let n = (SS * SS) as f32;
            out.push(Cover {
                glyph: g as f32 / n,
                dot: d as f32 / n,
            });
        }
    }
    out
}

fn alpha(c: f32) -> u8 {
    (c * 255.0).round() as u8
}

/// Цветной значок (Windows/Linux). Неверные `shape`/`size` приводятся к допустимым.
pub fn render(shape: u8, color: [u8; 3], state: BadgeState, size: u32) -> Vec<u8> {
    let (shape, size) = (clamp_shape(shape), clamp_size(size));
    let (glyph_color, dot_color) = match state {
        BadgeState::Normal => (color, None),
        BadgeState::Dot(d) => (color, Some(d)),
        BadgeState::Gray => (GRAY, None),
    };
    let cov = sample(shape, size, dot_color.is_some());
    let mut buf = Vec::with_capacity(cov.len() * 4);
    for c in cov {
        // Знак и точка не пересекаются (вырез), поэтому слои не смешиваются.
        if c.dot > 0.0 {
            let d = dot_color.unwrap_or(color);
            buf.extend_from_slice(&[d[0], d[1], d[2], alpha(c.dot)]);
        } else {
            buf.extend_from_slice(&[
                glyph_color[0],
                glyph_color[1],
                glyph_color[2],
                alpha(c.glyph),
            ]);
        }
    }
    buf
}

/// Template-значок macOS: чёрный с альфой; точка залитая, серый — альфа 40%.
pub fn render_template(shape: u8, state: BadgeState, size: u32) -> Vec<u8> {
    let (shape, size) = (clamp_shape(shape), clamp_size(size));
    let dot = matches!(state, BadgeState::Dot(_));
    let k = if state == BadgeState::Gray { 0.4 } else { 1.0 };
    let cov = sample(shape, size, dot);
    let mut buf = Vec::with_capacity(cov.len() * 4);
    for c in cov {
        let a = if c.dot > 0.0 { c.dot } else { c.glyph * k };
        buf.extend_from_slice(&[0, 0, 0, alpha(a)]);
    }
    buf
}

/// Цвет плашки значка приложения macOS: акцент направления, белый знак на нём читается.
pub fn tile_color(direction: char) -> [u8; 3] {
    direction_colors(direction).1
}

/// Значок приложения macOS: скруглённая плашка по сетке Apple (824 из 1024) и белый знак.
/// Размер не ограничен 256: Dock и Finder берут до 1024.
pub fn render_tile(shape: u8, plate: [u8; 3], size: u32) -> Vec<u8> {
    let shape = clamp_shape(shape);
    let size = size.clamp(16, 1024);
    let stroke = stroke_path(shape);
    let k = 1024.0 / size as f32;
    let n = (SS * SS) as f32;
    let mut buf = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let (mut p, mut g) = (0u32, 0u32);
            for sy in 0..SS {
                for sx in 0..SS {
                    let u = (x as f32 + (sx as f32 + 0.5) / SS as f32) * k;
                    let v = (y as f32 + (sy as f32 + 0.5) / SS as f32) * k;
                    if !in_rrect((u, v), 100.0, 100.0, 924.0, 924.0, 185.0) {
                        continue;
                    }
                    p += 1;
                    // Знак 24x24 занимает середину плашки: 560 из 1024.
                    let q = ((u - 232.0) * 24.0 / 560.0, (v - 232.0) * 24.0 / 560.0);
                    if glyph_covers(shape, q, &stroke) {
                        g += 1;
                    }
                }
            }
            if p == 0 {
                buf.extend_from_slice(&[0, 0, 0, 0]);
                continue;
            }
            let w = g as f32 / p as f32;
            for c in plate {
                buf.push((f32::from(c) * (1.0 - w) + 255.0 * w).round() as u8);
            }
            buf.push(alpha(p as f32 / n));
        }
    }
    buf
}

/// Только точка с вырезом для overlay-иконки панели задач.
pub fn overlay_dot(color: [u8; 3], size: u32) -> Vec<u8> {
    let size = clamp_size(size);
    let s = size as f32;
    let (cx, cy, rcut) = (s / 2.0, s / 2.0, s / 2.0);
    let r = rcut - (s / 16.0).max(1.0).min(s / 4.0);
    let mut buf = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let mut n = 0u32;
            for sy in 0..SS {
                for sx in 0..SS {
                    let px = x as f32 + (sx as f32 + 0.5) / SS as f32;
                    let py = y as f32 + (sy as f32 + 0.5) / SS as f32;
                    if ((px - cx).powi(2) + (py - cy).powi(2)).sqrt() <= r {
                        n += 1;
                    }
                }
            }
            buf.extend_from_slice(&[
                color[0],
                color[1],
                color[2],
                alpha(n as f32 / (SS * SS) as f32),
            ]);
        }
    }
    buf
}

#[cfg(test)]
mod tests {
    use super::*;

    const C: [u8; 3] = [0x34, 0xB3, 0xA6];
    const D: [u8; 3] = [0xD9, 0x65, 0x2F];

    fn px(buf: &[u8], size: u32, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * size + x) * 4) as usize;
        [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]
    }

    #[test]
    fn buffer_length_matches_size() {
        for size in [16, 20, 24, 32, 48] {
            assert_eq!(
                render(3, C, BadgeState::Normal, size).len(),
                (size * size * 4) as usize
            );
            assert_eq!(
                render_template(1, BadgeState::Dot(D), size).len(),
                (size * size * 4) as usize
            );
        }
    }

    #[test]
    fn glyph_center_is_opaque_color() {
        // Форма 2 (две реплики): центр (8,10) в сетке 24 лежит внутри первого облачка.
        let b = render(2, C, BadgeState::Normal, 24);
        assert_eq!(px(&b, 24, 6, 6), [C[0], C[1], C[2], 255]);
        // Форма 3: тело облачка, вне выреза «l».
        let b = render(3, C, BadgeState::Normal, 24);
        assert_eq!(px(&b, 24, 4, 10), [C[0], C[1], C[2], 255]);
        // Угол пуст.
        assert_eq!(px(&b, 24, 0, 0)[3], 0);
    }

    #[test]
    fn dot_center_is_opaque_and_ring_is_transparent() {
        let size = 16;
        let b = render(3, C, BadgeState::Dot(D), size);
        // Диаметр точки 6 px, центр (13, 3).
        assert_eq!(px(&b, size, 13, 3), [D[0], D[1], D[2], 255]);
        // Кольцо выреза: радиус 3..4 px от центра, слева от точки на знаке облачка.
        // Пиксель x=9, y=3 (расстояние ~4.5 от центра точки) должен быть вне выреза,
        // пиксель x=10 (центр 10.5, расстояние 2.5+... внутри кольца) прозрачен.
        let ring = px(&b, size, 9, 3);
        let without = render(3, C, BadgeState::Normal, size);
        assert_eq!(px(&without, size, 9, 3)[3], 255, "в этой точке знак есть");
        assert!(ring[3] < 255, "в вырезе знак должен быть стёрт: {ring:?}");
    }

    #[test]
    fn dot_is_six_px_at_sixteen() {
        let b = render(3, C, BadgeState::Dot(D), 16);
        let row = (0..16)
            .filter(|&x| px(&b, 16, x, 3) == [D[0], D[1], D[2], 255])
            .count();
        assert!((4..=6).contains(&row), "ширина непрозрачной точки {row}");
    }

    #[test]
    fn gray_is_gray_without_dot() {
        let b = render(3, C, BadgeState::Gray, 24);
        assert_eq!(px(&b, 24, 4, 10), [GRAY[0], GRAY[1], GRAY[2], 255]);
        let same = render(3, C, BadgeState::Gray, 16);
        // Правый верхний угол не содержит точки: тот же результат, что у Normal-серого.
        assert_eq!(px(&same, 16, 15, 0)[3], 0);
    }

    #[test]
    fn template_alpha_rules() {
        let n = render_template(3, BadgeState::Normal, 24);
        let g = render_template(3, BadgeState::Gray, 24);
        assert_eq!(px(&n, 24, 4, 10), [0, 0, 0, 255]);
        assert_eq!(px(&g, 24, 4, 10), [0, 0, 0, 102]);
        let d = render_template(3, BadgeState::Dot(D), 16);
        assert_eq!(px(&d, 16, 13, 3), [0, 0, 0, 255]);
    }

    #[test]
    fn three_shapes_differ() {
        let a = render(1, C, BadgeState::Normal, 24);
        let b = render(2, C, BadgeState::Normal, 24);
        let c = render(3, C, BadgeState::Normal, 24);
        assert_ne!(a, b);
        assert_ne!(b, c);
        assert_ne!(a, c);
    }

    #[test]
    fn invalid_input_is_clamped_without_panic() {
        assert_eq!(
            render(0, C, BadgeState::Normal, 24),
            render(1, C, BadgeState::Normal, 24)
        );
        assert_eq!(
            render(99, C, BadgeState::Normal, 24),
            render(3, C, BadgeState::Normal, 24)
        );
        assert_eq!(render(3, C, BadgeState::Normal, 0).len(), 8 * 8 * 4);
        assert_eq!(
            render(3, C, BadgeState::Normal, 100_000).len(),
            256 * 256 * 4
        );
    }

    #[test]
    fn overlay_dot_has_opaque_center_and_clear_corner() {
        let b = overlay_dot(D, 16);
        assert_eq!(px(&b, 16, 8, 8), [D[0], D[1], D[2], 255]);
        assert_eq!(px(&b, 16, 0, 0)[3], 0);
    }

    #[test]
    fn direction_colors_whitelist() {
        assert_eq!(direction_colors('x'), direction_colors('A'));
        assert_ne!(direction_colors('B'), direction_colors('V'));
    }
}
