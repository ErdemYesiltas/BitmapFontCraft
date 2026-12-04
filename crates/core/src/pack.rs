//! MaxRects packing (best short side fit) into as few and as small pages as fit.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackError {
    /// A rectangle is larger than a page.
    TooLarge,
    /// Everything does not fit on one page and more pages are not allowed.
    Full,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Packed {
    /// The size every page shares: the largest page's.
    pub width: u32,
    pub height: u32,
    pub pages: usize,
    /// Each input's page and top-left corner.
    pub places: Vec<(usize, u32, u32)>,
}

#[derive(Debug, Clone, Copy)]
struct Rect {
    x: u32,
    y: u32,
    w: u32,
    h: u32,
}

impl Rect {
    fn contains(&self, other: &Rect) -> bool {
        other.x >= self.x && other.y >= self.y && other.x + other.w <= self.x + self.w && other.y + other.h <= self.y + self.h
    }
}

struct Bin {
    free: Vec<Rect>,
}

impl Bin {
    fn new(w: u32, h: u32) -> Self {
        Self { free: vec![Rect { x: 0, y: 0, w, h }] }
    }

    fn insert(&mut self, w: u32, h: u32) -> Option<(u32, u32)> {
        let best = self
            .free
            .iter()
            .filter(|free| w <= free.w && h <= free.h)
            .min_by_key(|free| {
                let (dw, dh) = (free.w - w, free.h - h);
                (dw.min(dh), dw.max(dh), free.y, free.x)
            })
            .copied()?;
        let used = Rect { x: best.x, y: best.y, w, h };
        let mut next = Vec::with_capacity(self.free.len() + 4);
        for free in self.free.drain(..) {
            if used.x >= free.x + free.w || used.x + used.w <= free.x || used.y >= free.y + free.h || used.y + used.h <= free.y {
                next.push(free);
                continue;
            }
            if used.x > free.x {
                next.push(Rect { w: used.x - free.x, ..free });
            }
            if used.x + used.w < free.x + free.w {
                next.push(Rect { x: used.x + used.w, w: free.x + free.w - used.x - used.w, ..free });
            }
            if used.y > free.y {
                next.push(Rect { h: used.y - free.y, ..free });
            }
            if used.y + used.h < free.y + free.h {
                next.push(Rect { y: used.y + used.h, h: free.y + free.h - used.y - used.h, ..free });
            }
        }
        let mut kept: Vec<Rect> = Vec::with_capacity(next.len());
        for (index, rect) in next.iter().enumerate() {
            let covered = next.iter().enumerate().any(|(other, by)| other != index && by.contains(rect) && (!rect.contains(by) || other < index));
            if !covered {
                kept.push(*rect);
            }
        }
        self.free = kept;
        Some((used.x, used.y))
    }
}

/// Packs `sizes` with `padding` pixels between rectangles and around the page edge. Tries page sizes
/// from small to `max` and takes the first one everything fits in; past `max`, fills `max`-sized
/// pages one after another when `multi_page` allows it. A page is cut to its content, or to the next
/// power of two when `pot`.
pub fn pack(sizes: &[(u32, u32)], max: u32, padding: u32, pot: bool, multi_page: bool) -> Result<Packed, PackError> {
    let inner = max.saturating_sub(2 * padding);
    if sizes.iter().any(|&(w, h)| w > inner || h > inner) {
        return Err(PackError::TooLarge);
    }
    if sizes.is_empty() {
        return Ok(Packed { width: 1, height: 1, pages: 1, places: Vec::new() });
    }
    let mut order: Vec<usize> = (0..sizes.len()).collect();
    order.sort_by_key(|&index| {
        let (w, h) = sizes[index];
        (std::cmp::Reverse(w.max(h)), std::cmp::Reverse(h), std::cmp::Reverse(w), index)
    });
    let place_all = |width: u32, height: u32| -> Option<Vec<(u32, u32)>> {
        let mut bin = Bin::new(width - 2 * padding + padding, height - 2 * padding + padding);
        let mut places = vec![(0, 0); sizes.len()];
        for &index in &order {
            let (w, h) = sizes[index];
            let (x, y) = bin.insert(w + padding, h + padding)?;
            places[index] = (x + padding, y + padding);
        }
        Some(places)
    };
    let fit = |extent: u32| if pot { extent.next_power_of_two().min(max) } else { extent };
    let used = |places: &[(usize, u32, u32)], page: usize| {
        places
            .iter()
            .zip(sizes)
            .filter(|(place, _)| place.0 == page)
            .fold((0, 0), |(w, h), (&(_, x, y), &(sw, sh))| (w.max(x + sw + padding), h.max(y + sh + padding)))
    };

    let area: u64 = sizes.iter().map(|&(w, h)| u64::from(w + padding) * u64::from(h + padding)).sum();
    let (widest, tallest) = sizes.iter().fold((0, 0), |(w, h), &(sw, sh)| (w.max(sw + 2 * padding), h.max(sh + 2 * padding)));
    let mut candidates: Vec<(u32, u32)> = Vec::new();
    let mut steps: Vec<u32> = (4..=12).map(|shift| 1u32 << shift).filter(|&size| size < max).collect();
    steps.push(max);
    for &w in &steps {
        for &h in &steps {
            if w >= widest && h >= tallest && u64::from(w) * u64::from(h) >= area && h <= w * 2 && w <= h * 4 {
                candidates.push((w, h));
            }
        }
    }
    candidates.sort_by_key(|&(w, h)| (u64::from(w) * u64::from(h), std::cmp::Reverse(w)));
    for (w, h) in candidates {
        if let Some(places) = place_all(w, h) {
            let places: Vec<(usize, u32, u32)> = places.into_iter().map(|(x, y)| (0, x, y)).collect();
            let (uw, uh) = used(&places, 0);
            return Ok(Packed { width: fit(uw.max(1)), height: fit(uh.max(1)), pages: 1, places });
        }
    }
    if !multi_page {
        return Err(PackError::Full);
    }
    let mut places = vec![(0, 0, 0); sizes.len()];
    let mut waiting = order;
    let mut page = 0;
    while !waiting.is_empty() {
        let mut bin = Bin::new(max - padding, max - padding);
        let mut left = Vec::new();
        for index in waiting {
            let (w, h) = sizes[index];
            match bin.insert(w + padding, h + padding) {
                Some((x, y)) => places[index] = (page, x + padding, y + padding),
                None => left.push(index),
            }
        }
        waiting = left;
        page += 1;
    }
    let (width, height) = (0..page).map(|index| used(&places, index)).fold((1, 1), |(w, h), (uw, uh)| (w.max(fit(uw)), h.max(fit(uh))));
    Ok(Packed { width, height, pages: page, places })
}
