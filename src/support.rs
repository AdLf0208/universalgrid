//! The game glue: the two items' Parts, the bound-grid component, the open view,
//! the network transfers and the commands.
//!
//! Every rule lives in [`crate::runtime`]; this module only reads the game, calls
//! it and writes the result back. The view is a *native* chest menu (`open_menu`):
//! it stays open at any distance, unlike a block-entity menu, whose vanilla
//! `stillValid` closes once the player walks away. The grid block entity is the
//! storage — the Refined Storage port's grid tick keeps its 54 slots showing the
//! network — so withdraw/deposit write those slots and let the grid's own tick
//! take the items off or put them on the network.
//!
//! The item's own components are read and written on the stack, then the stack is
//! put back in its inventory slot (`set_inventory_slot`). `ItemComponentHandler`'s
//! exchange moves a hand stack out and back, which the command and menu contexts
//! do not carry through at this pin (measured: a hand write added the changed
//! stack instead of replacing it, leaving two). The same rewrite is why the item
//! works in either hand: the main hand's slot is the selected one, the off hand's
//! is 40.
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use mod_api::{
    self, BlockEntityRef, BlockKey, Command, CommandArgumentValue, CommandSource, ComponentId,
    ComponentTypesEvent, EnergyHandler, Flow, Hand, Host, HostSide, HostTransaction, ITEM_ENERGY,
    InteractionResult, ItemComponentEnergy, ItemKey, ItemPart, ItemResource, ItemStack,
    LevelTickPostEvent, MenuClickedEvent, MenuClosedEvent, MenuReplace, PlayerRef,
    RegisterCommandsEvent, Registrar, RightClickBlockEvent, RunModCommandEvent, ServerHost, Tag,
    Text, TooltipEvent, UseItemEvent,
};

use crate::runtime::{self, Link, Refusal};

/// The item this mod exists for.
const ITEM: &str = "universalgrid:wireless_universal_grid";
/// The creative variant: never spends energy.
const CREATIVE: &str = "universalgrid:creative_wireless_universal_grid";
/// The component that remembers the bound grid, a string `<dimension>@<x>,<y>,<z>`.
const LINK: &str = "universalgrid:link";
/// The component the buffer lives in, an int (`ItemComponentEnergy`).
const ENERGY: &str = "universalgrid:energy";

/// The block the item binds to, as the parent port declares it.
const GRID_BLOCK: &str = "refinedstorage:grid";

/// The off hand's inventory number (`Inventory`'s 40; `ItemPlace` calls it -106).
const OFF_HAND: u32 = 40;

fn link_component() -> ComponentId {
    ComponentId::new(LINK).expect("`universalgrid:link` is a namespaced component id")
}

fn energy_component() -> ComponentId {
    ComponentId::new(ENERGY).expect("`universalgrid:energy` is a namespaced component id")
}

/// The two item keys, resolved once at registration.
#[derive(Clone, Copy)]
struct Keys {
    normal: ItemKey,
    creative: ItemKey,
    grid: BlockKey,
}

static KEYS: OnceLock<Keys> = OnceLock::new();

fn keys() -> Keys {
    *KEYS.get().expect("registration runs before every hook")
}

/// Which of the two items a stack is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Grade {
    Normal,
    Creative,
}

impl Grade {
    fn is_creative(self) -> bool {
        self == Self::Creative
    }
}

fn grade_of(item: ItemKey) -> Option<Grade> {
    let keys = keys();
    if item == keys.normal {
        Some(Grade::Normal)
    } else if item == keys.creative {
        Some(Grade::Creative)
    } else {
        None
    }
}

// --- registration ----------------------------------------------------------

pub(crate) fn register(registrar: &mut dyn Registrar) {
    let keys = Keys {
        normal: registrar.item_key(ITEM),
        creative: registrar.item_key(CREATIVE),
        grid: registrar.block_key(GRID_BLOCK),
    };
    let _ = KEYS.set(keys);
    for (id, key) in [(ITEM, keys.normal), (CREATIVE, keys.creative)] {
        registrar.item_part(key, GridItem);
        // The item's own FE buffer (`Capabilities.Energy.ITEM`), the int under
        // `universalgrid:energy`: upstream's 1,000 FE, filled and drained whole.
        // Other mods' chargers reach it here; this mod edits the stack directly.
        registrar.item_capability(&ITEM_ENERGY, id, |_, place| {
            Some(Box::new(ItemComponentEnergy::new(
                place.clone(),
                energy_component(),
                runtime::CAPACITY,
                runtime::CAPACITY,
                runtime::CAPACITY,
            )) as Box<dyn EnergyHandler>)
        });
    }
}

pub(crate) fn register_component_types(event: &mut ComponentTypesEvent<'_>) {
    event.types.push(LINK.to_owned());
    event.types.push(ENERGY.to_owned());
}

// --- the items -------------------------------------------------------------

/// The Wireless Universal Grid's Part: use to open the bound grid's view, and
/// the tooltip that says what it is bound to.
pub(crate) struct GridItem;

#[mod_api::horizon_part]
impl ItemPart for GridItem {
    /// A right click in the air opens the bound grid's network view from any
    /// distance. Both sides answer `Consume`: the open is the server's.
    fn use_item(
        &self,
        host: HostSide<'_>,
        event: &mut UseItemEvent<'_>,
    ) -> Option<InteractionResult> {
        let HostSide::Server(host) = host else {
            return Some(InteractionResult::Consume);
        };
        grade_of(event.stack.item())?;
        match open(host, event.player, event.hand) {
            Ok(()) => {}
            Err(refusal) => tell(host, event.player, &refusal.message()),
        }
        Some(InteractionResult::Consume)
    }

    /// What the item is: the bound grid and the buffer, read off the stack.
    fn tooltip(&self, _host: &dyn mod_api::ClientHost, event: &mut TooltipEvent<'_>) {
        let Some(grade) = grade_of(event.stack.item()) else {
            return;
        };
        match link_of(event.stack) {
            Some(link) => event.lines.push((
                Text::literal(format!("Bound to {}", link.text())),
                0xFF80_8080,
            )),
            None => event.lines.push((
                Text::literal("Unbound: use it on a Refined Storage grid"),
                0xFF80_8080,
            )),
        }
        let energy = energy_of(event.stack);
        let line = if grade.is_creative() {
            format!(
                "Creative: no energy needed ({energy}/{} FE)",
                runtime::CAPACITY
            )
        } else {
            format!("Energy: {energy}/{} FE", runtime::CAPACITY)
        };
        event.lines.push((Text::literal(line), 0xFF80_8080));
    }
}

// --- the hand's stack ------------------------------------------------------

/// The inventory number of the slot holding `hand`'s stack: the selected hotbar
/// slot for the main hand, 40 for the off hand.
fn hand_slot(player: &PlayerRef, host: &dyn ServerHost, hand: Hand) -> Option<u32> {
    match hand {
        Hand::Main => u32::try_from(player.selected_slot(host)?).ok(),
        Hand::Off => Some(OFF_HAND),
    }
}

/// The stack in inventory slot `slot`, if any.
fn stack_at(player: &PlayerRef, host: &dyn ServerHost, slot: u32) -> Option<ItemStack> {
    player
        .inventory_slots(host)?
        .into_iter()
        .find(|(at, _)| *at == slot)
        .map(|(_, stack)| stack)
}

/// Put `stack` back in inventory slot `slot`.
fn write_stack(
    host: &mut dyn ServerHost,
    player: &PlayerRef,
    slot: u32,
    stack: &ItemStack,
) -> bool {
    player
        .set_inventory_slot(host, slot, Some(stack.clone()))
        .is_ok()
}

/// The bound grid on `stack`.
fn link_of(stack: &ItemStack) -> Option<Link> {
    match stack.components()?.as_nbt().get(&LINK.into()) {
        Some(Tag::String(text)) => Link::parse(&text.to_string_lossy()),
        _ => None,
    }
}

/// `stack` with the link set (one item; ours never stack).
fn with_link(host: &dyn Host, stack: &ItemStack, link: &Link) -> Option<ItemStack> {
    let text = link.text();
    let value = Tag::String(text.as_str().into());
    ItemResource::of(stack)
        .with_component(host, &link_component(), value)
        .ok()
        .map(|resource| resource.as_stack().clone())
}

/// The buffer on `stack`, 0 when absent.
fn energy_of(stack: &ItemStack) -> u32 {
    match stack
        .components()
        .and_then(|components| components.as_nbt().get(&ENERGY.into()))
    {
        Some(Tag::Int(energy)) => u32::try_from(*energy).unwrap_or(0),
        _ => 0,
    }
}

/// `stack` with the buffer set.
fn with_energy(host: &dyn Host, stack: &ItemStack, energy: u32) -> Option<ItemStack> {
    let value = Tag::Int(i32::try_from(energy).unwrap_or(i32::MAX));
    ItemResource::of(stack)
        .with_component(host, &energy_component(), value)
        .ok()
        .map(|resource| resource.as_stack().clone())
}

// --- binding ---------------------------------------------------------------

/// A right click with the item on a Refined Storage grid binds it; the click is
/// the item's, so the grid's own menu does not open behind it.
pub(crate) fn on_right_click_block(
    host: HostSide<'_>,
    event: &mut RightClickBlockEvent<'_>,
) -> Flow {
    let HostSide::Server(host) = host else {
        return Flow::Continue;
    };
    let Some(_) = event.click.stack else {
        return Flow::Continue;
    };
    let dimension = host.dimension().to_owned();
    let pos = event.click.pos;
    if !is_grid(&*host, &dimension, pos) {
        return Flow::Continue;
    }
    let Some(player) = host.player(event.click.player) else {
        return Flow::Continue;
    };
    let Some(slot) = hand_slot(&player, &*host, event.click.hand) else {
        return Flow::Continue;
    };
    let Some(stack) = stack_at(&player, &*host, slot) else {
        return Flow::Continue;
    };
    if grade_of(stack.item()).is_none() {
        return Flow::Continue;
    }
    let link = Link::new(&dimension, pos);
    let bound = with_link(&*host, &stack, &link)
        .filter(|changed| write_stack(host, &player, slot, changed));
    match bound {
        Some(_) => tell(
            host,
            event.click.player,
            &format!("universalgrid: bound {}", link.text()),
        ),
        None => tell(
            host,
            event.click.player,
            "The universal grid could not be linked.",
        ),
    }
    Flow::Cancel
}

/// Whether the block at `pos` in `dimension` is the parent's grid block.
fn is_grid(host: &dyn Host, dimension: &str, pos: [i32; 3]) -> bool {
    let Some(level) = host.level(dimension) else {
        return false;
    };
    if !level.is_loaded(host, pos) {
        return false;
    }
    level.block(host, pos) == Some(keys().grid)
}

// --- the open view ---------------------------------------------------------

/// One player's open view: whose it is, what grid it shows, which stack pays and
/// what it last sent.
#[derive(Clone)]
struct Open {
    uuid: u128,
    dimension: String,
    pos: [i32; 3],
    slot: u32,
    items: Vec<Option<ItemStack>>,
}

static OPEN: Mutex<Option<HashMap<i32, Open>>> = Mutex::new(None);

fn with_open<R>(f: impl FnOnce(&mut HashMap<i32, Open>) -> R) -> R {
    let mut guard = OPEN
        .lock()
        .expect("the view table lock is held for one call");
    f(guard.get_or_insert_with(HashMap::new))
}

fn open_view(window: i32) -> Option<Open> {
    with_open(|views| views.get(&window).cloned())
}

/// Open the bound grid's network view for `player`, paying the open cost.
fn open(host: &mut dyn ServerHost, uuid: u128, hand: Hand) -> Result<(), Refusal> {
    let player = host.player(uuid).ok_or(Refusal::NotHeld)?;
    let slot = hand_slot(&player, &*host, hand).ok_or(Refusal::NotHeld)?;
    let stack = stack_at(&player, &*host, slot).ok_or(Refusal::NotHeld)?;
    let grade = grade_of(stack.item()).ok_or(Refusal::NotHeld)?;
    let link = link_of(&stack).ok_or(Refusal::Unbound)?;
    let dimension = host.dimension().to_owned();
    if link.dimension != dimension {
        return Err(Refusal::OtherDimension);
    }
    if !is_grid(&*host, &dimension, link.pos) {
        return Err(Refusal::GridGone);
    }
    let level = host.level(&dimension).ok_or(Refusal::GridGone)?;
    let entity = host
        .block_entity(level, link.pos)
        .ok_or(Refusal::GridGone)?;
    // The pure rule decides before anything is opened or spent.
    runtime::spend(energy_of(&stack), runtime::OPEN_COST, grade.is_creative())?;
    let items = view(host, &entity);
    let window = host
        .open_menu(
            uuid,
            runtime::ROWS,
            Text::literal(runtime::TITLE),
            items.clone(),
            MenuReplace::CloseFirst,
        )
        .ok()
        .flatten()
        .ok_or(Refusal::GridGone)?;
    // The menu is up: take the open cost from the stack that is in the hand now.
    pay(host, &player, slot, runtime::OPEN_COST, grade)?;
    with_open(|views| {
        views.insert(
            window,
            Open {
                uuid,
                dimension,
                pos: link.pos,
                slot,
                items,
            },
        );
    });
    Ok(())
}

/// The 54 container slots of the grid block entity.
fn view(host: &dyn Host, entity: &BlockEntityRef) -> Vec<Option<ItemStack>> {
    (0..runtime::SLOTS)
        .map(|slot| entity.item_slot(host, slot as u32).ok().flatten())
        .collect()
}

/// The bound grid's block entity, when it is still the grid in this level.
fn grid_entity(host: &mut dyn ServerHost, open: &Open) -> Option<BlockEntityRef> {
    if host.dimension() != open.dimension {
        return None;
    }
    if !is_grid(&*host, &open.dimension, open.pos) {
        return None;
    }
    let level = host.level(&open.dimension)?;
    host.block_entity(level, open.pos)
}

// --- clicks ----------------------------------------------------------------

/// A click moves whole stacks: a view slot withdraws, an inventory slot deposits.
/// Every transfer costs Refined Storage's 5 FE off the stack that opened the view.
pub(crate) fn on_menu_clicked(host: &mut dyn ServerHost, event: &MenuClickedEvent) {
    let Some(open) = open_view(event.window) else {
        return;
    };
    if open.uuid != event.uuid {
        return;
    }
    let Some(entity) = grid_entity(host, &open) else {
        tell(host, event.uuid, &Refusal::GridGone.message());
        return;
    };
    let result = if (0..runtime::SLOTS as i32).contains(&event.slot) {
        withdraw(host, &open, &entity, event.slot as usize)
    } else if let Some(slot) = runtime::inventory_slot(event.slot) {
        deposit(host, &open, &entity, slot)
    } else {
        return;
    };
    if let Err(refusal) = result {
        tell(host, event.uuid, &refusal.message());
    }
}

fn withdraw(
    host: &mut dyn ServerHost,
    open: &Open,
    entity: &BlockEntityRef,
    slot: usize,
) -> Result<(), Refusal> {
    let stack = entity
        .item_slot(&*host, slot as u32)
        .ok()
        .flatten()
        .ok_or(Refusal::EmptySlot)?;
    charge(host, open, runtime::TRANSFER_COST)?;
    // Give first: `give_stack` never loses the stack (overflow drops at the
    // player's feet), so clearing the view slot afterwards cannot lose it.
    host.player(open.uuid)
        .ok_or(Refusal::NotHeld)?
        .give_stack(host, stack.clone())
        .map_err(|_| Refusal::NotHeld)?;
    let cleared = host
        .transaction(|host, tx| {
            Ok::<bool, std::convert::Infallible>(
                entity
                    .set_item_slot(host, tx, slot as u32, None)
                    .unwrap_or(false),
            )
        })
        .unwrap_or(false);
    if !cleared {
        // Put it back: the network must not lose what the player already holds.
        let _ = host.transaction(|host, tx| {
            Ok::<bool, std::convert::Infallible>(
                entity
                    .set_item_slot(host, tx, slot as u32, Some(stack))
                    .unwrap_or(false),
            )
        });
        return Err(Refusal::GridGone);
    }
    Ok(())
}

fn deposit(
    host: &mut dyn ServerHost,
    open: &Open,
    entity: &BlockEntityRef,
    slot: u32,
) -> Result<(), Refusal> {
    let player = host.player(open.uuid).ok_or(Refusal::NotHeld)?;
    let stack = stack_at(&player, &*host, slot).ok_or(Refusal::EmptySlot)?;
    let occupied: Vec<bool> = (0..runtime::SLOTS)
        .map(|slot| {
            entity
                .item_slot(&*host, slot as u32)
                .ok()
                .flatten()
                .is_some()
        })
        .collect();
    let target = runtime::first_free(&occupied).ok_or(Refusal::EmptySlot)?;
    charge(host, open, runtime::TRANSFER_COST)?;
    player
        .set_inventory_slot(host, slot, None)
        .map_err(|_| Refusal::NotHeld)?;
    let wrote = host
        .transaction(|host, tx| {
            Ok::<bool, std::convert::Infallible>(
                entity
                    .set_item_slot(host, tx, target as u32, Some(stack.clone()))
                    .unwrap_or(false),
            )
        })
        .unwrap_or(false);
    if !wrote {
        let _ = player.set_inventory_slot(host, slot, Some(stack));
        return Err(Refusal::GridGone);
    }
    Ok(())
}

/// Take `cost` off the stack that opened the view.
fn charge(host: &mut dyn ServerHost, open: &Open, cost: u32) -> Result<(), Refusal> {
    let player = host.player(open.uuid).ok_or(Refusal::NotHeld)?;
    let stack = stack_at(&player, &*host, open.slot).ok_or(Refusal::NotHeld)?;
    let grade = grade_of(stack.item()).ok_or(Refusal::NotHeld)?;
    if link_of(&stack).map(|link| link.pos) != Some(open.pos) {
        return Err(Refusal::NotHeld);
    }
    pay(host, &player, open.slot, cost, grade)
}

/// Spend `cost` and put the changed stack back in `slot`.
fn pay(
    host: &mut dyn ServerHost,
    player: &PlayerRef,
    slot: u32,
    cost: u32,
    grade: Grade,
) -> Result<(), Refusal> {
    let stack = stack_at(player, &*host, slot).ok_or(Refusal::NotHeld)?;
    let held = energy_of(&stack);
    let after = runtime::spend(held, cost, grade.is_creative())?;
    if after == held {
        return Ok(());
    }
    let changed = with_energy(&*host, &stack, after).ok_or(Refusal::NotHeld)?;
    if !write_stack(host, player, slot, &changed) {
        return Err(Refusal::NotHeld);
    }
    Ok(())
}

/// Forget a closed view.
pub(crate) fn on_menu_closed(_host: &mut dyn ServerHost, event: &mut MenuClosedEvent) {
    with_open(|views| {
        views.remove(&event.window);
    });
}

/// Each tick, push the grid's current 54 slots to every open view on this level,
/// so the view follows the network (the grid's own tick keeps those slots live).
pub(crate) fn on_level_tick_post(host: HostSide<'_>, _event: &mut LevelTickPostEvent) {
    let HostSide::Server(host) = host else {
        return;
    };
    let dimension = host.dimension().to_owned();
    let views: Vec<(i32, Open)> = with_open(|views| {
        views
            .iter()
            .filter(|(_, open)| open.dimension == dimension)
            .map(|(window, open)| (*window, open.clone()))
            .collect()
    });
    for (window, open) in views {
        let Some(entity) = grid_entity(host, &open) else {
            continue;
        };
        let items = view(&*host, &entity);
        if items == open.items {
            continue;
        }
        if host
            .menu_set_items(open.uuid, window, items.clone())
            .is_ok()
        {
            with_open(|views| {
                if let Some(entry) = views.get_mut(&window) {
                    entry.items = items;
                }
            });
        }
    }
}

// --- commands --------------------------------------------------------------

pub(crate) fn on_register_commands(event: &mut RegisterCommandsEvent<'_>) {
    event.commands.push(Command::new("universalgrid info"));
    event
        .commands
        .push(Command::op("universalgrid bind <pos:block_pos>", 2));
    event
        .commands
        .push(Command::op("universalgrid charge <amount:integer>", 2));
}

pub(crate) fn on_run_mod_command(
    host: &mut dyn ServerHost,
    event: &mut RunModCommandEvent<'_>,
) -> Flow {
    let literals: Vec<&str> = event.command.literals.iter().map(String::as_str).collect();
    let player = match event.source {
        CommandSource::Player { player, .. } => Some(player.uuid()),
        _ => None,
    };
    let pos = match event.command.argument("pos") {
        Some(CommandArgumentValue::BlockPos(pos)) => Some(*pos),
        _ => None,
    };
    let amount = match event.command.argument("amount") {
        Some(CommandArgumentValue::Integer(amount)) => Some(*amount),
        _ => None,
    };
    let line = match (literals.as_slice(), player, pos, amount) {
        (["universalgrid", "info"], Some(player), _, _) => info_line(host, player),
        (["universalgrid", "bind"], Some(player), Some(pos), _) => bind_line(host, player, pos),
        (["universalgrid", "charge"], Some(player), _, Some(amount)) => {
            charge_line(host, player, amount)
        }
        _ => "usage: /universalgrid info | bind <x y z> | charge <amount>".to_owned(),
    };
    let _ = host.commands().feedback(Text::literal(line));
    Flow::Cancel
}

/// The selected stack and its slot, for the commands.
fn held(host: &dyn ServerHost, player: &PlayerRef) -> Option<(u32, ItemStack)> {
    let slot = u32::try_from(player.selected_slot(host)?).ok()?;
    let stack = stack_at(player, host, slot)?;
    Some((slot, stack))
}

fn info_line(host: &mut dyn ServerHost, uuid: u128) -> String {
    let Some(player) = host.player(uuid) else {
        return "universalgrid: no player.".to_owned();
    };
    let Some((_slot, stack)) = held(&*host, &player) else {
        return "universalgrid: hold a Wireless Universal Grid.".to_owned();
    };
    let Some(grade) = grade_of(stack.item()) else {
        return "universalgrid: hold a Wireless Universal Grid.".to_owned();
    };
    runtime::info_line(
        link_of(&stack).as_ref(),
        energy_of(&stack),
        grade.is_creative(),
    )
}

fn bind_line(host: &mut dyn ServerHost, uuid: u128, pos: [i32; 3]) -> String {
    let Some(player) = host.player(uuid) else {
        return "universalgrid: no player.".to_owned();
    };
    let Some((slot, stack)) = held(&*host, &player) else {
        return "universalgrid: hold a Wireless Universal Grid.".to_owned();
    };
    if grade_of(stack.item()).is_none() {
        return "universalgrid: hold a Wireless Universal Grid.".to_owned();
    }
    let dimension = host.dimension().to_owned();
    if !is_grid(&*host, &dimension, pos) {
        return format!("universalgrid: no Refined Storage grid at {pos:?}.");
    }
    let link = Link::new(&dimension, pos);
    match with_link(&*host, &stack, &link)
        .filter(|changed| write_stack(host, &player, slot, changed))
    {
        Some(_) => format!("universalgrid: bound {}", link.text()),
        None => "universalgrid: the link could not be written.".to_owned(),
    }
}

fn charge_line(host: &mut dyn ServerHost, uuid: u128, amount: i32) -> String {
    let Some(player) = host.player(uuid) else {
        return "universalgrid: no player.".to_owned();
    };
    let Some((slot, stack)) = held(&*host, &player) else {
        return "universalgrid: hold a Wireless Universal Grid.".to_owned();
    };
    if grade_of(stack.item()).is_none() {
        return "universalgrid: hold a Wireless Universal Grid.".to_owned();
    }
    let target = u32::try_from(amount.clamp(0, runtime::CAPACITY as i32)).unwrap_or(0);
    match with_energy(&*host, &stack, target)
        .filter(|changed| write_stack(host, &player, slot, changed))
    {
        Some(_) => format!(
            "universalgrid: buffer set to {target}/{} FE",
            runtime::CAPACITY
        ),
        None => "universalgrid: the buffer could not be written.".to_owned(),
    }
}

fn tell(host: &mut dyn ServerHost, player: u128, line: &str) {
    if let Some(player) = host.player(player) {
        let _ = player.tell(host, Text::literal(line));
    }
}
