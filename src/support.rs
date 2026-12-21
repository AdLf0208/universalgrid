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
use std::sync::{Arc, Mutex, OnceLock};

use mod_api::{
    self, BlockEntityRef, BlockKey, BuildCreativeModeTabContentsEvent, ClientHost, Command,
    CommandArgumentValue, CommandSource, ComponentId, ComponentTypesEvent, EnergyHandler, Flow,
    Hand, Host, HostSide, HostTransaction, IPayloadContext, IPayloadHandler, ITEM_ENERGY,
    InteractionResult, ItemComponentEnergy, ItemKey, ItemModelPropertyEvent, ItemPart,
    ItemResource, ItemStack, KeyRegistration, LevelTickPostEvent, MenuClickedEvent,
    MenuClosedEvent, MenuReplace, PayloadBytes, PayloadHandleError, PayloadId, PlayerRef,
    RegisterCommandsEvent, Registrar, RightClickBlockEvent, RunModCommandEvent,
    ScreenMouseButtonPressedPreEvent, ScreenRenderPostEvent, ServerHost, Tag, Text, TooltipEvent,
    UseItemEvent,
};

use crate::runtime::{self, Link, Refusal};

/// The item this mod exists for.
const ITEM: &str = runtime::WIRELESS;
/// The creative variant: never spends energy.
const CREATIVE: &str = runtime::WIRELESS_CREATIVE;
/// The component that remembers the bound grid, a string `<dimension>@<x>,<y>,<z>`.
const LINK: &str = "universalgrid:link";
/// The component the buffer lives in, an int (`ItemComponentEnergy`).
const ENERGY: &str = "universalgrid:energy";

/// The block the item binds to, as the parent port declares it.
const GRID_BLOCK: &str = "refinedstorage:grid";

/// The mod id the open key mapping is owned by (the package id).
const MOD_ID: &str = "universalgrid";

/// The open mapping's default key. The jar's own default is Java code this
/// port does not read; `J` is bound by no vanilla mapping at this pin.
const OPEN_KEY: &str = "key.keyboard.j";

/// The switch mapping's default key, for the same reason; `K` is unbound.
const SWITCH_KEY: &str = "key.keyboard.k";

/// The `ScreenView.id` every mod's own screen reports.
const MOD_SCREEN: &str = "mod";

/// The selector's dim backdrop over the world.
const BACKDROP: u32 = 0xC0_10_10_14;
/// An entry's box.
const ENTRY_BG: u32 = 0xFF_33_33_3D;
/// The entry under the mouse.
const ENTRY_HOVER: u32 = 0xFF_55_55_66;
/// An entry's label and the hint line.
const LABEL: u32 = 0xFF_FF_FF_FF;
/// A blocked entry's parent id.
const BLOCKED: u32 = 0xFF_FF_70_70;
/// The title.
const HEADING: u32 = 0xFF_FF_D4_60;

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
    /// The tab strip's icons, in [`runtime::GridType::ALL`] order.
    icons: [ItemKey; 3],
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
        icons: runtime::GridType::ALL.map(|grid| registrar.item_key(grid.icon())),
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
    // Upstream's `KeyMappings`: the open key is a Controls entry, and the
    // press asks the server to open the held grid's view. The label is the
    // jar's carried translation key.
    registrar.register_key_mapping(
        KeyRegistration::new(runtime::KEY_OPEN, OPEN_KEY)
            .label("key.universalgrid.open_wireless_universal_grid"),
    );
    // The switch key opens the type selector (the jar's radial menu).
    registrar.register_key_mapping(
        KeyRegistration::new(runtime::KEY_SWITCH, SWITCH_KEY)
            .label("key.universalgrid.switch_wireless_universal_grid_type"),
    );
    // The key's server side: a negotiated play payload this mod owns, carrying no
    // data (the server reads the held stack). Registered through the payload
    // event, not as a raw channel: a raw channel is absent from the negotiation
    // offer, so the client's send to it would answer UnsupportedPeer.
    registrar.payload_handlers().registrar("1").play_to_server(
        PayloadId(runtime::PAYLOAD_OPEN.to_owned()),
        Arc::new(OpenPayload),
    );
    // The selector's choice: one byte, the grid type's index.
    registrar.payload_handlers().registrar("1").play_to_server(
        PayloadId(runtime::PAYLOAD_SELECT.to_owned()),
        Arc::new(SelectPayload),
    );
}

pub(crate) fn register_component_types(event: &mut ComponentTypesEvent<'_>) {
    event.types.push(LINK.to_owned());
    event.types.push(ENERGY.to_owned());
}

// --- the items -------------------------------------------------------------

/// The conditional item model property the carried models select on: the
/// active model for a bound stack, the inactive one otherwise. Upstream selects
/// on the parent's `refinedstorage:network_bound_active`, which the parent never
/// registers; the pin's hook is the registration for a mod's own property, so
/// this port answers `universalgrid:bound` from the link it already stores.
pub(crate) fn on_item_model_property(event: &mut ItemModelPropertyEvent<'_>) {
    if event.property != runtime::MODEL_PROPERTY {
        return;
    }
    event.value = runtime::model_active(link_of(event.stack).as_ref());
}

/// The creative tab's stacks: both grids go into the parent's tab, in order,
/// as the tabs' contents are built. The hook is asked for every item tab, so
/// the tab id decides; another mod's tab is a plain `<mod id>:<name>` string.
pub(crate) fn on_build_creative_mode_tab_contents(
    event: &mut BuildCreativeModeTabContentsEvent<'_>,
) {
    let keys = keys();
    for id in runtime::creative_tab_entries(event.tab) {
        let key = if *id == runtime::WIRELESS {
            keys.normal
        } else if *id == runtime::WIRELESS_CREATIVE {
            keys.creative
        } else {
            continue;
        };
        event.items.push(ItemStack::of(key));
    }
}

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

// --- the open key ----------------------------------------------------------

/// The stack in `hand`, for the key's hand rule.
fn hand_stack(host: &dyn ServerHost, player: &PlayerRef, hand: Hand) -> Option<ItemStack> {
    stack_at(player, host, hand_slot(player, host, hand)?)
}

/// One client tick: a click of either mapping acts. The open mapping asks the
/// server to open the held grid's view; the switch mapping opens this mod's own
/// type selector, and a choice made there last tick is sent now (the screen
/// hooks are read-only, so they only record it). The parent grid screen's tab
/// strip records its clicks the same way. The stack is the server's, so the
/// client only asks. `consume_click` takes the click the control socket's
/// `key` and the window's press both set (`KeyMapping.click`); the physical-key
/// hook would not hear the socket, so it is not the path used here. Behind a
/// screen there is no click to take, which is the same rule the game applies.
pub(crate) fn on_client_tick_post(host: &mut dyn ClientHost) {
    // The recorded choice is answered even while a screen is open (and
    // `playing` is false then): it closes the selector and goes out.
    if let Some((grid, from_selector)) = with_pending(Option::take) {
        // A blocked entry keeps the selector up (its refusal is chat behind the
        // screen); an openable one closes it: the menu replaces it. The parent
        // screen's strip closes nothing - it is not this mod's screen.
        if from_selector && grid.parent().is_none() {
            host.mod_screen_close(MOD_ID);
        }
        let id = PayloadId(runtime::PAYLOAD_SELECT.to_owned());
        if let Err(error) = host.send_payload_to_server(&id, PayloadBytes(vec![grid.index()])) {
            let line = format!("The grid type could not reach the server ({error:?}).");
            let _ = host.chat_line(Text::literal(line));
        }
    }
    if !host.playing() {
        return;
    }
    if host.consume_click(MOD_ID, runtime::KEY_SWITCH) {
        // The selector is this mod's own screen; the game refuses it over another.
        host.mod_screen_open(MOD_ID);
    }
    if !host.consume_click(MOD_ID, runtime::KEY_OPEN) {
        return;
    }
    let id = PayloadId(runtime::PAYLOAD_OPEN.to_owned());
    if let Err(error) = host.send_payload_to_server(&id, PayloadBytes(Vec::new())) {
        let line = format!("The open key could not reach the server ({error:?}).");
        let _ = host.chat_line(Text::literal(line));
    }
}

/// The choice a click recorded, waiting for the next client tick to send it:
/// the type, and whether the selector recorded it (only that screen closes) or
/// the parent screen's tab strip did.
static PENDING: Mutex<Option<(runtime::GridType, bool)>> = Mutex::new(None);

fn with_pending<R>(f: impl FnOnce(&mut Option<(runtime::GridType, bool)>) -> R) -> R {
    let mut guard = PENDING
        .lock()
        .expect("the selector's pending choice lock is held for one call");
    f(&mut guard)
}

/// The selected grid type of the parent screen's tab strip. Upstream keeps it
/// in the mod's config file; this port keeps it for the session, and the
/// radial selector (hover-driven) does not share it.
static SELECTED: Mutex<runtime::GridType> = Mutex::new(runtime::GridType::Wireless);

fn selected() -> runtime::GridType {
    *SELECTED
        .lock()
        .expect("the tab strip's selection lock is held for one call")
}

fn set_selected(grid: runtime::GridType) {
    let mut selected = SELECTED
        .lock()
        .expect("the tab strip's selection lock is held for one call");
    *selected = grid;
}

// --- the selector screen ----------------------------------------------------

/// The selector's own drawing: the three grid types on a ring, each blocked
/// entry naming the parent item it needs. Only over this mod's own screen.
pub(crate) fn on_screen_render_post(host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
    let title = event.screen.title.map(Text::plain);
    if runtime::parent_grid_screen(event.screen.menu, title.as_deref()) {
        let panel = event.screen.rect;
        let chosen = selected();
        let keys = keys();
        let draw = &mut *event.draw;
        for grid in runtime::GridType::ALL {
            let index = usize::from(grid.index());
            let Some([x, y, width, height]) = runtime::tab_rect(index, panel) else {
                continue;
            };
            draw.sprite(
                grid.strip_sprite(chosen),
                [0.0, 0.0, width, height],
                [x, y, width, height],
                None,
            );
            draw.item(keys.icons[index], [x + 9.0, y + 5.0], 16.0);
        }
        return;
    }
    if event.screen.id != MOD_SCREEN || host.mod_screen() != Some(MOD_ID) {
        return;
    }
    let rect = event.screen.rect;
    let gui = [rect[2], rect[3]];
    let mouse = event.screen.mouse;
    let draw = &mut *event.draw;
    draw.fill(rect, BACKDROP);
    let title = "Universal Grid type";
    let width = draw.text_width(title);
    draw.text(
        title,
        [gui[0] / 2.0 - width / 2.0, gui[1] / 2.0 - 116.0],
        HEADING,
        true,
    );
    let hovered = runtime::entry_at(gui, mouse);
    for grid in runtime::GridType::ALL {
        let Some(entry) = runtime::entry_rect(usize::from(grid.index()), gui) else {
            continue;
        };
        let selected = hovered == Some(grid);
        // The jar's tab sprite for this entry, as upstream draws its tabs; the
        // plain box stays as the fallback when the sprite is not in the atlas
        // (so a missing asset shows as the old screen, never as nothing).
        let [width, height] = runtime::TAB;
        if !draw.sprite(
            grid.tab_sprite(selected),
            [0.0, 0.0, width, height],
            entry,
            None,
        ) {
            draw.fill(entry, if selected { ENTRY_HOVER } else { ENTRY_BG });
        }
        let label = grid.label();
        let width = draw.text_width(label);
        draw.text(
            label,
            [entry[0] + (entry[2] - width) / 2.0, entry[1] + 7.0],
            LABEL,
            true,
        );
        if let Some(parent) = grid.parent() {
            let width = draw.text_width(parent);
            draw.text(
                parent,
                [
                    entry[0] + (entry[2] - width) / 2.0,
                    entry[1] + entry[3] + 3.0,
                ],
                BLOCKED,
                false,
            );
        }
    }
    let hint = "Click a type. Escape closes.";
    let width = draw.text_width(hint);
    draw.text(
        hint,
        [gui[0] / 2.0 - width / 2.0, gui[1] / 2.0 + 120.0],
        LABEL,
        false,
    );
}

/// A click on the selector records the entry; the next tick closes the screen
/// and sends the choice. The hook is read-only, so it cannot act itself.
pub(crate) fn on_screen_mouse_button_pressed_pre(
    host: &dyn ClientHost,
    event: &mut ScreenMouseButtonPressedPreEvent<'_>,
) -> Flow {
    let title = event.screen.title.map(Text::plain);
    if runtime::parent_grid_screen(event.screen.menu, title.as_deref()) {
        if event.button != 0 {
            return Flow::Continue;
        }
        if let Some(grid) = runtime::tab_at(event.screen.rect, event.screen.mouse) {
            set_selected(grid);
            with_pending(|pending| *pending = Some((grid, false)));
            return Flow::Cancel;
        }
        return Flow::Continue;
    }
    if event.screen.id != MOD_SCREEN || host.mod_screen() != Some(MOD_ID) || event.button != 0 {
        return Flow::Continue;
    }
    let gui = [event.screen.rect[2], event.screen.rect[3]];
    let Some(grid) = runtime::entry_at(gui, event.screen.mouse) else {
        return Flow::Continue;
    };
    with_pending(|pending| *pending = Some((grid, true)));
    Flow::Cancel
}

/// The open key's server side: open the view of whichever hand holds a grid.
struct OpenPayload;

impl IPayloadHandler for OpenPayload {
    fn handle(
        &self,
        _payload: PayloadBytes,
        context: &mut dyn IPayloadContext,
    ) -> Result<(), PayloadHandleError> {
        let Ok(player) = context.player() else {
            return Ok(());
        };
        let uuid = player.uuid();
        let Ok(host) = context.server_host() else {
            return Ok(());
        };
        open_held(host, uuid);
        Ok(())
    }
}

/// The selector's server side: the chosen type opens its grid, or says which
/// parent item the pack does not ship.
struct SelectPayload;

impl IPayloadHandler for SelectPayload {
    fn handle(
        &self,
        payload: PayloadBytes,
        context: &mut dyn IPayloadContext,
    ) -> Result<(), PayloadHandleError> {
        let Ok(player) = context.player() else {
            return Ok(());
        };
        let uuid = player.uuid();
        let Ok(host) = context.server_host() else {
            return Ok(());
        };
        let Some(grid) = payload
            .0
            .first()
            .copied()
            .and_then(runtime::GridType::from_index)
        else {
            tell(host, uuid, "The universal grid sent an unknown grid type.");
            return Ok(());
        };
        match grid.parent() {
            Some(parent) => tell(
                host,
                uuid,
                &format!(
                    "The {} needs {parent}, which this pack does not ship.",
                    grid.label()
                ),
            ),
            None => open_held(host, uuid),
        }
        Ok(())
    }
}

/// Open the view of whichever hand holds a grid, or tell the player why not.
fn open_held(host: &mut dyn ServerHost, uuid: u128) {
    let Some(player) = host.player(uuid) else {
        return;
    };
    let main = hand_stack(&*host, &player, Hand::Main);
    let off = hand_stack(&*host, &player, Hand::Off);
    let holding = |stack: Option<&ItemStack>| match stack.map(ItemStack::item) {
        Some(item) if grade_of(item).is_some() => runtime::Holding::Grid,
        _ => runtime::Holding::Other,
    };
    match runtime::key_hand(holding(main.as_ref()), holding(off.as_ref())) {
        Some(runtime::OpenHand::Main) => open_or_tell(host, uuid, Hand::Main),
        Some(runtime::OpenHand::Off) => open_or_tell(host, uuid, Hand::Off),
        None => tell(host, uuid, "Hold a Wireless Universal Grid to open it."),
    }
}

/// Open `hand`'s bound view, or tell the player why not.
fn open_or_tell(host: &mut dyn ServerHost, uuid: u128, hand: Hand) {
    match open(host, uuid, hand) {
        Ok(()) => {}
        Err(refusal) => tell(host, uuid, &refusal.message()),
    }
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
