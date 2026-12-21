# Universal Grid for Horizon

A Horizon port of **Universal Grid 1.21.1-0.3.2** (`starforcraft/Universal-Grid`, MIT,
© Ultramega) for Minecraft 26.3.

The mod is a Refined Storage add-on and contains **two items and no blocks**. This port
carries the family the mod exists for: the **Wireless Universal Grid** binds to a placed
Refined Storage grid and opens that grid's 54-slot network listing **from any distance**,
with Refined Storage's own wireless-grid costs — a 1,000 FE buffer, 5 FE to open and 5 FE
per withdrawal or deposit. The creative variant opens without energy. Both are carried
with their models, textures and five locales.

**Format: the SDK package (Horizon mod API 0.2).** One flat `universalgrid.hmod` holds
`horizon-mod.toml`, `Cargo.toml`, `src/` (the one `impl mod_api::Hooks`, a pure
`runtime.rs` with 23 tests, and the glue) and the content in `assets/` + `data/`.

## What a player gets, and what they do not

- Right-click a placed `refinedstorage:grid` with the item to bind it; right-click in the
  air to open the view. Click a view slot to withdraw the whole stack; click an inventory
  slot to deposit it. The view follows the network while it is open.
- `/universalgrid info` shows the bound grid and the buffer; op `/universalgrid bind` and
  `/universalgrid charge` are the harness controls.
- The item's icon switches to the carried active model once it is bound and back to the
  inactive one when it is not (since 0.2.2; upstream selects on the parent's
  `network_bound_active`, which the parent never registers, so the port answers its own
  `universalgrid:bound` property).
- Both items are listed in the parent's Refined Storage creative tab, after the parent's
  own items (since 0.2.3; the pin's `build_creative_mode_tab_contents` hook is asked for
  every item tab, another mod's included).
- The open key is a Controls entry (default `J`, since 0.2.4): pressing it opens the held
  grid's view exactly as a right-click does, taking the main hand's grid first and the off
  hand's next. The press travels to the server as this mod's own payload; the stack and the
  open cost stay the server's.
- The switch key (default `K`, since 0.2.5) opens the grid-type selector, the jar's radial
  menu: three entries on a ring. The wireless entry opens the held grid's view; the
  crafting-grid and autocrafting-monitor entries open nothing, keep the menu up and name
  the parent items this pack does not ship. The choice travels to the server as this mod's
  own one-byte payload. Since 0.2.6 the entries are drawn with the jar's own tab sprites
  (`selected_tab`, `selected_tab_bottom`, `unselected_tab`): the entry under the mouse is
  the selected tab, and the ring's last entry uses the bottom variant, as upstream draws
  its tabs.
- The parent's grid screen carries the jar's tab strip (since 0.2.7): three tabs at the
  screen's right edge, one per grid type with its icon, the selected type's tab
  highlighted. A click sends this mod's own `universalgrid:select_grid_type` payload, the
  same one the selector sends: a blocked type names its parent and the menu stays, and the
  wireless tab opens the held grid's view (or refuses when no grid is held).

**Not here, on purpose:** the rest of the *universal* part. The wireless crafting grid's
behaviour and the wireless autocrafting monitor do not exist in the parent ports (the
crafting grid is an inert item, the monitor is absent), so the selector's two other entries
can only name them, and the item's recipe is not carried because three of its five
ingredients are those items. `notes.md` has the family table with the exact symbols and the
evidence, and the parent-surface inventory the add-on was checked against first.

## Build and test

```sh
cargo test                                   # the pure rules, 23 tests
cargo clippy --all-targets -- -D warnings
cargo horizon-mod check                      # the SDK gate
cargo horizon-mod build                      # -> target/horizon-mod/universalgrid.hmod
cargo horizon-mod fits universalgrid.hmod --build 7ec3f5b
```

The in-game leg is `tools/e2e.sh`, run against a launcher-built game that carries this
package **and the `refinedstorage` port** (the parent whose grid the item opens):

```sh
# a folder holding both ports, built into one game:
ports/_shared/bin/launcher-0.2.110/horizon-launcher native-build <folder-of-ports> --instance e2e --trust-native-code
tools/e2e.sh            # PASS, EXIT:0
SELFTEST=1 tools/e2e.sh # FAIL, EXIT:1 (proves the assertions can fail)
GAME=$CONTROL_GAME tools/e2e.sh  # FAIL, EXIT:1 (the same Nightly, no package)
```

See [`VALIDATION.md`](VALIDATION.md) for the exact evidence.
