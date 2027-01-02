//! Exact change-count kernel used by the screen-settle and target drift checks.
//! Every second pixel of every second row is sampled, as before. RGB absolute
//! difference must be >24; alpha never participates. Overlay masks keep their
//! original 8x8 cells. AVX2 changes only the implementation, not the result.

const CELL: usize = 8;

/// Count differences in buckets of 8 or 64 pixels. `cols/rows` retain the
/// caller's original edge-cell conventions. Non-AVX2 machines use the scalar
/// implementation, and an incomplete 8-pixel tail is always scalar.
pub fn counts<const BUCKET: usize>(
    a: &[u8],
    b: &[u8],
    w: usize,
    h: usize,
    cols: usize,
    rows: usize,
    mask: Option<(&[bool], usize)>,
) -> Vec<u16> {
    assert!(BUCKET == 8 || BUCKET == 64);
    let bytes = w
        .checked_mul(h)
        .and_then(|n| n.checked_mul(4))
        .expect("frame dimensions");
    assert!(a.len() >= bytes && b.len() >= bytes);
    assert!(cols >= w.div_ceil(BUCKET) && rows >= h.div_ceil(BUCKET));
    if let Some((m, stride)) = mask {
        assert!(
            stride >= w.div_ceil(CELL)
                && m.len()
                    >= stride
                        .checked_mul(h.div_ceil(CELL))
                        .expect("mask dimensions")
        );
    }
    // This is the same immutable pixel buffer, so comparisons cannot change.
    if std::ptr::eq(a.as_ptr(), b.as_ptr()) {
        return vec![0; cols * rows];
    }
    #[cfg(target_arch = "x86_64")]
    if std::arch::is_x86_feature_detected!("avx2") {
        // SAFETY: feature detection is performed once per call; shape checks
        // above and full 8-pixel blocks below bound every unaligned load.
        return unsafe { avx2::<BUCKET>(a, b, w, h, cols, rows, mask) };
    }
    scalar::<BUCKET>(a, b, w, h, cols, rows, mask)
}

#[inline]
fn changed(a: &[u8], b: &[u8], i: usize) -> u16 {
    (a[i].abs_diff(b[i]) > 24
        || a[i + 1].abs_diff(b[i + 1]) > 24
        || a[i + 2].abs_diff(b[i + 2]) > 24) as u16
}

#[inline]
fn hidden(mask: Option<(&[bool], usize)>, x: usize, y: usize) -> bool {
    mask.is_some_and(|(m, stride)| m[y / CELL * stride + x / CELL])
}

fn scalar<const BUCKET: usize>(
    a: &[u8],
    b: &[u8],
    w: usize,
    h: usize,
    cols: usize,
    rows: usize,
    mask: Option<(&[bool], usize)>,
) -> Vec<u16> {
    let mut out = vec![0u16; cols * rows];
    let row = w * 4;
    for y in (0..h).step_by(2) {
        let (a, b) = (&a[y * row..(y + 1) * row], &b[y * row..(y + 1) * row]);
        let line = &mut out[y / BUCKET * cols..(y / BUCKET + 1) * cols];
        // Group by the mask's original cell. One mask lookup per 4 samples.
        for x in (0..w).step_by(CELL) {
            if hidden(mask, x, y) {
                continue;
            }
            let end = (x + CELL).min(w);
            let mut n = 0u16;
            for px in (x..end).step_by(2) {
                n += changed(a, b, px * 4);
            }
            line[x / BUCKET] += n;
        }
    }
    out
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn avx2<const BUCKET: usize>(
    a: &[u8],
    b: &[u8],
    w: usize,
    h: usize,
    cols: usize,
    rows: usize,
    mask: Option<(&[bool], usize)>,
) -> Vec<u16> {
    use std::arch::x86_64::*;
    let mut out = vec![0u16; cols * rows];
    let row = w * 4;
    let full = w / CELL * CELL;
    let threshold = _mm256_set1_epi8(24);
    let zero = _mm256_setzero_si256();
    for y in (0..h).step_by(2) {
        let (a, b) = (&a[y * row..(y + 1) * row], &b[y * row..(y + 1) * row]);
        let line = &mut out[y / BUCKET * cols..(y / BUCKET + 1) * cols];
        for x in (0..full).step_by(CELL) {
            if hidden(mask, x, y) {
                continue;
            }
            let at = x * 4;
            // SAFETY: x+8 <= w, so both 32-byte loads are inside this row.
            let (p, q) = unsafe {
                (
                    _mm256_loadu_si256(a.as_ptr().add(at).cast::<__m256i>()),
                    _mm256_loadu_si256(b.as_ptr().add(at).cast::<__m256i>()),
                )
            };
            let delta = _mm256_max_epu8(_mm256_subs_epu8(p, q), _mm256_subs_epu8(q, p));
            let above = _mm256_subs_epu8(delta, threshold);
            let bits = !(_mm256_movemask_epi8(_mm256_cmpeq_epi8(above, zero)) as u32);
            // Propagate the B, G, R bits to byte 0 of each *even* BGRA
            // pixel, ignoring odd pixels and the alpha byte completely.
            let samples = (bits | (bits >> 1) | (bits >> 2)) & 0x0101_0101;
            line[x / BUCKET] += samples.count_ones() as u16;
        }
        if full < w && !hidden(mask, full, y) {
            for x in (full..w).step_by(2) {
                line[full / BUCKET] += changed(a, b, x * 4);
            }
        }
    }
    out
}

/// Motion history needs only count, first and last observation per tile.
/// No per-tile heap allocation or repeated scan of every historical frame.
/// The caller chooses the original rule for display switches: reset prior
/// history, or regard a window containing a switch as incomparable.
pub fn restless<'a>(
    history: impl Iterator<Item = (std::time::Instant, Option<&'a [u16]>)>,
    now: std::time::Instant,
    tiles: usize,
    minimum: u8,
    reject_switch: bool,
) -> Vec<bool> {
    use std::time::{Duration, Instant};
    #[derive(Clone, Copy)]
    struct Span {
        first: Instant,
        last: Instant,
        count: u8,
    }
    let mut spans = vec![None::<Span>; tiles];
    for (t, m) in history {
        let Some(m) = m else {
            if reject_switch {
                return vec![false; tiles];
            }
            spans.fill(None);
            continue;
        };
        for (span, &n) in spans.iter_mut().zip(m) {
            if n == 0 {
                continue;
            }
            match span {
                Some(s) => {
                    s.last = t;
                    s.count = s.count.saturating_add(1);
                }
                None => {
                    *span = Some(Span {
                        first: t,
                        last: t,
                        count: 1,
                    });
                }
            }
        }
    }
    spans
        .into_iter()
        .map(|s| {
            s.is_some_and(|s| {
                s.count >= minimum
                    && s.last - s.first >= Duration::from_millis(400)
                    && now - s.last <= Duration::from_millis(250)
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{hint::black_box, time::Instant};

    // Exact former implementation, including per-pixel mask and original threshold.
    fn reference<const BUCKET: usize>(
        a: &[u8],
        b: &[u8],
        w: usize,
        h: usize,
        cols: usize,
        rows: usize,
        mask: Option<(&[bool], usize)>,
    ) -> Vec<u16> {
        let mut out = vec![0u16; cols * rows];
        let row = w * 4;
        for y in (0..h).step_by(2) {
            let (a, b) = (&a[y * row..(y + 1) * row], &b[y * row..(y + 1) * row]);
            let line = &mut out[y / BUCKET * cols..(y / BUCKET + 1) * cols];
            for (x, (p, q)) in a
                .as_chunks::<4>()
                .0
                .iter()
                .zip(b.as_chunks::<4>().0)
                .enumerate()
                .step_by(2)
            {
                let differs = p[0].abs_diff(q[0]) > 24
                    || p[1].abs_diff(q[1]) > 24
                    || p[2].abs_diff(q[2]) > 24;
                line[x / BUCKET] += (differs && !hidden(mask, x, y)) as u16;
            }
        }
        out
    }

    fn random(seed: &mut u64) -> u8 {
        *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        (*seed >> 32) as u8
    }

    fn match_buckets<const N: usize>(
        a: &[u8],
        b: &[u8],
        w: usize,
        h: usize,
        mask: Option<(&[bool], usize)>,
    ) {
        let (c, r) = if N == 8 {
            (w / 8 + 1, h / 8 + 1)
        } else {
            (w.div_ceil(N), h.div_ceil(N))
        };
        let expected = reference::<N>(a, b, w, h, c, r, mask);
        assert_eq!(
            scalar::<N>(a, b, w, h, c, r, mask),
            expected,
            "scalar {w}x{h}, N={N}"
        );
        assert_eq!(
            counts::<N>(a, b, w, h, c, r, mask),
            expected,
            "dispatched {w}x{h}, N={N}"
        );
        #[cfg(target_arch = "x86_64")]
        if std::arch::is_x86_feature_detected!("avx2") {
            assert_eq!(
                unsafe { avx2::<N>(a, b, w, h, c, r, mask) },
                expected,
                "avx2 {w}x{h}, N={N}"
            );
        }
    }

    #[test]
    fn exact_random_frames_masks_and_partial_edges() {
        let mut seed = 89811;
        for w in [
            1, 2, 7, 8, 9, 15, 16, 17, 31, 63, 64, 65, 127, 129, 641, 1920,
        ] {
            for h in [1, 2, 7, 8, 9, 33, 65] {
                let a: Vec<_> = (0..w * h * 4).map(|_| random(&mut seed)).collect();
                let mut b = a.clone();
                for v in &mut b {
                    if random(&mut seed) % 5 == 0 {
                        *v = random(&mut seed);
                    }
                }
                let stride = w / 8 + 1;
                let mask: Vec<_> = (0..stride * (h / 8 + 1))
                    .map(|_| random(&mut seed) % 3 == 0)
                    .collect();
                for m in [None, Some((mask.as_slice(), stride))] {
                    match_buckets::<8>(&a, &b, w, h, m);
                    match_buckets::<64>(&a, &b, w, h, m);
                    match_buckets::<64>(&a, &a, w, h, m);
                }
            }
        }
    }

    #[test]
    fn threshold_alpha_and_unsampled_pixels_are_exact() {
        let (w, h) = (16, 2);
        let a = vec![100; w * h * 4];
        let mut b = a.clone();
        b[0] = 124; // exactly 24: no difference
        b[8] = 125; // sample x=2 B: different
        b[16 + 1] = 75; // sample x=4 G: different
        b[24 + 2] = 125; // sample x=6 R: different
        b[32 + 3] = 255; // alpha only: no difference
        b[36] = 255; // odd x: not sampled
        b[w * 4] = 255; // odd row: not sampled
        assert_eq!(counts::<64>(&a, &b, w, h, 1, 1, None), [3]);
        assert_eq!(counts::<8>(&a, &b, w, h, 3, 1, None), [3, 0, 0]);
        let mask = [true, false, false];
        assert_eq!(counts::<64>(&a, &b, w, h, 1, 1, Some((&mask, 3))), [0]);
        match_buckets::<64>(&a, &b, w, h, None);
    }

    #[test]
    #[ignore = "optional deterministic local benchmark; no model or desktop input"]
    fn benchmark_sampled_frame_difference() {
        let (w, h) = (2560, 1600);
        let mut seed = 3721;
        let a: Vec<u8> = (0..w * h * 4).map(|_| random(&mut seed)).collect();
        let mut b = a.clone();
        // A changed rectangle in a mostly unchanged desktop, plus an overlay mask.
        for y in 400..700 {
            for x in 600..940 {
                b[(y * w + x) * 4] ^= 127;
            }
        }
        let stride = w / 8 + 1;
        let mut mask = vec![false; stride * (h / 8 + 1)];
        for y in 0..24 {
            for x in 0..20 {
                mask[y * stride + x] = true;
            }
        }
        let m = Some((mask.as_slice(), stride));
        let (c, r) = (w.div_ceil(64), h.div_ceil(64));
        let expected = reference::<64>(&a, &b, w, h, c, r, m);
        assert_eq!(counts::<64>(&a, &b, w, h, c, r, m), expected);
        let median = |fast: bool| {
            let mut runs = Vec::new();
            for _ in 0..7 {
                let t = Instant::now();
                for _ in 0..32 {
                    let v = if fast {
                        counts::<64>(black_box(&a), black_box(&b), w, h, c, r, m)
                    } else {
                        reference::<64>(black_box(&a), black_box(&b), w, h, c, r, m)
                    };
                    black_box(v);
                }
                runs.push(t.elapsed().as_secs_f64() * 1000. / 32.);
            }
            runs.sort_by(f64::total_cmp);
            runs[3]
        };
        let old = median(false);
        let new = median(true);
        println!(
            "exact 2560x1600 masked tile counts, median of 7×32 frames: {:.3} ms -> {:.3} ms ({:.2}x)",
            old,
            new,
            old / new
        );
    }
    fn motion_reference(
        history: &[(Instant, Option<Vec<u16>>)],
        now: Instant,
        tiles: usize,
        minimum: u8,
        reject: bool,
    ) -> Vec<bool> {
        let mut times = vec![Vec::<Instant>::new(); tiles];
        for (t, m) in history {
            let Some(m) = m else {
                if reject {
                    return vec![false; tiles];
                }
                times.iter_mut().for_each(Vec::clear);
                continue;
            };
            for (k, &n) in m.iter().enumerate().take(tiles) {
                if n > 0 {
                    times[k].push(*t);
                }
            }
        }
        times
            .iter()
            .map(|t| {
                t.len() >= minimum as usize
                    && t[t.len() - 1] - t[0] >= std::time::Duration::from_millis(400)
                    && now - t[t.len() - 1] <= std::time::Duration::from_millis(250)
            })
            .collect()
    }

    #[test]
    fn motion_history_exact_across_display_switches_and_time_boundaries() {
        let start = Instant::now();
        let mut seed = 912u64;
        for tiles in [0, 1, 8, 64, 1000] {
            for switched in [false, true] {
                let mut history = Vec::new();
                for i in 0..38 {
                    let t = start + std::time::Duration::from_millis(i * 33);
                    let m = if switched && i == 11 {
                        None
                    } else {
                        Some(
                            (0..tiles + (i % 3) as usize)
                                .map(|_| if random(&mut seed) % 3 == 0 { 1 } else { 0 })
                                .collect(),
                        )
                    };
                    history.push((t, m));
                }
                for extra in [0, 249, 250, 251, 400] {
                    let now = history.last().unwrap().0 + std::time::Duration::from_millis(extra);
                    for min in [3, 4] {
                        for reject in [false, true] {
                            assert_eq!(
                                restless(
                                    history.iter().map(|(t, m)| (*t, m.as_deref())),
                                    now,
                                    tiles,
                                    min,
                                    reject
                                ),
                                motion_reference(&history, now, tiles, min, reject)
                            );
                        }
                    }
                }
            }
        }
        // The 400ms span and 250ms recency are inclusive, just as before.
        let history = [0, 100, 200, 400]
            .map(|ms| (start + std::time::Duration::from_millis(ms), Some(vec![1])));
        let now = start + std::time::Duration::from_millis(650);
        assert_eq!(
            restless(
                history.iter().map(|(t, m)| (*t, m.as_deref())),
                now,
                1,
                4,
                false
            ),
            [true]
        );
        assert_eq!(
            restless(
                history.iter().map(|(t, m)| (*t, m.as_deref())),
                now + std::time::Duration::from_millis(1),
                1,
                4,
                false
            ),
            [false]
        );
    }

    #[test]
    #[ignore = "optional local CPU benchmark; no screenshots or model requests"]
    fn benchmark_motion_history() {
        let start = Instant::now();
        let mut seed = 73;
        let history: Vec<_> = (0..24)
            .map(|i| {
                (
                    start + std::time::Duration::from_millis(i * 33),
                    Some(
                        (0..1000)
                            .map(|_| (random(&mut seed) % 5 == 0) as u16)
                            .collect::<Vec<_>>(),
                    ),
                )
            })
            .collect();
        let now = history.last().unwrap().0;
        let fast = || {
            restless(
                history.iter().map(|(t, m)| (*t, m.as_deref())),
                now,
                1000,
                4,
                false,
            )
        };
        let old = || motion_reference(&history, now, 1000, 4, false);
        assert_eq!(fast(), old());
        let bench = |new: bool| {
            let mut times = Vec::new();
            for _ in 0..7 {
                let t = Instant::now();
                for _ in 0..500 {
                    black_box(if new { fast() } else { old() });
                }
                times.push(t.elapsed().as_secs_f64() * 1e6 / 500.);
            }
            times.sort_by(f64::total_cmp);
            times[3]
        };
        let a = bench(false);
        let b = bench(true);
        println!(
            "exact motion history for 1000 tiles/24 frames, median of 7×500: {:.2} us -> {:.2} us ({:.2}x)",
            a,
            b,
            a / b
        );
    }
}
