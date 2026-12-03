//! Choosing boxes by volume: units go largest first into the first box with room (first-fit
//! decreasing), then each box shrinks to the smallest size its contents fit. Boxes then stack on
//! pallets for the forklift to load.

use serde::{Deserialize, Serialize};

/// Boxes are only filled to this share of their volume, leaving room for padding.
const FILL: f64 = 0.85;
const PALLET_M3: f64 = 1.5;
const PALLET_KG: f64 = 1000.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoxSize {
    pub kind: &'static str,
    pub volume_m3: f64,
    pub max_kg: f64,
}

/// Smallest first. Kinds are translation keys.
pub const SIZES: [BoxSize; 3] = [
    BoxSize {
        kind: "box.small",
        volume_m3: 0.012,
        max_kg: 10.0,
    },
    BoxSize {
        kind: "box.medium",
        volume_m3: 0.036,
        max_kg: 20.0,
    },
    BoxSize {
        kind: "box.large",
        volume_m3: 0.096,
        max_kg: 30.0,
    },
];

/// A unit too big for any box ships in its own packaging.
pub const LOOSE: &str = "box.loose";

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Item {
    pub volume_m3: f64,
    pub weight_kg: f64,
    pub quantity: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Package {
    pub kind: String,
    pub volume_m3: f64,
    pub fill_m3: f64,
    pub weight_kg: f64,
}

pub fn pack(items: &[Item]) -> Vec<Package> {
    let largest = SIZES[SIZES.len() - 1];
    let mut units: Vec<(f64, f64)> = items
        .iter()
        .flat_map(|item| std::iter::repeat_n((item.volume_m3, item.weight_kg), item.quantity as usize))
        .collect();
    units.sort_by(|a, b| b.0.total_cmp(&a.0));

    let mut loose = Vec::new();
    let mut open: Vec<(f64, f64)> = Vec::new();

    for (volume, weight) in units {
        if volume > largest.volume_m3 * FILL || weight > largest.max_kg {
            loose.push(Package {
                kind: LOOSE.into(),
                volume_m3: volume,
                fill_m3: volume,
                weight_kg: weight,
            });
            continue;
        }

        let fits =
            |(fill, load): &(f64, f64)| fill + volume <= largest.volume_m3 * FILL && load + weight <= largest.max_kg;
        match open.iter_mut().find(|bin| fits(bin)) {
            Some(bin) => {
                bin.0 += volume;
                bin.1 += weight;
            }
            None => open.push((volume, weight)),
        }
    }

    open.into_iter()
        .map(|(fill, weight)| {
            let size = SIZES
                .iter()
                .find(|size| fill <= size.volume_m3 * FILL && weight <= size.max_kg)
                .unwrap_or(&largest);
            Package {
                kind: size.kind.into(),
                volume_m3: size.volume_m3,
                fill_m3: fill,
                weight_kg: weight,
            }
        })
        .chain(loose)
        .collect()
}

/// Pallets needed to carry the packages, by volume and by weight.
pub fn pallets(packages: &[Package]) -> u32 {
    if packages.is_empty() {
        return 0;
    }
    let volume: f64 = packages.iter().map(|package| package.volume_m3).sum();
    let weight: f64 = packages.iter().map(|package| package.weight_kg).sum();

    ((volume / PALLET_M3).ceil().max((weight / PALLET_KG).ceil()) as u32).max(1)
}
