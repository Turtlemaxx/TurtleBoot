//! Works out where every window goes, so all of them fit on one screen as large as possible.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tile { pub x: i32, pub y: i32, pub w: i32, pub h: i32 }

/// How much of a tile a 16:9 picture could fill. Long thin tiles score low.
fn worth(t: &Tile) -> i64 { let (w, h) = (t.w as i64, t.h as i64); w.min(h * 16 / 9) * h.min(w * 9 / 16) }

/// Even split of `n` windows over lines, the fuller lines first.
fn lines(n: usize, k: usize) -> Vec<usize> { (0..k).map(|i| n / k + usize::from(i < n % k)).collect() }

fn split(area: Tile, counts: &[usize], columns: bool) -> Vec<Tile> {
    let k = counts.len() as i32;
    let cut = |len: i32, i: i32, n: i32| (len as i64 * i as i64 / n as i64) as i32; // no gaps from rounding
    let mut l = vec![];
    for (i, n) in counts.iter().enumerate() {
        let (i, n) = (i as i32, *n as i32);
        for j in 0..n {
            let (a, b) = if columns { (area.h, area.w) } else { (area.w, area.h) };
            let (along, across) = ((cut(a, j, n), cut(a, j + 1, n)), (cut(b, i, k), cut(b, i + 1, k)));
            let (x, y) = if columns { (across, along) } else { (along, across) };
            l.push(Tile { x: area.x + x.0, y: area.y + y.0, w: x.1 - x.0, h: y.1 - y.0 });
        }
    }
    l
}
/// Fills the whole area with `n` tiles, in reading order.
pub fn tiles(area: Tile, n: usize) -> Vec<Tile> {
    let mut l = (1..=n).flat_map(|k| [split(area, &lines(n, k), false), split(area, &lines(n, k), true)])
        .max_by_key(|l| (l.iter().map(worth).min(), l.iter().map(worth).sum::<i64>())).unwrap_or_default();
    l.sort_by_key(|t| (t.y, t.x));
    l
}
/// For windows that refuse to get smaller than `min`: same order, overlapping evenly, and still all inside the area.
pub fn overlap(area: Tile, n: usize, min: (i32, i32)) -> Vec<Tile> {
    let (w, h) = (min.0.min(area.w), min.1.min(area.h));
    let cols = (n as f64).sqrt().ceil().max(1.0) as i32;
    let rows = (n as i32 + cols - 1) / cols;
    let step = |room: i32, i: i32, k: i32| if k > 1 { room * i / (k - 1) } else { 0 };
    (0..n as i32).map(|i| Tile { x: area.x + step(area.w - w, i % cols, cols), y: area.y + step(area.h - h, i / cols, rows), w, h }).collect()
}
/// Sorts windows over the area: `put` moves them, `seen` tells where one is now.
/// True if they fit side by side, false if they had to overlap.
pub fn arrange(windows: &[isize], area: Tile, put: &dyn Fn(&[(isize, Tile)]), seen: &dyn Fn(isize) -> Option<Tile>) -> bool {
    let to = tiles(area, windows.len());
    let l: Vec<_> = windows.iter().copied().zip(to.iter().copied()).collect();
    put(&l);
    let wrong = l.iter().any(|(w, t)| seen(*w).is_some_and(|s| (s.w - t.w).abs() > 3 || (s.h - t.h).abs() > 3 || (s.x - t.x).abs() > 3 || (s.y - t.y).abs() > 3));
    if wrong { put(&l); } // the border changes when a window comes back from full size
    let sizes: Vec<Tile> = windows.iter().filter_map(|w| seen(*w)).collect();
    let min = (sizes.iter().map(|s| s.w).max().unwrap_or(0), sizes.iter().map(|s| s.h).max().unwrap_or(0));
    let most = (to.iter().map(|t| t.w).max().unwrap_or(0), to.iter().map(|t| t.h).max().unwrap_or(0));
    if min.0 <= most.0 + 3 && min.1 <= most.1 + 3 { return true; }
    put(&windows.iter().copied().zip(overlap(area, windows.len(), min)).collect::<Vec<_>>());
    false
}
