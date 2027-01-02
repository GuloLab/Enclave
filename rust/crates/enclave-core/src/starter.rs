//! Zones proposées au premier lancement, d'après ce qui est sur le bureau.

use crate::filter::{Kind, Kinds};
use crate::layout::Layout;
use crate::model::{Item, Monitor, Zone};

pub struct Starter;

impl Starter {
    pub fn propose<F: Fn(&str) -> String>(items: &[Item], m: &Monitor, text: F) -> Vec<Zone> {
        let mut zones = Vec::new();
        for (kind, key) in [
            (Kind::Programs, "Programs"),
            (Kind::Documents, "Documents"),
            (Kind::Media, "Media"),
            (Kind::Folders, "Folders"),
        ] {
            let keys: Vec<String> = items
                .iter()
                .filter(|i| Kinds::of(i) == kind)
                .map(|i| i.key.clone())
                .collect();
            if !keys.is_empty() {
                zones.push(Zone {
                    title: text(key),
                    items: Some(keys),
                    ..Default::default()
                });
            }
        }
        zones.push(Zone {
            title: text("Inbox"),
            is_inbox: true,
            ..Default::default()
        });
        let assigned: usize = zones.iter().map(|z| z.items_slice().len()).sum();
        Self::arrange(&mut zones, items.len().saturating_sub(assigned), m);
        zones
    }

    /// Colonnes depuis le coin haut droit, à la taille du contenu.
    pub fn arrange(zones: &mut [Zone], inbox_count: usize, m: &Monitor) {
        const W: f64 = 380.0;
        const CELL_W: f64 = 88.0;
        const CELL_H: f64 = 84.0;
        let s = m.scale;
        let gap = Layout::GAP * s;
        let mut x = m.work.right() - gap - W * s;
        let mut y = m.work.y + gap;
        for z in zones.iter_mut() {
            let n = if z.is_inbox {
                inbox_count.max(4)
            } else {
                z.items_slice().len()
            };
            let per_row = ((W - 16.0) / CELL_W) as usize;
            let rows = n.div_ceil(per_row.max(1)).clamp(1, 4);
            let h = (Layout::TITLE_HEIGHT + 16.0 + (rows as f64) * CELL_H) * s;
            if y + h > m.work.bottom() - gap && y > m.work.y + gap {
                x -= W * s + gap;
                y = m.work.y + gap;
            }
            Layout::remember(
                z,
                crate::model::BoxRect::new(
                    x.round_ties_even().max(m.work.x),
                    y.round_ties_even(),
                    (W * s).round_ties_even(),
                    h.round_ties_even(),
                ),
                m,
            );
            y += h + gap;
        }
    }
}
