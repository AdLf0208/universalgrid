# Upstream findings — Universal Grid 1.21.1-0.3.2

Read from the original repository (`starforcraft/Universal-Grid`, **MIT**, © Ultramega),
commit `32db4751bf64a3dbb11c43e6c8ef52b7093d9068`, shallow clone under
`ports/_shared/upstream/universalgrid/`, and cross-checked against the jar that ATM10
8.5 ships (`ports/_shared/licence-cache/universalgrid-neoforge-1.21.1-0.3.2.jar`,
91,381 B). This is analysis, not a code source: the port is a clean-room rewrite.

## What the jar contains (115 files, 188,038 B uncompressed)

| kind | count | notes |
|---|---:|---|
| classes | 58 | all under `com/ultramega/universalgrid/` — two items, packets, a radial menu, mixins into Refined Storage screens |
| item models | 4 | `wireless_universal_grid.json` + its `active`/`inactive` children, and the creative item's model |
| textures | 5 | the two 16×16 item frames + three GUI sprites for the radial menu |
| locales | 5 | `en_us`, `fr_fr`, `pt_br`, `ru_ru`, `zh_cn` |
| recipes | 1 | `data/universalgrid/recipe/wireless_universal_grid.json` |
| tags | 1 | `data/curios/tags/item/refinedstorage_curios_integration.json` |
| blocks / block entities / entities / worldgen / menus / commands | 0 | none at all |

## The item

`WirelessUniversalGridItem` extends Refined Storage's `AbstractNetworkEnergyItem`
(`common/.../wirelessuniversalgrid/WirelessUniversalGridItem.java`):

- `stacksTo(1)` and `UseEffects(true, false, 1.0F)` with a 72,000-tick use duration — it is
  a hold-to-use item, not a click item.
- `use(ServerPlayer, stack, slotRef)` sends `UseUniversalGridOnClientPacket`; the client
  answers with `UseUniversalGridOnServerPacket(stack, slotRef, gridType)`; the server's
  `useGridCorrectly` → `openGridType` switches on the configured `GridTypes`:
  - `WIRELESS_GRID` → `refinedstorage:wireless_grid`'s own `use`,
  - `WIRELESS_CRAFTING_GRID` → `refinedstorage_quartz_arsenal:wireless_crafting_grid`'s,
  - `WIRELESS_AUTOCRAFTING_MONITOR` → `refinedstorage:wireless_autocrafting_monitor`'s.
- After opening it re-applies a remembered cursor position from its component
  `universalgrid:wireless_universal_grid_state` (`cursorX`, `cursorY`, `applyCursorPos`).
- It registers `Capabilities.Energy.ITEM` for the item, and its buffer size is the config's
  `energyCapacity`, default `DefaultEnergyUsage.WIRELESS_UNIVERSAL_GRID_CAPACITY` = **1000**.
- The creative variant differs only in never being asked to pay.

So the mod owns **no grid logic at all**: it is an energy-buffered front end that delegates
to three parent items and remembers the cursor. What it adds is the type selector, the
keybinds and the radial menu.

## Energy, read from Refined Storage 2 (the parent's defaults)

`refinedstorage-common/.../content/DefaultEnergyUsage.java`:

```java
public static final long WIRELESS_GRID_CAPACITY = 1000;
public static final long WIRELESS_GRID_OPEN = 5;
public static final long WIRELESS_GRID_INSERT = 5;
public static final long WIRELESS_GRID_EXTRACT = 5;
```

`refinedstorage-neoforge/.../ConfigImpl.java` exposes exactly those four as
`wirelessGrid.energyCapacity|openEnergyUsage|insertEnergyUsage|extractEnergyUsage`. The
port uses the four defaults: a 1,000 FE buffer, 5 FE to open, 5 FE per withdrawal and 5 FE
per deposit.

## The recipe (not carried — see `notes.md`)

`data/universalgrid/recipe/wireless_universal_grid.json`:

```
DFD
QGQ
DCD
```

`F` = `refinedstorage:wireless_autocrafting_monitor`, `G` = `refinedstorage:wireless_grid`,
`C` = `refinedstorage_quartz_arsenal:wireless_crafting_grid`, `D` = `minecraft:diamond`,
`Q` = `refinedstorage:quartz_enriched_iron`; result `universalgrid:wireless_universal_grid`.
Three of its five ingredients are the three wireless grids the port cannot open; two of
them are not items in the parent port at all.

## The models

Both item models select on the parent's item model property
`refinedstorage:network_bound_active` (0 = inactive, 1 = active). The property belongs to
Refined Storage, not to this mod, and the parent port registers no such property.

## Config and keys

`Config.WirelessUniversalGridEntry`: `energyCapacity` (1000) and `gridType`
(default `WIRELESS_GRID`, persisted in the mod's config file, not on the item).
`KeyMappings`: `key.universalgrid.open_wireless_universal_grid` and
`key.universalgrid.switch_wireless_universal_grid_type`; `GridSelectionOverlay` is the
radial menu that draws the switch.

## Recorded upstream defects

None found. The item's behaviour is internally consistent; what it lacks is a parent
surface this platform (and this campaign's parent ports) do not have, which is a gap, not a
defect — see `notes.md`.
