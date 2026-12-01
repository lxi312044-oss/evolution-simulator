//! Rebuilt once per tick after plant births/deaths. Deterministic bucket ordering.
use crate::plants::PlantStore;

/// Issue #87 stage 1 (opt-in): the shape of the world. With `wrap` the opposite edges meet
/// (left with right, top with bottom); otherwise the edges are walls. Without `wrap` every
/// method computes exactly what the code computed before the option existed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Geometry {
    pub width: f32,
    pub height: f32,
    pub wrap: bool,
}

/// Shortest difference `to - from` along an axis of length `size`. With `wrap` it may go
/// across the seam; the coordinates may lie up to half a size outside the world.
#[inline]
pub fn axis_delta(from: f32, to: f32, size: f32, wrap: bool) -> f32 {
    let d = to - from;
    if !wrap {
        return d;
    }
    let half = size * 0.5;
    if d > half {
        d - size
    } else if d < -half {
        d + size
    } else {
        d
    }
}

/// A coordinate brought into `[0, size)` by going around.
#[inline]
pub fn axis_wrap(v: f32, size: f32) -> f32 {
    let r = v.rem_euclid(size);
    // rem_euclid of a tiny negative value can round up to `size`.
    if r >= size {
        0.
    } else {
        r
    }
}

impl Geometry {
    /// Displacement from (ax, ay) to (bx, by): `(bx - ax, by - ay)`, or the shortest one
    /// across the seams when the world wraps.
    #[inline]
    pub fn delta(&self, ax: f32, ay: f32, bx: f32, by: f32) -> (f32, f32) {
        (
            axis_delta(ax, bx, self.width, self.wrap),
            axis_delta(ay, by, self.height, self.wrap),
        )
    }

    /// Squared distance, as `dx.powi(2) + dy.powi(2)` of `delta`.
    #[inline]
    pub fn dist2(&self, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
        let (dx, dy) = self.delta(ax, ay, bx, by);
        dx.powi(2) + dy.powi(2)
    }

    /// The copy of point (px, py) nearest to (x, y): itself without `wrap`; with `wrap`, the
    /// point moved by whole world sizes so that plain differences give the shortest way.
    #[inline]
    pub fn image_near(&self, x: f32, y: f32, px: f32, py: f32) -> (f32, f32) {
        if !self.wrap {
            return (px, py);
        }
        let (dx, dy) = self.delta(x, y, px, py);
        (x + dx, y + dy)
    }

    /// A position inside the world: around the seams when the world wraps, otherwise pushed
    /// onto the walls (`clamp`).
    #[inline]
    pub fn place(&self, x: f32, y: f32) -> (f32, f32) {
        if self.wrap {
            (axis_wrap(x, self.width), axis_wrap(y, self.height))
        } else {
            (x.clamp(0., self.width), y.clamp(0., self.height))
        }
    }
}

/// Cell indices covering `[lo, hi]` on an axis of `n` cells of width `cell`, going around
/// when `wrap` (each cell once); without `wrap`, the cells clamped to the grid as before.
pub(crate) fn axis_cells(
    lo: f32,
    hi: f32,
    cell: f32,
    n: usize,
    wrap: bool,
) -> impl Iterator<Item = usize> + Clone {
    let (first, last) = if wrap {
        let first = (lo / cell).floor() as i64;
        let last = (hi / cell).floor() as i64;
        if last - first + 1 >= n as i64 {
            (0, n as i64 - 1)
        } else {
            (first, last)
        }
    } else {
        (
            ((lo.max(0.) / cell) as usize).min(n - 1) as i64,
            ((hi.max(0.) / cell) as usize).min(n - 1) as i64,
        )
    };
    (first..=last).map(move |c| c.rem_euclid(n as i64) as usize)
}
#[derive(Debug)]
#[cfg_attr(feature = "state-audit", derive(serde::Serialize))]
pub struct PlantGrid {
    pub columns: usize,
    pub rows: usize,
    pub cell_width: f32,
    pub cell_height: f32,
    pub buckets: Vec<Vec<usize>>,
    /// Issue #87 stage 1: search across the seams (set from `world.wrap`).
    #[cfg_attr(feature = "state-audit", serde(skip))]
    pub wrap: bool,
}
impl PlantGrid {
    pub fn new(width: f32, height: f32, cell_size: f32) -> Self {
        let columns = (width / cell_size).ceil().max(1.) as usize;
        let rows = (height / cell_size).ceil().max(1.) as usize;
        Self {
            columns,
            rows,
            cell_width: width / columns as f32,
            cell_height: height / rows as f32,
            buckets: vec![Vec::new(); columns * rows],
            wrap: false,
        }
    }
    pub fn rebuild(&mut self, plants: &PlantStore) {
        for b in &mut self.buckets {
            b.clear();
        }
        for (i, p) in plants.items.iter().enumerate() {
            let col = ((p.x / self.cell_width) as usize).min(self.columns - 1);
            let row = ((p.y / self.cell_height) as usize).min(self.rows - 1);
            self.buckets[row * self.columns + col].push(i);
        }
    }
    /// Width and height of the world the grid covers.
    fn size(&self) -> (f32, f32) {
        (
            self.cell_width * self.columns as f32,
            self.cell_height * self.rows as f32,
        )
    }

    /// Calls `f` with the index of every plant within `radius` of (x, y), cell by cell.
    pub fn for_each_within(
        &self,
        plants: &PlantStore,
        x: f32,
        y: f32,
        radius: f32,
        mut f: impl FnMut(usize),
    ) {
        let (w, h) = self.size();
        let cols = axis_cells(
            x - radius,
            x + radius,
            self.cell_width,
            self.columns,
            self.wrap,
        );
        let rows = axis_cells(
            y - radius,
            y + radius,
            self.cell_height,
            self.rows,
            self.wrap,
        );
        for r in rows {
            for c in cols.clone() {
                for &i in &self.buckets[r * self.columns + c] {
                    let plant = &plants.items[i];
                    let dx = axis_delta(x, plant.x, w, self.wrap);
                    let dy = axis_delta(y, plant.y, h, self.wrap);
                    if dx * dx + dy * dy <= radius * radius {
                        f(i);
                    }
                }
            }
        }
    }

    pub fn count_within(&self, plants: &PlantStore, x: f32, y: f32, radius: f32) -> usize {
        let (w, h) = self.size();
        let cols = axis_cells(
            x - radius,
            x + radius,
            self.cell_width,
            self.columns,
            self.wrap,
        );
        let rows = axis_cells(
            y - radius,
            y + radius,
            self.cell_height,
            self.rows,
            self.wrap,
        );
        let mut count = 0;
        for r in rows {
            for c in cols.clone() {
                for &i in &self.buckets[r * self.columns + c] {
                    let plant = &plants.items[i];
                    let dx = axis_delta(x, plant.x, w, self.wrap);
                    let dy = axis_delta(y, plant.y, h, self.wrap);
                    if dx * dx + dy * dy <= radius * radius {
                        count += 1;
                    }
                }
            }
        }
        count
    }
    pub fn nearest(&self, plants: &PlantStore, x: f32, y: f32, vision: f32) -> Option<usize> {
        self.nearest_allowed(plants, x, y, vision, |_| true)
    }

    pub(crate) fn nearest_allowed(
        &self,
        plants: &PlantStore,
        x: f32,
        y: f32,
        vision: f32,
        allowed: impl Fn(u32) -> bool,
    ) -> Option<usize> {
        self.nearest_where(plants, x, y, vision, |i| allowed(plants.items[i].color))
    }

    pub(crate) fn nearest_where(
        &self,
        plants: &PlantStore,
        x: f32,
        y: f32,
        vision: f32,
        allowed: impl Fn(usize) -> bool,
    ) -> Option<usize> {
        let (w, h) = self.size();
        let cols = axis_cells(
            x - vision,
            x + vision,
            self.cell_width,
            self.columns,
            self.wrap,
        );
        let rows = axis_cells(
            y - vision,
            y + vision,
            self.cell_height,
            self.rows,
            self.wrap,
        );
        let mut best = None;
        let mut best_d2 = vision * vision;
        for r in rows {
            for c in cols.clone() {
                for &i in &self.buckets[r * self.columns + c] {
                    let p = &plants.items[i];
                    let dx = axis_delta(x, p.x, w, self.wrap);
                    let dy = axis_delta(y, p.y, h, self.wrap);
                    let d2 = dx * dx + dy * dy;
                    if d2 <= best_d2
                        && allowed(i)
                        && (d2 < best_d2
                            || best.is_none_or(|j: usize| p.id.index < plants.items[j].id.index))
                    {
                        best = Some(i);
                        best_d2 = d2;
                    }
                }
            }
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WALLS: Geometry = Geometry {
        width: 2000.,
        height: 1000.,
        wrap: false,
    };
    const TORUS: Geometry = Geometry {
        width: 2000.,
        height: 1000.,
        wrap: true,
    };

    #[test]
    fn without_wrap_nothing_changes() {
        for (a, b) in [
            (3.25_f32, 1999.5_f32),
            (1999.5, 3.25),
            (10., 20.),
            (0., 2000.),
        ] {
            assert_eq!(WALLS.delta(a, a / 2., b, b / 2.), (b - a, b / 2. - a / 2.));
            assert_eq!(WALLS.image_near(a, a / 2., b, b / 2.), (b, b / 2.));
        }
        assert_eq!(WALLS.place(-3., 1004.), (0., 1000.));
        assert_eq!(WALLS.place(2005., 500.), (2000., 500.));
    }

    #[test]
    fn with_wrap_the_shortest_way_crosses_the_seam() {
        assert_eq!(TORUS.delta(1995., 10., 5., 990.), (10., -20.));
        assert_eq!(TORUS.delta(5., 990., 1995., 10.), (-10., 20.));
        assert_eq!(TORUS.delta(100., 100., 300., 200.), (200., 100.));
        assert_eq!(TORUS.dist2(1995., 500., 5., 500.), 100.);
        assert_eq!(TORUS.image_near(1995., 500., 5., 500.), (2005., 500.));
        assert_eq!(TORUS.place(2003., -4.), (3., 996.));
        assert_eq!(TORUS.place(-1e-9, 0.), (0., 0.));
        let (x, y) = TORUS.place(-0.5, 1000.);
        assert!((0. ..2000.).contains(&x) && (0. ..1000.).contains(&y));
    }

    #[test]
    fn cells_go_around_once() {
        let cells: Vec<usize> = axis_cells(-60., 40., 50., 40, true).collect();
        assert_eq!(cells, vec![38, 39, 0]);
        let cells: Vec<usize> = axis_cells(-60., 40., 50., 40, false).collect();
        assert_eq!(cells, vec![0]);
        let all: Vec<usize> = axis_cells(-500., 500., 50., 4, true).collect();
        assert_eq!(all, vec![0, 1, 2, 3]);
    }
}
