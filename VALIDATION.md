# VALIDATION — Universal Grid 0.2.0

Pin: Horizon `0a875da91dbb0fdcb7ba8c42c11341aa229af51a` + horizon-mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, game 26.3, launcher 0.2.92.
Every build/test step went through `ports/tools/build-slot.sh`; the launcher's own
`native-build` is `ports/tools/launcher-game.sh` / `tools/bundle-game.sh`.

Artifact: `universalgrid.hmod`, **30,364 B**, SHA-256
`80e866ff4ea025da572bb8f3d4fce8545d7b33f8af8100dfe17855719a02946a`, 25 entries,
no packed `Cargo.lock`, `src/runtime.rs` byte-identical to the tree
(`fa64b36b853d…`).

## 1. Unit tests (the pure rules) — green

```
$ cargo test
running 10 tests
test runtime::tests::a_transfer_costs_five_fe ... ok
test runtime::tests::creative_never_spends ... ok
test runtime::tests::every_refusal_has_a_sentence ... ok
test runtime::tests::link_parse_refuses_garbage ... ok
test runtime::tests::link_roundtrips_through_its_text_form ... ok
test runtime::tests::open_costs_five_fe ... ok
test runtime::tests::open_is_refused_below_its_cost ... ok
test runtime::tests::the_first_free_slot_is_the_lowest_empty_one ... ok
test runtime::tests::the_info_line_names_the_bound_grid_and_the_energy ... ok
test runtime::tests::the_menu_maps_its_inventory_slots_like_a_chest ... ok

test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

Log: `ports/_shared/evidence/universalgrid/sdk-test.log`.

## 2. Red first (TDD) — the rules as declared stubs

The same crate with the six pure rules as `unimplemented!()` bodies (the pre-implementation
state) was run from a scratch copy; 9 of 10 tests failed, each naming its missing rule:

```
thread 'runtime::tests::open_costs_five_fe' panicked at src/runtime.rs:105:9:
not implemented: the spend rule
...
test result: FAILED. 1 passed; 9 failed; 0 ignored; 0 measured; 0 filtered out
```

Log: `ports/_shared/evidence/universalgrid/sdk-test-red.log` (full transcript).

## 3. Format and lint

```
$ cargo fmt --check            # clean
$ cargo clippy --all-targets -- -D warnings
    Finished `dev` profile ... (0 warnings)
```

Logs: `sdk-fmt.log`, `sdk-clippy.log` (the verifier counts `^warning:` lines: 0).

## 4. The SDK gate

```
$ cargo horizon-mod check
Universal Grid uses 325 items of the API (4 Part kinds, 3 capabilitys, 60 fields or
variants, 12 hooks, 20 hook arguments, 2 macros, 116 methods, 22 traits, 86 types).
Made for 0a875da.

$ cargo horizon-mod check universalgrid.hmod
universalgrid 0.2.0 (native-mod, format native-1/0a875da91dbb0fdcb7ba8c42c11341aa229af51a/e59da9094f0c2fdda6c627fe9eff22dec6a906f0, for 26.3)
  30364 bytes, SHA-256 80e866ff4ea025da572bb8f3d4fce8545d7b33f8af8100dfe17855719a02946a, unsigned
```

Log: `sdk-check.log` (`sdk-check-fits.log`).

## 5. `fits` against two builds

```
$ cargo horizon-mod fits universalgrid.hmod --build 0a875da      # the delivery pin
Universal Grid:
0a875da  made for

$ cargo horizon-mod fits universalgrid.hmod --build 0b14f8a      # a different build
Universal Grid:
0b14f8a  fits
```

Log: `ports/_shared/evidence/universalgrid/sdk-fits.log` (both lines, on the delivered file).

## 6. Two builds, `cmp`-identical

```
$ rm -f Cargo.lock && cargo horizon-mod build   # build 1
$ rm -f Cargo.lock && cargo horizon-mod build   # build 2
$ cmp build1.hmod build2.hmod
identical
```

Log: `sdk-builds.log`. The delivered file is build 1, copied to the port root.

## 7. In-game leg — PASS, `EXIT:0`

The game is built from two ports (`refinedstorage` + this one) because the item opens the
parent's grid block entity: `tools/bundle-game.sh build` →
`native-0a875da-5e6e9ca9eb04`. The parent snapshot is explained in `notes.md`
§Verification. Run:

```
$ build-slot.sh run --job W1-universalgrid --port ports/universalgrid --step e2e -- \
      bash ports/universalgrid/tools/e2e.sh
```

Transcript (The End arena; every value is a parsed `ctl` reply):

```
== A: both items register and read back; an unknown id is refused ==
  inventory: universalgrid:wireless_universal_grid x1, universalgrid:creative_wireless_universal_grid x1
  unknown id universalgrid:no_such_item refused
  info: universalgrid: unbound, energy 0/1000 FE
== B: the parent network is built and seeded ==
  refinedstorage info(43,64,0): ... online (4 nodes, 1 controller, 1 drive, 1 grid); 1 disks, 0 items in 0 resources
  view: [{"count":3,"item":"minecraft:gold_ingot","slot":300},{"count":5,"item":"minecraft:diamond","slot":301}]
  refinedstorage info(43,64,0): ... 1 disks, 8 items in 2 resources
== C: using the item on the grid binds it, and does not open the grid ==
  chat has 'universalgrid: bound minecraft:the_end@43,64,0' (binding)
  no menu open (binding)
  info: universalgrid: bound minecraft:the_end@43,64,0, energy 0/1000 FE
  info: universalgrid: bound minecraft:the_end@43,64,0, energy 1000/1000 FE
== D: from beyond reach, the item opens the grid's view (5 FE) ==
  view: [{"count":3,"item":"minecraft:gold_ingot","slot":300},{"count":5,"item":"minecraft:diamond","slot":301}]
  info: universalgrid: bound minecraft:the_end@43,64,0, energy 995/1000 FE
== E: a view slot withdraws into the inventory (5 FE), and the view follows ==
  view: [{"count":5,"item":"minecraft:diamond","slot":300}]
  info: ... energy 990/1000 FE
  refinedstorage info(43,64,0): ... 1 disks, 5 items in 1 resources
== F: an inventory slot deposits (5 FE) ==
  view: [{"count":2,"item":"minecraft:stick","slot":300},{"count":5,"item":"minecraft:diamond","slot":301}]
  info: ... energy 985/1000 FE
  refinedstorage info(43,64,0): ... 1 disks, 7 items in 2 resources
  no menu open (after close)
== G: below the cost and unbound, nothing opens ==
  info: ... energy 3/1000 FE
  no menu open (3 FE is below the 5 FE open cost)
  chat has 'needs 5 FE and holds 3' (below the cost)
  no menu open (an unbound item opens nothing)
  chat has 'No grid is bound' (unbound)
== H: the creative variant opens with no energy ==
  chat has 'universalgrid: bound minecraft:the_end@43,64,0' (creative binding)
  info: ... energy 0/1000 FE (creative)
== I: a broken bound grid is refused by name ==
  no menu open (the bound grid is gone)
  chat has 'The bound Refined Storage grid is gone.' (broken grid)
PASS: ...
EXIT:0
```

Log: `ports/_shared/evidence/universalgrid-e2e/e2e-launcher-0a875da.log`.

### Control — the same Nightly without the packages — FAIL, `EXIT:1`

```
== A: ... ==
FAIL: give universalgrid:wireless_universal_grid failed
EXIT:1
```

Log: `e2e-launcher-control.log`.

### Counterfactual — `SELFTEST=1` flips G — FAIL, `EXIT:1`

```
(selftest: asserting the unbound creative item DOES open a menu)
FAIL: selftest: an unbound item opened nothing (as designed, so this run fails)
EXIT:1
```

Log: `e2e-launcher-selftest.log`.

### Log gate

```
$ python3 ports/tools/check-e2e-logs.py universalgrid-e2e --strict
ok       universalgrid-e2e      e2e-launcher-0a875da.log   PASS + EXIT:0
ok       universalgrid-e2e      e2e-launcher-control.log   FAIL + EXIT:1
ok       universalgrid-e2e      e2e-launcher-selftest.log  FAIL + EXIT:1
logs=3  ok=3  missing-exit=0  bad-exit=0
```

## 8. Package verifier

```
$ python3 ports/tools/verify-sdk-package.py universalgrid
  ok   package  30364 B sha256 80e866ff4ea025da572bb8f3d4fce8545d7b33f8af8100dfe17855719a02946a
  ok   runtime byte-identical  fa64b36b853d (packed fa64b36b853d)
  ok   no packed Cargo.lock  25 entries
  ok   tests  10 passed, 0 failed  (sdk-test.log)
  ok   clippy  0 warning(s)  (sdk-clippy.log)
  ok   check  sdk-check-fits.log
  ok   fits  sdk-check-fits.log
  ok   skills gate  PASS

1/1 package(s) verified
```

## 9. Carried data dialect

```
$ python3 ports/tools/check_261_dialect.py universalgrid.hmod
data shape: 0 recipe/loot file(s), every one in the 26.3 dialect (and every requires_tool block has a mineable tag)
```

No recipe and no loot table is carried, on purpose (see `notes.md`, family table).
