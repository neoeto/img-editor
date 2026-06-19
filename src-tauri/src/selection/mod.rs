use rayon::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Bbox {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CombineMode {
    Replace,
    Add,
    Subtract,
    Intersect,
}

#[inline(always)]
pub fn matches_chebyshev(pixel: &[u8; 4], seed: &[u8; 4], tol: i32) -> bool {
    let dr = (pixel[0] as i32 - seed[0] as i32).unsigned_abs() as i32;
    let dg = (pixel[1] as i32 - seed[1] as i32).unsigned_abs() as i32;
    let db = (pixel[2] as i32 - seed[2] as i32).unsigned_abs() as i32;
    dr.max(dg).max(db) <= tol
}

#[inline(always)]
fn read_px(buf: &[u8], stride: usize, x: usize, y: usize) -> [u8; 4] {
    let i = (y * stride + x) * 4;
    [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]
}

pub fn scanline_flood_fill(
    rgba_flat: &[u8],
    w: u32,
    h: u32,
    seed: (u32, u32),
    tolerance: i32,
) -> (Vec<u8>, Option<Bbox>) {
    let (sx, sy) = seed;
    let wu = w as usize;
    let hu = h as usize;
    let mut mask = vec![0u8; wu * hu];
    if sx >= w || sy >= h {
        return (mask, None);
    }
    let seed_pixel = read_px(rgba_flat, wu, sx as usize, sy as usize);

    let mut stack: Vec<(u32, u32)> = Vec::with_capacity(1024);
    stack.push((sx, sy));

    let mut min_x = sx;
    let mut max_x = sx;
    let mut min_y = sy;
    let mut max_y = sy;
    let mut filled = false;

    let update_bbox = |min_x: &mut u32, max_x: &mut u32, x: u32| {
        if x < *min_x {
            *min_x = x;
        }
        if x > *max_x {
            *max_x = x;
        }
    };

    while let Some((cx, cy)) = stack.pop() {
        let row = cy as usize * wu;
        let mut lx = cx;
        while lx > 0 {
            let nx = lx as usize - 1;
            if mask[row + nx] != 0
                || !matches_chebyshev(&read_px(rgba_flat, wu, nx, cy as usize), &seed_pixel, tolerance)
            {
                break;
            }
            lx -= 1;
        }
        let mut rx = cx;
        while rx + 1 < w {
            let nx = rx as usize + 1;
            if mask[row + nx] != 0
                || !matches_chebyshev(&read_px(rgba_flat, wu, nx, cy as usize), &seed_pixel, tolerance)
            {
                break;
            }
            rx += 1;
        }
        for x in lx..=rx {
            mask[row + x as usize] = 255;
            filled = true;
            update_bbox(&mut min_x, &mut max_x, x);
        }
        if cy < min_y {
            min_y = cy;
        }
        if cy > max_y {
            max_y = cy;
        }

        let neighbors = [cy.checked_sub(1), (cy + 1 < h).then_some(cy + 1)];
        for opt_ny in neighbors.iter() {
            let ny = match opt_ny {
                Some(v) => *v,
                None => continue,
            };
            let nrow = ny as usize * wu;
            let mut x = lx;
            while x <= rx {
                let xu = x as usize;
                let matches = mask[nrow + xu] == 0
                    && matches_chebyshev(&read_px(rgba_flat, wu, xu, ny as usize), &seed_pixel, tolerance);
                if matches {
                    stack.push((x, ny));
                    x += 1;
                    while x <= rx {
                        let mxu = x as usize;
                        if mask[nrow + mxu] != 0
                            || !matches_chebyshev(&read_px(rgba_flat, wu, mxu, ny as usize), &seed_pixel, tolerance)
                        {
                            break;
                        }
                        x += 1;
                    }
                } else {
                    x += 1;
                }
            }
        }
    }

    if !filled {
        return (mask, None);
    }
    (
        mask,
        Some(Bbox {
            x: min_x,
            y: min_y,
            w: max_x - min_x + 1,
            h: max_y - min_y + 1,
        }),
    )
}

pub fn feather(mask: &mut [u8], w: u32, h: u32, radius: u32) {
    if radius == 0 {
        return;
    }
    let wu = w as usize;
    let hu = h as usize;
    let r = radius as isize;
    let mut temp = vec![0u8; mask.len()];

    for y in 0..hu {
        for x in 0..wu {
            let mut sum: u64 = 0;
            let mut count: u64 = 0;
            for dx in -r..=r {
                let nx = x as isize + dx;
                if nx < 0 || nx >= wu as isize {
                    continue;
                }
                sum += mask[y * wu + nx as usize] as u64;
                count += 1;
            }
            temp[y * wu + x] = (sum / count).min(255) as u8;
        }
    }
    for y in 0..hu {
        for x in 0..wu {
            let mut sum: u64 = 0;
            let mut count: u64 = 0;
            for dy in -r..=r {
                let ny = y as isize + dy;
                if ny < 0 || ny >= hu as isize {
                    continue;
                }
                sum += temp[ny as usize * wu + x] as u64;
                count += 1;
            }
            mask[y * wu + x] = (sum / count).min(255) as u8;
        }
    }
}

pub fn combine(base: &mut [u8], other: &[u8], mode: CombineMode) {
    assert_eq!(base.len(), other.len());
    base.par_chunks_mut(4096)
        .zip(other.par_chunks(4096))
        .for_each(|(b, o)| {
            for (bv, ov) in b.iter_mut().zip(o.iter()) {
                *bv = match mode {
                    CombineMode::Replace => *ov,
                    CombineMode::Add => (*bv).max(*ov),
                    CombineMode::Subtract => ((*bv as u16) * (255 - *ov as u16) / 255) as u8,
                    CombineMode::Intersect => ((*bv as u16) * (*ov as u16) / 255) as u8,
                };
            }
        });
}

pub fn contour(mask: &[u8], w: u32, h: u32, threshold: u8) -> Vec<Vec<[f32; 2]>> {
    let wu = w as usize;
    let hu = h as usize;
    if wu < 2 || hu < 2 {
        return vec![];
    }
    let at = |x: usize, y: usize| (x < wu && y < hu && mask[y * wu + x] >= threshold) as u8;
    let mut segs: Vec<[[f32; 2]; 2]> = Vec::new();
    for y in 0..hu - 1 {
        for x in 0..wu - 1 {
            let tl = at(x, y);
            let tr = at(x + 1, y);
            let br = at(x + 1, y + 1);
            let bl = at(x, y + 1);
            let case = (tl << 3) | (tr << 2) | (br << 1) | bl;
            let xf = x as f32;
            let yf = y as f32;
            let top = [xf + 0.5, yf];
            let right = [xf + 1.0, yf + 0.5];
            let bottom = [xf + 0.5, yf + 1.0];
            let left = [xf, yf + 0.5];
            match case {
                0b0000 | 0b1111 => {}
                0b0001 => segs.push([left, bottom]),
                0b0010 => segs.push([bottom, right]),
                0b0011 => segs.push([left, right]),
                0b0100 => segs.push([top, right]),
                0b0101 => {
                    segs.push([left, top]);
                    segs.push([bottom, right]);
                }
                0b0110 => segs.push([top, bottom]),
                0b0111 => segs.push([left, top]),
                0b1000 => segs.push([top, left]),
                0b1001 => segs.push([top, bottom]),
                0b1010 => {
                    segs.push([top, right]);
                    segs.push([left, bottom]);
                }
                0b1011 => segs.push([top, right]),
                0b1100 => segs.push([right, left]),
                0b1101 => segs.push([right, bottom]),
                0b1110 => segs.push([bottom, left]),
                _ => {}
            }
        }
    }
    segs.into_iter().map(|[a, b]| vec![a, b]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(w: u32, h: u32, fill: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
        let mut v = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let p = fill(x, y);
                v.extend_from_slice(&p);
            }
        }
        v
    }

    fn count_filled(mask: &[u8]) -> usize {
        mask.iter().filter(|&&v| v == 255).count()
    }

    #[test]
    fn exact_match_isolated_block() {
        let blue = [0u8, 0, 200, 255];
        let red = [200u8, 0, 0, 255];
        let buf = flat(5, 5, |x, y| {
            if (1..=3).contains(&x) && (1..=3).contains(&y) {
                red
            } else {
                blue
            }
        });
        let (mask, bbox) = scanline_flood_fill(&buf, 5, 5, (2, 2), 0);
        assert_eq!(count_filled(&mask), 9);
        assert_eq!(bbox, Some(Bbox { x: 1, y: 1, w: 3, h: 3 }));
    }

    #[test]
    fn disconnected_same_color_excluded() {
        let blue = [0u8, 0, 200, 255];
        let red = [200u8, 0, 0, 255];
        let buf = flat(5, 1, |x, _| if x == 0 || x == 4 { red } else { blue });
        let (mask, _) = scanline_flood_fill(&buf, 5, 1, (0, 0), 0);
        assert_eq!(count_filled(&mask), 1);
    }

    #[test]
    fn tolerance_spreads_then_exact_does_not() {
        let buf = flat(2, 1, |x, _| [(100 + x * 10) as u8, 0, 0, 255]);
        let (m_lo, _) = scanline_flood_fill(&buf, 2, 1, (0, 0), 0);
        assert_eq!(count_filled(&m_lo), 1);
        let (m_hi, _) = scanline_flood_fill(&buf, 2, 1, (0, 0), 10);
        assert_eq!(count_filled(&m_hi), 2);
    }

    #[test]
    fn feather_softens_edges() {
        let mut mask = vec![0u8; 5 * 5];
        for y in 1..4 {
            for x in 1..4 {
                mask[y * 5 + x] = 255;
            }
        }
        feather(&mut mask, 5, 5, 2);
        let has_intermediate = mask
            .iter()
            .any(|&v| v > 0 && v < 255);
        assert!(has_intermediate);
    }

    #[test]
    fn combine_modes_formula() {
        let a: Vec<u8> = vec![200, 100, 0, 255];
        let b: Vec<u8> = vec![100, 100, 100, 0];

        let mut r = a.clone();
        combine(&mut r, &b, CombineMode::Replace);
        assert_eq!(r, vec![100, 100, 100, 0]);

        let mut r = a.clone();
        combine(&mut r, &b, CombineMode::Add);
        assert_eq!(r, vec![200, 100, 100, 255]);

        let mut r = a.clone();
        combine(&mut r, &b, CombineMode::Subtract);
        let expect_sub: Vec<u8> = a
            .iter()
            .zip(b.iter())
            .map(|(&x, &y)| ((x as u16) * (255 - y as u16) / 255) as u8)
            .collect();
        assert_eq!(r, expect_sub);

        let mut r = a.clone();
        combine(&mut r, &b, CombineMode::Intersect);
        let expect_int: Vec<u8> = a
            .iter()
            .zip(b.iter())
            .map(|(&x, &y)| ((x as u16) * (y as u16) / 255) as u8)
            .collect();
        assert_eq!(r, expect_int);
    }

    #[test]
    #[ignore]
    fn perf_flood_fill_12mp() {
        let (w, h) = (4000u32, 3000u32);
        let buf = vec![200u8; (w * h * 4) as usize];
        let start = std::time::Instant::now();
        let (mask, bbox) = scanline_flood_fill(&buf, w, h, (0, 0), 0);
        let elapsed = start.elapsed();
        let filled = mask.iter().filter(|&&v| v == 255).count();
        eprintln!("flood_fill 12MP filled={filled} bbox={bbox:?} {elapsed:?}");
        assert_eq!(filled, (w * h) as usize);
        assert!(elapsed.as_millis() < 1000, "flood_fill too slow: {elapsed:?}");
    }

    #[test]
    #[ignore]
    fn perf_feather_12mp() {
        let (w, h) = (4000u32, 3000u32);
        let mut mask = vec![0u8; (w * h) as usize];
        let start = std::time::Instant::now();
        feather(&mut mask, w, h, 2);
        let elapsed = start.elapsed();
        eprintln!("feather 12MP r=2 {elapsed:?}");
        assert!(elapsed.as_millis() < 2000, "feather too slow: {elapsed:?}");
    }

    #[test]
    #[ignore]
    fn diag_user_image_topleft() {
        let entry = std::fs::read_dir("/Users/neo.long/Downloads/")
            .unwrap()
            .filter_map(|e| e.ok())
            .find(|e| {
                let n = e.file_name().to_string_lossy().into_owned();
                n.contains("ChatGPT Image 2026年6月19日") && n.contains("副本")
            })
            .expect("test image not found in Downloads");
        let img = crate::io::load_image(&entry.path()).expect("load_image");
        let (w, h) = (img.width(), img.height());
        let buf = img.as_raw().clone();
        eprintln!("image {}x{}", w, h);

        let (sx, sy) = (10u32, 10u32);
        let si = ((sy * w + sx) * 4) as usize;
        let seed = [buf[si], buf[si + 1], buf[si + 2], buf[si + 3]];
        eprintln!("seed (10,10) RGBA = {:?}", seed);

        eprintln!("5x5 neighborhood RGB around (10,10):");
        for dy in -2i32..=2 {
            let mut row = String::new();
            for dx in -2i32..=2 {
                let x = (sx as i32 + dx) as usize;
                let y = (sy as i32 + dy) as usize;
                let i = (y * w as usize + x) * 4;
                row.push_str(&format!("[{},{},{}] ", buf[i], buf[i + 1], buf[i + 2]));
            }
            eprintln!("  {row}");
        }

        for tol in [0i32, 3, 8, 15, 30] {
            let (mask, bbox) = scanline_flood_fill(&buf, w, h, (sx, sy), tol);
            let filled = mask.iter().filter(|&&v| v == 255).count();
            eprintln!("tol={tol:>2}: filled={filled:>8} bbox={bbox:?}");
        }
    }
}
