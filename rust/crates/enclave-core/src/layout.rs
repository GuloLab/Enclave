//! Calcul de disposition : du modèle vers l'écran. Seul `Layout::remember` fait le chemin inverse.

use std::collections::BTreeMap;
use uuid::Uuid;

use crate::model::{BoxRect, Corner, Monitor, Zone};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    pub rect: BoxRect,
    pub forced_collapsed: bool,
}

pub struct Layout;

impl Layout {
    pub const TITLE_HEIGHT: f64 = 34.0;
    pub const MIN_W: f64 = 140.0;
    pub const MIN_H: f64 = 90.0;
    pub const GAP: f64 = 8.0;

    /// Enregistre dans la zone la position choisie par l'utilisateur (`px` est la boîte ouverte).
    pub fn remember(z: &mut Zone, px: BoxRect, m: &Monitor) {
        let b = m.bounds;
        let right = px.x + px.w / 2.0 > b.x + b.w / 2.0;
        let bottom = px.y + px.h / 2.0 > b.y + b.h / 2.0;
        z.monitor_id = m.id.clone();
        z.corner = match (right, bottom) {
            (false, false) => Corner::TopLeft,
            (true, false) => Corner::TopRight,
            (false, true) => Corner::BottomLeft,
            (true, true) => Corner::BottomRight,
        };
        z.dx = (if right {
            b.right() - px.right()
        } else {
            px.x - b.x
        }) / m.scale;
        z.dy = (if bottom {
            b.bottom() - px.bottom()
        } else {
            px.y - b.y
        }) / m.scale;
        z.w = px.w / m.scale;
        z.h = px.h / m.scale;
    }

    /// Boîte ouverte voulue sur l'écran de la zone, ramenée dans la zone de travail si elle n'y tient pas.
    pub fn wanted(z: &Zone, m: &Monitor) -> BoxRect {
        let w = (z.w * m.scale).round_ties_even();
        let h = (z.h * m.scale).round_ties_even();
        let dx = (z.dx * m.scale).round_ties_even();
        let dy = (z.dy * m.scale).round_ties_even();
        let b = m.bounds;
        let x = if matches!(z.corner, Corner::TopRight | Corner::BottomRight) {
            b.right() - dx - w
        } else {
            b.x + dx
        };
        let y = if matches!(z.corner, Corner::BottomLeft | Corner::BottomRight) {
            b.bottom() - dy - h
        } else {
            b.y + dy
        };
        Self::fit(BoxRect::new(x, y, w, h), m.work)
    }

    fn fit(r: BoxRect, area: BoxRect) -> BoxRect {
        let w = r.w.min(area.w);
        let h = r.h.min(area.h);
        let max_x = area.right() - w;
        let max_y = area.bottom() - h;
        BoxRect::new(
            r.x.clamp(area.x, max_x.max(area.x)),
            r.y.clamp(area.y, max_y.max(area.y)),
            w,
            h,
        )
    }

    /// Boîte visible : réduite au titre si la zone est enroulée. Une zone du bas garde son bord bas.
    pub fn visible(z: &Zone, open: BoxRect, scale: f64, collapsed: bool) -> BoxRect {
        if !collapsed {
            return open;
        }
        let h = (Self::TITLE_HEIGHT * scale).round_ties_even();
        if matches!(z.corner, Corner::BottomLeft | Corner::BottomRight) {
            BoxRect::new(open.x, open.bottom() - h, open.w, h)
        } else {
            BoxRect::new(open.x, open.y, open.w, h)
        }
    }

    /// Boîte ouverte de chaque zone. Les zones d'un écran absent vont à une place libre de l'écran principal.
    pub fn place(zones: &[Zone], monitors: &[Monitor]) -> BTreeMap<Uuid, Placement> {
        let mut result = BTreeMap::new();
        let mut taken = Vec::new();
        if monitors.is_empty() {
            return result;
        }
        let main = monitors.iter().find(|m| m.primary).unwrap_or(&monitors[0]);
        for z in zones {
            if let Some(home) = monitors.iter().find(|m| m.id == z.monitor_id) {
                let open = Self::wanted(z, home);
                result.insert(
                    z.id,
                    Placement {
                        rect: open,
                        forced_collapsed: false,
                    },
                );
                taken.push(Self::visible(z, open, home.scale, z.collapsed));
            }
        }
        for z in zones {
            if result.contains_key(&z.id) {
                continue;
            }
            let open = Self::wanted(z, main);
            let title = (Self::TITLE_HEIGHT * main.scale).round_ties_even();
            let mut spot = None;
            let mut forced = false;
            if !z.collapsed {
                spot = Self::free(open.w, open.h, main, &taken);
            }
            if spot.is_none()
                && let Some(s) = Self::free(open.w, title, main, &taken)
            {
                spot = Some(s);
                forced = !z.collapsed;
            }
            let r = spot.unwrap_or(open);
            taken.push(r);
            result.insert(
                z.id,
                Placement {
                    rect: BoxRect::new(r.x, r.y, r.w, open.h),
                    forced_collapsed: forced,
                },
            );
        }
        result
    }

    fn free(w: f64, h: f64, m: &Monitor, taken: &[BoxRect]) -> Option<BoxRect> {
        let gap = (Self::GAP * m.scale).round_ties_even();
        let step = gap * 2.0;
        let a = m.work;
        let mut x = a.x + gap;
        while x + w <= a.right() - gap {
            let mut y = a.y + gap;
            while y + h <= a.bottom() - gap {
                let r = BoxRect::new(x, y, w, h);
                let padded = BoxRect::new(x - gap, y - gap, w + 2.0 * gap, h + 2.0 * gap);
                if !taken.iter().any(|t| padded.overlaps(*t)) {
                    return Some(r);
                }
                y += step;
            }
            x += step;
        }
        None
    }

    /// Colle une zone déplacée aux bords voisins à moins de `reach` pixels.
    pub fn snap_move(
        r: BoxRect,
        others: &[BoxRect],
        work: BoxRect,
        gap: f64,
        reach: f64,
    ) -> BoxRect {
        let mut dx_cands = Vec::new();
        for b in others
            .iter()
            .filter(|b| Self::near(r.y, r.bottom(), b.y, b.bottom(), reach))
        {
            dx_cands.push(b.right() + gap - r.x);
            dx_cands.push(b.x - gap - r.right());
        }
        for b in others {
            dx_cands.push(b.x - r.x);
            dx_cands.push(b.right() - r.right());
        }
        dx_cands.push(work.x + gap - r.x);
        dx_cands.push(work.right() - gap - r.right());
        let dx = Self::best(dx_cands, reach);

        let mut dy_cands = Vec::new();
        for b in others
            .iter()
            .filter(|b| Self::near(r.x, r.right(), b.x, b.right(), reach))
        {
            dy_cands.push(b.bottom() + gap - r.y);
            dy_cands.push(b.y - gap - r.bottom());
        }
        for b in others {
            dy_cands.push(b.y - r.y);
            dy_cands.push(b.bottom() - r.bottom());
        }
        dy_cands.push(work.y + gap - r.y);
        dy_cands.push(work.bottom() - gap - r.bottom());
        let dy = Self::best(dy_cands, reach);

        BoxRect::new(r.x + dx, r.y + dy, r.w, r.h)
    }

    /// Colle le bord droit et le bord bas d'une zone redimensionnée.
    pub fn snap_size(
        r: BoxRect,
        others: &[BoxRect],
        work: BoxRect,
        gap: f64,
        reach: f64,
    ) -> BoxRect {
        let mut dw_cands = Vec::new();
        for b in others {
            dw_cands.push(b.x - gap - r.right());
            dw_cands.push(b.right() - r.right());
        }
        dw_cands.push(work.right() - gap - r.right());
        let dw = Self::best(dw_cands, reach);

        let mut dh_cands = Vec::new();
        for b in others {
            dh_cands.push(b.y - gap - r.bottom());
            dh_cands.push(b.bottom() - r.bottom());
        }
        dh_cands.push(work.bottom() - gap - r.bottom());
        let dh = Self::best(dh_cands, reach);

        BoxRect::new(r.x, r.y, r.w + dw, r.h + dh)
    }

    fn near(a0: f64, a1: f64, b0: f64, b1: f64, reach: f64) -> bool {
        a0 < b1 + reach && b0 < a1 + reach
    }

    fn best(deltas: Vec<f64>, reach: f64) -> f64 {
        deltas
            .into_iter()
            .filter(|d| d.abs() <= reach)
            .min_by(|a, b| {
                a.abs()
                    .partial_cmp(&b.abs())
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .unwrap_or(0.0)
    }
}
