//! The pure rules of Universal Grid.
//!
//! Upstream's item delegates the open to Refined Storage, which charges the
//! wireless grid's own energy buffer (`DefaultEnergyUsage`): a 1,000 FE buffer,
//! 5 FE to open, 5 FE per withdrawal and 5 FE per deposit. The link, the spend,
//! the menu's slot numbering and the readout are the mod's own, so they live
//! here with no game access and `cargo test` alone exercises them.
//!
//! The item's second half — picking one of the three wireless grids to open —
//! is not expressible at this pin: the parent ports ship neither
//! `refinedstorage:wireless_grid` nor `refinedstorage:wireless_autocrafting_monitor`,
//! and `refinedstorage_quartz_arsenal:wireless_crafting_grid` is an inert item.
//! That is recorded as a gap in `notes.md`, not faked here.

/// Upstream's buffer size (`DefaultEnergyUsage.WIRELESS_UNIVERSAL_GRID_CAPACITY`).
pub const CAPACITY: u32 = 1_000;
/// Refined Storage's cost to open a wireless grid (`WIRELESS_GRID_OPEN`).
pub const OPEN_COST: u32 = 5;
/// Refined Storage's cost per withdrawal or deposit (`WIRELESS_GRID_EXTRACT`/`_INSERT`).
pub const TRANSFER_COST: u32 = 5;
/// The grid view's rows (`generic_9x6`).
pub const ROWS: u8 = 6;
/// The grid view's container slots (`CORE_GRID_SLOTS`).
pub const SLOTS: usize = 54;
/// The title the opened menu carries.
pub const TITLE: &str = "Wireless Universal Grid";

/// A bound grid: the dimension and the block position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    /// The dimension id the grid stands in (`minecraft:the_end`).
    pub dimension: String,
    /// The grid's block position.
    pub pos: [i32; 3],
}

impl Link {
    /// A link to the grid at `pos` in `dimension`.
    pub fn new(dimension: &str, pos: [i32; 3]) -> Self {
        Self {
            dimension: dimension.to_owned(),
            pos,
        }
    }

    /// The link's saved text, `<dimension>@<x>,<y>,<z>`.
    pub fn text(&self) -> String {
        format!(
            "{}@{},{},{}",
            self.dimension, self.pos[0], self.pos[1], self.pos[2]
        )
    }

    /// The link saved in `text`, `None` where it is not one.
    pub fn parse(text: &str) -> Option<Self> {
        let (dimension, coords) = text.split_once('@')?;
        if dimension.is_empty()
            || !dimension.contains(':')
            || dimension.contains(char::is_whitespace)
        {
            return None;
        }
        let mut parts = coords.split(',');
        let x = parts.next()?.parse().ok()?;
        let y = parts.next()?.parse().ok()?;
        let z = parts.next()?.parse().ok()?;
        if parts.next().is_some() {
            return None;
        }
        Some(Self {
            dimension: dimension.to_owned(),
            pos: [x, y, z],
        })
    }
}

/// Why the item refused to act.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// Nothing is bound yet.
    Unbound,
    /// The buffer cannot pay for the action.
    BelowCost {
        /// What the item holds.
        have: u32,
        /// What the action costs.
        need: u32,
    },
    /// The bound grid is not there any more.
    GridGone,
    /// The bound grid is in another dimension than the player.
    OtherDimension,
    /// The item that opened the menu is no longer in the hand.
    NotHeld,
    /// The clicked slot holds nothing to move.
    EmptySlot,
}

impl Refusal {
    /// The line the player is told.
    pub fn message(self) -> String {
        match self {
            Self::Unbound => {
                "No grid is bound: use the universal grid on a Refined Storage grid first."
                    .to_owned()
            }
            Self::BelowCost { have, need } => {
                format!("The universal grid needs {need} FE and holds {have}.")
            }
            Self::GridGone => "The bound Refined Storage grid is gone.".to_owned(),
            Self::OtherDimension => {
                "The bound Refined Storage grid is in another dimension.".to_owned()
            }
            Self::NotHeld => "The universal grid is no longer in your hand.".to_owned(),
            Self::EmptySlot => "That slot is empty.".to_owned(),
        }
    }
}

/// The buffer after paying `cost`: the creative item pays nothing and never
/// refuses. `Err` names what the buffer holds against what is needed.
pub fn spend(energy: u32, cost: u32, creative: bool) -> Result<u32, Refusal> {
    if creative {
        return Ok(energy);
    }
    if energy < cost {
        return Err(Refusal::BelowCost {
            have: energy,
            need: cost,
        });
    }
    Ok(energy - cost)
}

/// The player-inventory index behind a slot of the six-row chest menu, `None`
/// for the menu's own slots and for anything past it. Vanilla's `ChestMenu`
/// lays the container's slots first, then the main inventory (9..36), then the
/// hotbar (0..9).
pub fn inventory_slot(slot: i32) -> Option<u32> {
    let beyond = u32::try_from(slot).ok()?.checked_sub(SLOTS as u32)?;
    match beyond {
        0..=26 => Some(beyond + 9),
        27..=35 => Some(beyond - 27),
        _ => None,
    }
}

/// The lowest free grid slot, `None` when every slot is taken.
pub fn first_free(occupied: &[bool]) -> Option<usize> {
    occupied.iter().position(|taken| !taken)
}

/// The `/universalgrid info` line for a held item.
pub fn info_line(link: Option<&Link>, energy: u32, creative: bool) -> String {
    let bound = match link {
        Some(link) => format!("bound {}", link.text()),
        None => "unbound".to_owned(),
    };
    let creative = if creative { " (creative)" } else { "" };
    format!("universalgrid: {bound}, energy {energy}/{CAPACITY} FE{creative}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn link_roundtrips_through_its_text_form() {
        let link = Link::new("minecraft:the_end", [43, 64, -7]);
        assert_eq!(link.text(), "minecraft:the_end@43,64,-7");
        assert_eq!(Link::parse(&link.text()), Some(link));
    }

    #[test]
    fn link_parse_refuses_garbage() {
        for text in [
            "",
            "minecraft:the_end",
            "the_end@1,2,3",
            "minecraft:the_end@1,2",
            "minecraft:the_end@1,2,3,4",
            "minecraft:the_end@a,2,3",
            "mine craft:the_end@1,2,3",
        ] {
            assert_eq!(Link::parse(text), None, "accepted {text:?}");
        }
    }

    #[test]
    fn open_costs_five_fe() {
        assert_eq!(spend(CAPACITY, OPEN_COST, false), Ok(995));
    }

    #[test]
    fn open_is_refused_below_its_cost() {
        assert_eq!(
            spend(4, OPEN_COST, false),
            Err(Refusal::BelowCost { have: 4, need: 5 })
        );
    }

    #[test]
    fn creative_never_spends() {
        assert_eq!(spend(0, OPEN_COST, true), Ok(0));
        assert_eq!(spend(0, TRANSFER_COST, true), Ok(0));
    }

    #[test]
    fn a_transfer_costs_five_fe() {
        assert_eq!(spend(995, TRANSFER_COST, false), Ok(990));
    }

    #[test]
    fn the_menu_maps_its_inventory_slots_like_a_chest() {
        assert_eq!(inventory_slot(54), Some(9));
        assert_eq!(inventory_slot(80), Some(35));
        assert_eq!(inventory_slot(81), Some(0));
        assert_eq!(inventory_slot(89), Some(8));
        for slot in [0, 53, 90, 999, -999, -1] {
            assert_eq!(inventory_slot(slot), None, "mapped {slot}");
        }
    }

    #[test]
    fn the_first_free_slot_is_the_lowest_empty_one() {
        let mut slots = [true; SLOTS];
        slots[7] = false;
        slots[20] = false;
        assert_eq!(first_free(&slots), Some(7));
        assert_eq!(first_free(&[true; SLOTS]), None);
    }

    #[test]
    fn the_info_line_names_the_bound_grid_and_the_energy() {
        let link = Link::new("minecraft:the_end", [43, 64, 0]);
        assert_eq!(
            info_line(Some(&link), 995, false),
            "universalgrid: bound minecraft:the_end@43,64,0, energy 995/1000 FE"
        );
        assert_eq!(
            info_line(None, CAPACITY, false),
            "universalgrid: unbound, energy 1000/1000 FE"
        );
        assert_eq!(
            info_line(Some(&link), 0, true),
            "universalgrid: bound minecraft:the_end@43,64,0, energy 0/1000 FE (creative)"
        );
    }

    #[test]
    fn every_refusal_has_a_sentence() {
        for refusal in [
            Refusal::Unbound,
            Refusal::BelowCost { have: 1, need: 5 },
            Refusal::GridGone,
            Refusal::OtherDimension,
            Refusal::NotHeld,
            Refusal::EmptySlot,
        ] {
            assert!(
                refusal.message().ends_with('.'),
                "{refusal:?} has no sentence"
            );
        }
    }
}
