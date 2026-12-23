//! Application mark: a cube drawn in lines, one edge of it the pencil that draws it, shared by
//! desktop, packaging and CLI. `assets/icons/app/shared/source/mark.py` computes the coordinates
//! here and writes the SVG masters from the same numbers.
//! Geometry and colours are supplied here without reading application environment variables.
type P = (f32, f32);

/// One part in the mark's units: its outline, and its linear gradient from one point and
/// colour to another.
struct Face {
    outline: [P; 4],
    from: (P, [u8; 3]),
    to: (P, [u8; 3]),
}

/// A piece of the cube's lines: they share one gradient, so no seam shows where two meet.
const fn line(outline: [P; 4]) -> Face {
    Face { outline, from: ((390.4, 50.8), [45, 212, 191]), to: ((390.4, 850.8), [13, 148, 136]) }
}

const FACES: [Face; 13] = [
    // The cube's outline, open where the pencil crosses it.
    line([(390.4, 0.0), (390.4, 101.6), (563.8, 201.7), (651.8, 150.9)]),
    line([(0.0, 225.4), (88.0, 276.2), (390.4, 101.6), (390.4, 0.0)]),
    line([(0.0, 676.2), (88.0, 625.4), (88.0, 276.2), (0.0, 225.4)]),
    line([(390.4, 901.6), (390.4, 800.0), (88.0, 625.4), (0.0, 676.2)]),
    line([(780.8, 676.2), (692.8, 625.4), (390.4, 800.0), (390.4, 901.6)]),
    line([(692.8, 625.4), (780.8, 676.2), (780.8, 374.4), (692.8, 425.2)]),
    // The two edges that meet the pencil's tip.
    line([(346.4, 476.2), (22.0, 288.9), (66.0, 212.7), (434.4, 425.4)]),
    line([(346.4, 476.2), (346.4, 850.8), (434.4, 850.8), (434.4, 425.4)]),
    // The pencil: its point, in the line's colour,
    line([(390.4, 450.8), (437.8, 384.8), (471.2, 442.8), (471.2, 442.8)]),
    // the sharpened wood,
    Face {
        outline: [(437.8, 384.8), (524.8, 263.5), (619.8, 428.1), (471.2, 442.8)],
        from: ((454.5, 413.8), [255, 237, 204]),
        to: ((572.3, 345.8), [253, 221, 170]),
    },
    // the lit and
    Face {
        outline: [(524.8, 263.5), (827.9, 88.5), (875.4, 170.8), (572.3, 345.8)],
        from: ((572.3, 345.8), [252, 211, 77]),
        to: ((875.4, 170.8), [251, 191, 36]),
    },
    // the shaded side of its body,
    Face {
        outline: [(572.3, 345.8), (875.4, 170.8), (922.9, 253.1), (619.8, 428.1)],
        from: ((572.3, 345.8), [245, 158, 11]),
        to: ((875.4, 170.8), [217, 119, 6]),
    },
    // and the eraser.
    Face {
        outline: [(850.4, 75.5), (910.2, 41.0), (1005.2, 205.6), (945.4, 240.1)],
        from: ((827.9, 88.5), [251, 146, 120]),
        to: ((922.9, 253.1), [225, 90, 70]),
    },
];

/// The mark's extent in its units: width, height.
const EXTENT: P = (1005.2, 901.6);

/// Render the application mark as row-major, straight-alpha RGBA pixels.
///
/// Returns an error unless `size` is in `1..=2048`; the image is `size` pixels square.
pub fn rgba(size: usize) -> Result<Vec<u8>, String> {
    if !(1..=2048).contains(&size) {
        return Err("icon size must be 1..=2048".into());
    }
    // Coverage buffer at 4x4 samples per pixel (2x2 for big sizes), averaged down at the end.
    let ss = if size > 512 { 2 } else { 4 };
    let n = size * ss;
    let mut buf = vec![[0u8; 4]; n * n];
    let (w, h) = EXTENT;
    let s = n as f32 / w.max(h); // mark units -> samples: the mark fills the longer side
    let (ox, oy) = ((n as f32 - w * s) / 2.0, (n as f32 - h * s) / 2.0); // and is centred
    // Fill each face's outline (even-odd spans per row, so concave outlines work) with its gradient.
    for face in &FACES {
        let v: Vec<P> = face.outline.iter().map(|p| (ox + p.0 * s, oy + p.1 * s)).collect();
        let (((fx, fy), c0), ((tx, ty), c1)) = (face.from, face.to);
        let (gx, gy) = (tx - fx, ty - fy);
        let g2 = gx * gx + gy * gy;
        let (top, bottom) = v.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.1), b.max(p.1)));
        let mut xs = Vec::with_capacity(v.len());
        for y in ((top - 0.5).ceil() as i32).max(0)..=((bottom - 0.5).floor() as i32).min(n as i32 - 1) {
            let cy = y as f32 + 0.5;
            xs.clear();
            for i in 0..v.len() {
                let (a, b) = (v[i], v[(i + 1) % v.len()]);
                if (a.1 <= cy) != (b.1 <= cy) {
                    xs.push(a.0 + (cy - a.1) / (b.1 - a.1) * (b.0 - a.0));
                }
            }
            xs.sort_by(f32::total_cmp);
            for &[from, to] in xs.as_chunks::<2>().0 {
                for x in ((from - 0.5).ceil() as i32).max(0)..=((to - 0.5).floor() as i32).min(n as i32 - 1) {
                    // The sample's place along the gradient, in mark units.
                    let (px, py) = ((x as f32 + 0.5 - ox) / s, (cy - oy) / s);
                    let t = (((px - fx) * gx + (py - fy) * gy) / g2).clamp(0.0, 1.0);
                    let mix = |k: usize| (f32::from(c0[k]) + (f32::from(c1[k]) - f32::from(c0[k])) * t).round() as u8;
                    buf[y as usize * n + x as usize] = [mix(0), mix(1), mix(2), 255];
                }
            }
        }
    }
    // Average each ss x ss block down to one pixel (straight alpha = covered share).
    let mut rgba = Vec::with_capacity(size * size * 4);
    for y in 0..size {
        for x in 0..size {
            let (mut sum, mut cnt) = ([0u32; 3], 0u32);
            for j in 0..ss {
                for i in 0..ss {
                    let p = buf[(y * ss + j) * n + x * ss + i];
                    if p[3] != 0 {
                        cnt += 1;
                        for k in 0..3 {
                            sum[k] += u32::from(p[k]);
                        }
                    }
                }
            }
            if cnt == 0 {
                rgba.extend_from_slice(&[0, 0, 0, 0]);
            } else {
                let a = 255 * cnt / (ss * ss) as u32;
                rgba.extend_from_slice(&[(sum[0] / cnt) as u8, (sum[1] / cnt) as u8, (sum[2] / cnt) as u8, a as u8]);
            }
        }
    }
    Ok(rgba)
}

#[cfg(test)]
mod tests {
    #[test]
    fn shared_mark_has_transparency_and_original_colors_at_window_and_package_sizes() {
        for size in [16, 24, 32, 48, 64, 128, 256] {
            let pixels = super::rgba(size).expect("valid size");
            assert_eq!(pixels.len(), size * size * 4);
            let pixels = pixels.as_chunks::<4>().0;
            assert!(pixels.iter().any(|p| p[3] == 0));
            // The cube's green lines and the pencil's yellow body.
            assert!(pixels.iter().any(|p| p[3] == 255 && p[1] > p[0] && p[2] > p[0]), "{size}");
            assert!(pixels.iter().any(|p| p[3] == 255 && p[0] > p[2] && p[1] > p[2]), "{size}");
        }
        assert!(super::rgba(0).is_err());
        assert!(super::rgba(2049).is_err());
    }

    /// The cube is open: the background shows through its left face and through the gap between
    /// the pencil and the outline, while the lines around them are solid.
    #[test]
    fn shared_mark_shows_the_background_through_the_cube() {
        let size = 256;
        let pixels = super::rgba(size).expect("valid size");
        let s = size as f32 / super::EXTENT.0;
        let top = (size as f32 - super::EXTENT.1 * s) / 2.0;
        let alpha = |x: f32, y: f32| pixels.as_chunks::<4>().0[(top + y * s) as usize * size + (x * s) as usize][3];
        assert_eq!(alpha(217.0, 520.0), 0, "the left face");
        assert_eq!(alpha(670.0, 170.0), 0, "the gap above the pencil");
        assert_eq!(alpha(44.0, 450.0), 255, "the left edge");
        assert_eq!(alpha(390.0, 700.0), 255, "the middle edge");
        assert_eq!(alpha(690.0, 230.0), 255, "the pencil");
    }
}
