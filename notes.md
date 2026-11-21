# Universal Grid — port notes (first port, 0.2.0)

Ported from **Universal Grid 1.21.1-0.3.2** (`starforcraft/Universal-Grid`, **MIT**,
© Ultramega) at commit `32db4751bf64a3dbb11c43e6c8ef52b7093d9068`. The extraction with
`file:line` evidence is in [`FINDINGS.md`](FINDINGS.md).

**LOCAL-ONLY** until the maintainer approves publishing (ARCHITECTURE.md §8). The licence
is MIT, so derivatives are allowed; publication still needs the maintainer's approval.

Status: **first port, the core family**, one flat SDK `.hmod` (mod API 0.2), version
**0.2.0**. The family table below is the whole jar; the rows this version does not ship are
named gaps, not silent omissions.

## Class and tier

Ledger row (`ports/ledger.csv`): **class `content`, tier `machines`**, role add-on,
licence **MIT** (rank 0). The mod is a Refined Storage add-on: two items and the behaviour
behind them, no blocks, no entities, no worldgen. The `machines` shape here is the item's
tick-free equivalent — a menu, a buffer and a transfer path — so the port carries the
machine-tier parts (an energy buffer, a live view, a transactional transfer) rather than
registrations alone. The brief's prose named `mekanism` as the parent; the artefact and
`ports/_shared/source-map/dependencies.csv` say otherwise — `refinedstorage` (required) and
`refinedstorage_quartz_arsenal` (required), `curios` optional — and the artefact wins.

## Parent surface this port binds to (ruling 2026-11-21)

The add-on is only workable if the parent's *surface*, not its status, is shipped. Every
parent id and behaviour the jar names, checked against the parent ports and the SDK's
`api-source` before any code was written:

| parent id / behaviour | the jar needs it for | present in the parent port? | evidence |
|---|---|---|---|
| `refinedstorage:grid` (block, block entity, 54-slot container, network view in the block entity's own slots) | the view the item opens | **yes** | `ports/refinedstorage/data/refinedstorage/horizon/block/grid.json`; `src/support.rs` `GRID_MENU = minecraft:generic_9x6`, `GRID_SLOTS = 54`, `grid_tick` rebuilds those slots each tick; its e2e opens the 54 slots and reads the network stock from them |
| `refinedstorage:quartz_enriched_iron` | the recipe's `Q` | **yes** | `ports/refinedstorage/data/refinedstorage/horizon/item/quartz_enriched_iron.json` |
| `refinedstorage:wireless_grid` (item + its `use`) | grid type 1, recipe `G` | **no** | not in `data/refinedstorage/horizon/item/`; `notes.md:754` "the rest … wireless … **not ported** — slice-1 gap 2" |
| `refinedstorage:wireless_autocrafting_monitor` (item + its `use`) | grid type 3, recipe `F` | **no** | same gap line |
| `refinedstorage_quartz_arsenal:wireless_crafting_grid` (item **with a crafting surface bound to a network**) | grid type 2, recipe `C` | **item only, inert** | the item exists (`data/refinedstorage_quartz_arsenal/horizon/item/wireless_crafting_grid.json`); its own `notes.md` §"Slice boundary" says "Opening the grid is not possible yet … no crafting grid, no crafting menu, no network-bound item" |
| `refinedstorage:network_bound_active` (item model property) | the active/inactive model switch | **no** | no such property registered in `ports/refinedstorage/src` or `data/` |
| `curios` (`data/curios/tags/item/refinedstorage_curios_integration.json`) | the Curios tag | **no** | Curios is not ported; the loader also refuses a mod writing another mod's namespace |

Platform symbols the port itself uses, all present in `ports/_shared/sdk/0a875da/api-source/`:
`ServerHost::open_menu` / `menu_set_items` (`host/menus.rs`), `menu_clicked` / `menu_closed`
(`hooks/menu_clicked.rs`, `hooks/menu_closed.rs`), `ItemPart::use_item` / `use_on`
(`generated/mod_api_generated.rs`), `right_click_block`, `level_tick_post`,
`BlockEntityRef::item_slot` / `set_item_slot`, `PlayerRef::give_stack` /
`set_inventory_slot`, `ITEM_ENERGY` + `ItemComponentEnergy` (`item/energy_capability.rs`,
`item/item_component_handlers.rs`).

**Conclusion:** the core family is not the `mifa` case. The parent's *grid* surface — the
block, its 54-slot block entity and the tick that keeps those slots showing the network —
is shipped and proven in game by the parent's own e2e. The three *wireless grid* behaviours
the jar delegates to are the gaps, and they are recorded below with their symbols.

## Family table (the whole jar)

| family | what the jar has | this version | why |
|---|---|---|---|
| items | `universalgrid:wireless_universal_grid`, `universalgrid:creative_wireless_universal_grid` | **will port** | the mod's only content; both given and read back in game |
| item behaviour: open a network view remotely | the item's whole purpose | **will port** | bound to a placed `refinedstorage:grid`, opens a native 54-slot view of that grid's network listing from any distance, 5 FE |
| item behaviour: withdraw / deposit | the grid's two transfers | **will port** | clicking the view withdraws (5 FE) or deposits (5 FE), through the grid block entity the parent ticks |
| energy buffer | `Capabilities.Energy.ITEM`, 1,000 FE | **will port** | `ITEM_ENERGY` + `ItemComponentEnergy`, the int under `universalgrid:energy` |
| commands | upstream has none | **added (harness + readout)** | `/universalgrid info` (parsed reply asserted), and op `bind`/`charge`; precedent `/charginggadgets item`, `/powah set` |
| grid-type selector (`GridTypes`, 3 values) | the "universal" half | **blocked** | `blocked(refinedstorage:wireless_grid)`, `blocked(refinedstorage:wireless_autocrafting_monitor)`, `blocked(refinedstorage_quartz_arsenal:wireless_crafting_grid behaviour)` — two are absent items, the third is inert |
| keybinds (`open_…`, `switch_…_type`) | open and cycle the type | **blocked** | `blocked(no-client-to-server-action-helper)` at this pin (`key`/`input_key` are client listens only, AGENTS.md §"platform facts"), and the type it would switch is blocked above |
| radial menu (`GridSelectionOverlay`, 3 GUI sprites) | the selector's client UI | **not ported** | client half of the blocked selector; its three sprites are not carried |
| cursor-position memory (`universalgrid:wireless_universal_grid_state`) | re-centre the mouse on open | **not ported** | measured against the API: a native menu has no cursor slot, and `player_open_mod_menu` cannot position a cursor; recorded, no fake |
| active/inactive model switch | `refinedstorage:network_bound_active` | **not ported** | the property belongs to the parent and the parent registers none; both models are carried, `inactive` is the one the item draws |
| the shaped recipe | `wireless_universal_grid` from three wireless grids + diamond + quartz-enriched iron | **not ported (dead data)** | three of its ingredients are the blocked/absent items above, so it can never match in this pack; the loader would drop it silently — record, do not ship a recipe that cannot craft |
| Curios tag | puts both items in a Curios slot | **not ported** | Curios is unported, and the loader refuses a mod writing `data/curios/` (measured: `cargo horizon-mod check` refuses it) |
| creative tab | added to the parent's tab | **not ported** | no creative-tab API for another mod's tab; the items are `/give`-able and appear in search |
| locales | 5 languages | **will port** | carried byte for byte |
| blocks, block entities, entities, menus of its own, worldgen | none | — | the jar has none |

## What a player gets

- `universalgrid:wireless_universal_grid`: right-click a placed Refined Storage grid to
  bind it; right-click in the air to open that grid's network view from any distance. Each
  open costs 5 FE, each withdrawal or deposit 5 FE, out of a 1,000 FE buffer. The view is
  live: it follows the network each tick while it is open.
- `universalgrid:creative_wireless_universal_grid`: the same, and never pays.
- The view is the parent grid's own 54 slots. Withdrawing gives the stack to the player and
  clears the slot, which the parent's grid tick reads as a withdrawal from the network;
  depositing writes the slot, which its tick reads as a deposit. No network logic is
  duplicated: the parent's tick remains the only writer to the network.
- `/universalgrid info` reports the bound grid and the buffer; `/universalgrid bind <x y z>`
  binds the held item (the harness path, and a convenience); `/universalgrid charge <n>`
  sets the buffer (op, the harness control).

### Deliberate differences from upstream

1. **The link is a block position, not a network card.** Upstream binds nothing: its item
   delegates to Refined Storage's wireless items, which are bound to a network through the
   parent's network-item helper. That API does not exist for another mod here, so the item
   binds to the placed grid whose slots *are* the network view. A player notices that the
   item must be linked to a grid once, instead of inheriting a network.
2. **The view is a native menu, not the parent's screen.** A block-entity menu's vanilla
   `stillValid` closes once the player walks out of reach, which would make "wireless"
   meaningless; the native menu (`open_menu`) has no reach check. Clicks reach this mod and
   it performs the transfer, which is the platform's documented shape for a mod menu.
3. **The energy costs are Refined Storage's own defaults** (5/5/5 out of 1,000), read from
   the parent repository, because the parent port has no config API to ask.
4. **A click moves a whole stack.** The native menu has no cursor slot, so right-click,
   shift-click and drag are not distinguished; the platform fact is recorded in the family
   table.
5. **The type selector, keybinds, radial menu, cursor memory and model switch are gaps**
   (table above), not deviations: nothing is shipped that pretends to do them.
6. **The item's components are written on the stack, then the stack is put back.** The
   first version used `ItemPlace::PlayerHand` + `ItemComponentHandler`, and in game a bind
   left **two** stacks (the changed one added beside the old one): the capability's exchange
   moves a hand stack out and back, which the command and menu contexts do not carry through
   at this pin — the same trap `charginggadgets` recorded. The port now reads the stack from
   the inventory slot, builds the changed stack with `ItemResource::with_component`, and
   writes it back with `set_inventory_slot`; both hands work (main = the selected slot, off =
   slot 40). The `ITEM_ENERGY` capability is still registered, so another mod's charger can
   fill the buffer (the item is a normal `Capabilities.Energy.ITEM` provider).

## Upstream defects fixed

None. Nothing in the jar contradicts itself; what it needs is a parent surface this pack
lacks. The recipe is not "fixed" by inventing ingredients — it is dropped, with the reason.

## Red → green

The pure rules were written as tests first and run against declared-but-unimplemented
bodies. Verbatim red (`ports/_shared/evidence/universalgrid/sdk-test-red.log`):

```
thread 'runtime::tests::open_costs_five_fe' (163628) panicked at src/runtime.rs:105:9:
not implemented: the spend rule
...
test result: FAILED. 1 passed; 9 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

Then the rules were implemented; 10/10 pass (same log's `sdk-test.log`). The in-game
assertion is red against the control build (the same Nightly without the package), which
fails at the first item and exits 1.

## Verification

See [`VALIDATION.md`](VALIDATION.md) for every command, its log and its result, and the
in-game transcript. The package:

- `universalgrid.hmod`, **30,364 B**, SHA-256 `80e866ff4ea025da572bb8f3d4fce8545d7b33f8af8100dfe17855719a02946a`
- 25 entries, no packed `Cargo.lock`, `src/runtime.rs` byte-identical to the tree
- `check`: `universalgrid 0.2.0 (native-mod, format native-1/0a875da…/e59da909…, for 26.3)`
- `fits --build 0a875da`: `made for`; `fits --build 0b14f8a`: `fits`
- two builds with `rm -f Cargo.lock` before each, `cmp`-identical

**The parent the in-game leg ran against.** The item opens `refinedstorage:grid`, so the leg
needs the parent compiled into the same game (`tools/bundle-game.sh build`). While this port
was being verified, another job was extending the live `ports/refinedstorage` tree with a
`wireless_transmitter` kind whose block was not yet declared, and that intermediate tree
crashes at load (`block entity type refinedstorage:network: refinedstorage:wireless_transmitter
is not a block`). The leg therefore ran against the parent's own **0.2.2 sources as installed
at build `native-0a875da-994bdac33602`** (the exact tree the first successful run used),
via `REFINEDSTORAGE_SRC=<snapshot>`; the live tree was not touched. Re-run against the parent's
finished slice when it settles — the parent interface this port uses (the grid block, its
54 slots and its tick) is not part of that slice.

## Coverage (ruling 2026-11-20)

| family | state | proof |
|---|---|---|
| items register and are giveable | tested | e2e `B`: `give` both, read back by id |
| an unknown id in the namespace is refused | tested | e2e `B`: `give universalgrid:no_such_item` fails |
| binding to a grid | tested | e2e `C`: click the grid, `/universalgrid info` says `bound minecraft:the_end@…` |
| opening the view remotely | tested | e2e `D`: from 17 blocks away, the menu opens with 54 slots and the network stock |
| open costs 5 FE | tested | e2e `D`: `1000` → `995` in the parsed `/universalgrid info` reply |
| the view is live | tested | e2e `E`: after the transfer the view follows the network with no re-open |
| withdrawal | tested | e2e `E`: click a view slot, the stack is in the inventory and gone from the network |
| withdrawal costs 5 FE | tested | e2e `E`: `995` → `990` |
| deposit | tested | e2e `F`: click an inventory slot, the item is on the network and gone from the inventory |
| deposit costs 5 FE | tested | e2e `F`: `990` → `985` |
| below the cost, nothing opens | tested | e2e `G`: buffer 3, use → no menu, refusal line; the same run proves the check can fail (`SELFTEST=1`) |
| an unbound item opens nothing | tested | e2e `G`: second item, unbound, use → no menu |
| the creative variant needs no energy | tested | e2e `H`: buffer 0, opens, buffer stays 0 |
| a broken bound grid is refused | tested | e2e `I`: break the grid, use → refusal, no menu |
| the recipe | not ported | it names three items the parents do not ship (table above) |
| grid-type selector, keybinds, radial menu, cursor memory, model switch | not ported | blocked/absent as in the family table |
| Curios tag | not ported | Curios unported; the loader refuses another mod's namespace |

Skills: superpowers/using-superpowers,brainstorming,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices,rust-port
