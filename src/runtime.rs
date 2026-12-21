//! The pure rules of Universal Grid.
//!
//! Upstream's item delegates the open to Refined Storage, which charges the
//! wireless grid's own energy buffer (`DefaultEnergyUsage`): a 1,000 FE buffer,
//! 5 FE to open, 5 FE per withdrawal and 5 FE per deposit. The link, the spend,
//! the menu's slot numbering and the readout are the mod's own, so they live
//! here with no game access and `cargo test` alone exercises them.
//!
//! The item's second half — picking one of the three wireless grids to open —
//! is a documented partial: the switch key's selector ships, its wireless
//! entry opens, and the other two entries name their parent items, which this
//! pack does not ship (the parent port lacks
//! `refinedstorage:wireless_autocrafting_monitor`, and
//! `refinedstorage_quartz_arsenal:wireless_crafting_grid` is an inert item; a
//! port never calls another port's Rust). See `notes.md`, not faked here.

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
/// The conditional item model property this mod owns. Upstream's models select
/// on `refinedstorage:network_bound_active`, a property of the parent, and the
/// parent registers none; the pin's `item_model_property` hook is the
/// registration for a mod's own property, so this port answers its own.
pub const MODEL_PROPERTY: &str = "universalgrid:bound";
/// The item this mod exists for.
pub const WIRELESS: &str = "universalgrid:wireless_universal_grid";
/// The creative variant: the same grid, never spending energy.
pub const WIRELESS_CREATIVE: &str = "universalgrid:creative_wireless_universal_grid";
/// The parent's creative tab, `<mod id>:<file name>` of
/// `data/refinedstorage/horizon/creative_tab/refinedstorage.json`.
pub const CREATIVE_TAB: &str = "refinedstorage:refinedstorage";
/// The two grids this port adds to that tab, in the parent's order.
pub const CREATIVE_TAB_ITEMS: [&str; 2] = [WIRELESS, WIRELESS_CREATIVE];
/// The open key mapping's id within this mod (upstream's
/// `key.universalgrid.open_wireless_universal_grid` translation key is its label).
pub const KEY_OPEN: &str = "open_wireless_universal_grid";
/// The switch key mapping's id (upstream's
/// `key.universalgrid.switch_wireless_universal_grid_type`).
pub const KEY_SWITCH: &str = "switch_wireless_universal_grid_type";
/// The play payload the open key sends to the server: no data, the server reads
/// the held stack.
pub const PAYLOAD_OPEN: &str = "universalgrid:open_grid";
/// The play payload the selector sends: one byte, the chosen [`GridType`]'s index.
pub const PAYLOAD_SELECT: &str = "universalgrid:select_grid_type";

/// One selector entry's size in GUI pixels.
pub const ENTRY: [f32; 2] = [120.0, 22.0];
/// The ring's radius: each entry's centre sits this far from the screen's.
pub const RING_RADIUS: f32 = 80.0;

/// The jar's tab sprites, in its own pixels (`TAB_WIDTH`/`TAB_HEIGHT`): 32 by 26.
pub const TAB: [f32; 2] = [32.0, 26.0];
/// The parent grid screen's menu type: Refined Storage's grid is a 9x6 chest menu.
pub const PARENT_GRID_MENU: &str = "minecraft:generic_9x6";
/// The tab strip's distance from the screen's right edge: upstream's
/// `getTabX` is `leftPos + imageWidth - 21` (its monitor branch, -4, offsets a
/// wider monitor screen this pack does not ship).
pub const TAB_INSET: f32 = 21.0;
/// The tab strip's height above the screen's bottom edge (`TAB_HEIGHT` times
/// the three tabs).
pub const TAB_STACK: f32 = 78.0;
/// The selected tab's GUI sprite (`assets/universalgrid/textures/gui/sprites/selected_tab.png`).
pub const SPRITE_SELECTED: &str = "universalgrid:gui/sprites/selected_tab";
/// The selected tab's bottom variant (`selected_tab_bottom.png`).
pub const SPRITE_SELECTED_BOTTOM: &str = "universalgrid:gui/sprites/selected_tab_bottom";
/// An unselected tab (`unselected_tab.png`).
pub const SPRITE_UNSELECTED: &str = "universalgrid:gui/sprites/unselected_tab";

/// The three grid types the universal grid selects between (upstream's
/// `GridTypes`): the item opens one of the three parent wireless grids,
/// according to the type picked in the radial menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridType {
    /// The wireless grid: shipped by this port's parent.
    Wireless,
    /// The wireless crafting grid: the parent's item is inert in this pack.
    Crafting,
    /// The wireless autocrafting monitor: absent from this pack's ports.
    Monitor,
}

impl GridType {
    /// The selector's entries, in upstream's order.
    pub const ALL: [Self; 3] = [Self::Wireless, Self::Crafting, Self::Monitor];

    /// The entry's on-screen label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Wireless => "Wireless Grid",
            Self::Crafting => "Crafting Grid",
            Self::Monitor => "Autocrafting Monitor",
        }
    }

    /// The parent item whose behaviour this type needs: `None` for the one
    /// this port ships, the parent's id for the two this pack does not.
    pub fn parent(self) -> Option<&'static str> {
        match self {
            Self::Wireless => None,
            Self::Crafting => Some("refinedstorage_quartz_arsenal:wireless_crafting_grid"),
            Self::Monitor => Some("refinedstorage:wireless_autocrafting_monitor"),
        }
    }

    /// The entry's byte in the select payload.
    pub fn index(self) -> u8 {
        match self {
            Self::Wireless => 0,
            Self::Crafting => 1,
            Self::Monitor => 2,
        }
    }

    /// The type a select payload byte names, `None` for an unknown one.
    pub fn from_index(byte: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|grid| grid.index() == byte)
    }

    /// The tab sprite this entry draws. Upstream's `MixinAbstractBaseScreen`
    /// draws the current grid type's tab with `selected_tab`, the last tab with
    /// `selected_tab_bottom` instead, and every other tab with `unselected_tab`;
    /// here the entry under the mouse is the selected one (the radial menu's
    /// highlight), and the ring's entries keep upstream's order, so the last
    /// entry keeps the bottom variant.
    pub fn tab_sprite(self, hovered: bool) -> &'static str {
        match (hovered, self) {
            (false, _) => SPRITE_UNSELECTED,
            (true, Self::Monitor) => SPRITE_SELECTED_BOTTOM,
            (true, _) => SPRITE_SELECTED,
        }
    }

    /// The tab sprite the parent screen's strip draws for this type when
    /// `selected` is the selected one: the selected tab (the last type's
    /// bottom variant) or an unselected one.
    pub fn strip_sprite(self, selected: Self) -> &'static str {
        match (self == selected, self) {
            (false, _) => SPRITE_UNSELECTED,
            (true, Self::Monitor) => SPRITE_SELECTED_BOTTOM,
            (true, _) => SPRITE_SELECTED,
        }
    }

    /// The item the strip draws as this type's icon: upstream's representative
    /// stacks (a chest for the wireless grid, a crafting table for the crafting
    /// grid, Refined Storage's first autocrafter for the monitor). This pack
    /// ships no autocrafter, so the monitor's icon is the storage monitor it
    /// does ship.
    pub fn icon(self) -> &'static str {
        match self {
            Self::Wireless => "minecraft:chest",
            Self::Crafting => "minecraft:crafting_table",
            Self::Monitor => "refinedstorage:storage_monitor",
        }
    }
}

/// Whether `at` is inside `rect` (`[x, y, w, h]`), the half-open test the game's
/// widgets use.
fn inside([x, y, w, h]: [f32; 4], [px, py]: [f32; 2]) -> bool {
    px >= x && py >= y && px < x + w && py < y + h
}

/// The three entry rectangles of a selector screen `gui` pixels big, in entry
/// order: the top, then 120 degrees clockwise (bottom right), then bottom left.
pub fn entry_rects(gui: [f32; 2]) -> [[f32; 4]; 3] {
    let [width, height] = gui;
    let (cx, cy) = (width / 2.0, height / 2.0);
    [-90.0_f32, 30.0, 150.0].map(|degrees| {
        let angle = degrees.to_radians();
        [
            cx + RING_RADIUS * angle.cos() - ENTRY[0] / 2.0,
            cy + RING_RADIUS * angle.sin() - ENTRY[1] / 2.0,
            ENTRY[0],
            ENTRY[1],
        ]
    })
}

/// The entry of `index` on a `gui`-sized selector, `None` past the three.
pub fn entry_rect(index: usize, gui: [f32; 2]) -> Option<[f32; 4]> {
    entry_rects(gui).get(index).copied()
}

/// The entry under `at` (the screen's mouse), if any.
pub fn entry_at(gui: [f32; 2], at: [f32; 2]) -> Option<GridType> {
    entry_rects(gui)
        .into_iter()
        .position(|rect| inside(rect, at))
        .and_then(|index| GridType::ALL.get(index).copied())
}

/// Whether `title`, a screen title as the client has it, names a Refined
/// Storage grid screen: the literal name ("Grid", "White Grid", "Crafting
/// Grid") or the untranslated key ("block.refinedstorage.grid"). Upstream's
/// tab strip lives on the parent's base screen, every grid screen included.
pub fn grid_title(title: &str) -> bool {
    let name = title.rsplit([' ', '.']).next().unwrap_or(title);
    name.eq_ignore_ascii_case("grid") || name.to_ascii_lowercase().ends_with("_grid")
}

/// Whether the open screen is the parent's grid screen: a 9x6 chest menu whose
/// title names a Refined Storage grid. The strip draws on it; the parent's own
/// code is never called.
pub fn parent_grid_screen(menu: Option<&str>, title: Option<&str>) -> bool {
    menu == Some(PARENT_GRID_MENU) && title.is_some_and(grid_title)
}

/// The three tab rectangles of a strip on the screen panel `panel`
/// (`[x, y, width, height]`, GUI pixels): at the panel's right edge, stacked
/// from `TAB_STACK` above its bottom, in [`GridType::ALL`] order.
pub fn tab_rects(panel: [f32; 4]) -> [[f32; 4]; 3] {
    let x = panel[0] + panel[2] - TAB_INSET;
    let top = panel[1] + panel[3] - TAB_STACK;
    std::array::from_fn(|i| [x, top + TAB[1] * i as f32, TAB[0], TAB[1]])
}

/// The tab `index` of `panel`, `None` past the three.
pub fn tab_rect(index: usize, panel: [f32; 4]) -> Option<[f32; 4]> {
    tab_rects(panel).get(index).copied()
}

/// The tab under `at` (the screen's mouse), if any. Upstream's box is the tab
/// inset by 3 across and 2 down, 24 by 22: `isHovering(x + 3, y + 2, 24, 22)`.
pub fn tab_at(panel: [f32; 4], at: [f32; 2]) -> Option<GridType> {
    tab_rects(panel)
        .into_iter()
        .position(|[x, y, _, _]| inside([x + 3.0, y + 2.0, 24.0, 22.0], at))
        .and_then(|index| GridType::ALL.get(index).copied())
}

/// The item ids this port adds to the creative tab `tab`: both grids in the
/// parent's tab, nothing in any other tab (vanilla's or another mod's).
pub fn creative_tab_entries(tab: &str) -> &'static [&'static str] {
    if tab == CREATIVE_TAB {
        &CREATIVE_TAB_ITEMS
    } else {
        &[]
    }
}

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

/// Whether the active model draws: the item is bound to a grid, which is
/// upstream's `network_bound_active` in this port's terms.
pub fn model_active(link: Option<&Link>) -> bool {
    link.is_some()
}

/// What one hand holds, as the open key's rule sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Holding {
    /// A wireless universal grid (either variant).
    Grid,
    /// Anything else, or nothing.
    Other,
}

/// The hand the open key acts on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenHand {
    /// The main hand (the selected hotbar slot).
    Main,
    /// The off hand.
    Off,
}

/// Which hand the open key opens from: the main hand's grid first, then the
/// off hand's, `None` when neither holds one.
pub fn key_hand(main: Holding, off: Holding) -> Option<OpenHand> {
    match (main, off) {
        (Holding::Grid, _) => Some(OpenHand::Main),
        (Holding::Other, Holding::Grid) => Some(OpenHand::Off),
        (Holding::Other, Holding::Other) => None,
    }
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
    fn the_bound_item_draws_the_active_model() {
        let link = Link::new("minecraft:the_end", [43, 64, 0]);
        assert!(
            model_active(Some(&link)),
            "a bound stack draws the active model"
        );
        assert!(
            !model_active(None),
            "an unbound stack draws the inactive model"
        );
    }

    #[test]
    fn the_parent_tab_lists_both_grids() {
        assert_eq!(
            creative_tab_entries(CREATIVE_TAB),
            CREATIVE_TAB_ITEMS.as_slice(),
            "the parent tab lists both grids, in order"
        );
        for other in [
            "minecraft:ingredients",
            "refinedstorage:other",
            "universalgrid:own",
            "",
        ] {
            assert!(
                creative_tab_entries(other).is_empty(),
                "listed in {other:?}"
            );
        }
    }

    #[test]
    fn the_open_key_prefers_the_main_hand_then_the_off_hand() {
        use Holding::{Grid, Other};
        assert_eq!(
            key_hand(Grid, Grid),
            Some(OpenHand::Main),
            "the main hand's grid wins when both hands hold one"
        );
        assert_eq!(
            key_hand(Other, Grid),
            Some(OpenHand::Off),
            "the off hand opens when the main hand holds something else"
        );
        assert_eq!(key_hand(Grid, Other), Some(OpenHand::Main));
        assert_eq!(
            key_hand(Other, Other),
            None,
            "neither hand holds a grid: nothing opens"
        );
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

    #[test]
    fn the_selector_opens_only_the_shipped_grid() {
        let opens: Vec<GridType> = GridType::ALL
            .into_iter()
            .filter(|grid| grid.parent().is_none())
            .collect();
        assert_eq!(
            opens,
            vec![GridType::Wireless],
            "only the shipped grid can open"
        );
        assert_eq!(
            GridType::Crafting.parent(),
            Some("refinedstorage_quartz_arsenal:wireless_crafting_grid"),
            "the crafting entry names its inert parent"
        );
        assert_eq!(
            GridType::Monitor.parent(),
            Some("refinedstorage:wireless_autocrafting_monitor"),
            "the monitor entry names its absent parent"
        );
        for grid in GridType::ALL {
            assert!(!grid.label().is_empty(), "{grid:?} has no label");
        }
    }

    #[test]
    fn every_entry_has_a_payload_byte() {
        for (index, grid) in GridType::ALL.into_iter().enumerate() {
            assert_eq!(usize::from(grid.index()), index);
            assert_eq!(GridType::from_index(grid.index()), Some(grid));
        }
        assert_eq!(GridType::from_index(3), None, "past the three entries");
    }

    #[test]
    fn the_selector_entries_hit_test_where_they_are() {
        let gui = [427.0, 240.0];
        for grid in GridType::ALL {
            let index = usize::from(grid.index());
            let rect = entry_rect(index, gui).expect("three entries");
            let centre = [rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0];
            assert_eq!(entry_at(gui, centre), Some(grid), "{grid:?} at {centre:?}");
        }
        assert_eq!(
            entry_at(gui, [213.5, 120.0]),
            None,
            "the ring's middle is no entry"
        );
        assert_eq!(entry_at(gui, [0.0, 0.0]), None, "a corner is no entry");
        assert_eq!(entry_rect(3, gui), None, "there are three entries");
    }

    #[test]
    fn the_entries_do_not_overlap() {
        // The smallest GUI scale the window might use.
        let gui = [320.0, 200.0];
        let rects = entry_rects(gui);
        for (index, a) in rects.iter().enumerate() {
            for b in &rects[index + 1..] {
                let x = (a[0] + a[2]).min(b[0] + b[2]) - a[0].max(b[0]);
                let y = (a[1] + a[3]).min(b[1] + b[3]) - a[1].max(b[1]);
                assert!(x <= 0.0 || y <= 0.0, "{a:?} overlaps {b:?}");
            }
        }
    }

    #[test]
    fn the_entries_draw_the_jars_tab_sprites() {
        for grid in GridType::ALL {
            assert_eq!(
                grid.tab_sprite(false),
                SPRITE_UNSELECTED,
                "{grid:?} not under the mouse"
            );
        }
        assert_eq!(GridType::Wireless.tab_sprite(true), SPRITE_SELECTED);
        assert_eq!(GridType::Crafting.tab_sprite(true), SPRITE_SELECTED);
        assert_eq!(
            GridType::Monitor.tab_sprite(true),
            SPRITE_SELECTED_BOTTOM,
            "the last entry is upstream's bottom tab"
        );
        assert_ne!(SPRITE_SELECTED, SPRITE_SELECTED_BOTTOM);
        for sprite in [SPRITE_SELECTED, SPRITE_SELECTED_BOTTOM, SPRITE_UNSELECTED] {
            assert!(
                sprite.starts_with("universalgrid:gui/sprites/"),
                "{sprite} is not this mod's GUI sprite"
            );
        }
    }

    #[test]
    fn the_tab_strip_sits_at_the_screens_right_edge() {
        let panel = [10.0, 20.0, 176.0, 222.0];
        assert_eq!(
            tab_rects(panel),
            [
                [165.0, 164.0, 32.0, 26.0],
                [165.0, 190.0, 32.0, 26.0],
                [165.0, 216.0, 32.0, 26.0],
            ],
            "the three tabs stack at the panel's right edge, top to bottom"
        );
        let wide = tab_rects([0.0, 0.0, 300.0, 240.0]);
        assert_eq!(
            wide[0][0], 279.0,
            "the strip follows the panel's right edge"
        );
        assert_eq!(
            wide[2][1] + wide[2][3],
            240.0,
            "the last tab ends at its bottom"
        );
        assert_eq!(tab_rect(3, panel), None, "there are three tabs");
    }

    #[test]
    fn the_tab_strip_hit_tests_upstreams_box() {
        let panel = [10.0, 20.0, 176.0, 222.0];
        for grid in GridType::ALL {
            let rect = tab_rect(usize::from(grid.index()), panel).expect("three tabs");
            let centre = [rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0];
            assert_eq!(tab_at(panel, centre), Some(grid), "{grid:?} at {centre:?}");
        }
        let first = tab_rect(0, panel).expect("three tabs");
        assert_eq!(
            tab_at(panel, [first[0] + 1.0, first[1] + 1.0]),
            None,
            "outside upstream's inset box"
        );
        assert_eq!(tab_at(panel, [0.0, 0.0]), None, "a corner is no tab");
    }

    #[test]
    fn the_strip_draws_the_selected_types_tab() {
        for selected in GridType::ALL {
            for grid in GridType::ALL {
                let want = if grid != selected {
                    SPRITE_UNSELECTED
                } else if grid == GridType::Monitor {
                    SPRITE_SELECTED_BOTTOM
                } else {
                    SPRITE_SELECTED
                };
                assert_eq!(
                    grid.strip_sprite(selected),
                    want,
                    "{grid:?} with {selected:?} selected"
                );
            }
        }
    }

    #[test]
    fn every_tab_has_an_icon() {
        assert_eq!(GridType::Wireless.icon(), "minecraft:chest");
        assert_eq!(GridType::Crafting.icon(), "minecraft:crafting_table");
        assert_eq!(GridType::Monitor.icon(), "refinedstorage:storage_monitor");
        for grid in GridType::ALL {
            assert!(grid.icon().contains(':'), "{grid:?}'s icon is not an id");
        }
    }

    #[test]
    fn the_tab_strip_is_the_parent_grid_screen() {
        for title in [
            "Grid",
            "White Grid",
            "Crafting Grid",
            "block.refinedstorage.grid",
            "block.refinedstorage.white_grid",
        ] {
            assert!(
                parent_grid_screen(Some(PARENT_GRID_MENU), Some(title)),
                "{title}"
            );
        }
        for (menu, title) in [
            (Some(PARENT_GRID_MENU), Some("Chest")),
            (Some(PARENT_GRID_MENU), Some("block.minecraft.chest")),
            (Some("minecraft:generic_9x3"), Some("Grid")),
            (None, Some("Grid")),
            (Some(PARENT_GRID_MENU), None),
        ] {
            assert!(!parent_grid_screen(menu, title), "{menu:?} {title:?}");
        }
    }
}
