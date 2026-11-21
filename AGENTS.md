# Working on this native Horizon mod (SDK format)

This port is **one flat `.hmod`** in the SDK layout (mod API 0.2, 2026-11-18):
`horizon-mod.toml` is the only manifest, `src/` is the code the launcher compiles
against the pinned game build, `assets/` and `data/` are the carried content.
`mixins/`, `horizon-mixin.toml`, `horizon-native.json`, per-hook helper files,
`compatibility.json` and `rust-toolchain.toml` were retired with the `.hnmod`
container — do not recreate them.

- `src/runtime.rs` — the pure rules (the link, the spend, the slot numbering, the
  readout). No game access; `cargo test` alone runs it.
- `src/support.rs` — the game glue (the two item Parts, the bound-grid component,
  the native view, the transfers, the commands). No business rules here.
- `src/lib.rs` — the one `#[mod_api::horizon_mod] impl Hooks`.

Validation (every build/test step goes through the campaign's
`ports/tools/build-slot.sh`, never a bare `cargo` outside it):

```sh
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
cargo horizon-mod check                       # the SDK gate (format + manifest + code)
cargo horizon-mod build                       # -> target/horizon-mod/universalgrid.hmod
cargo horizon-mod check universalgrid.hmod
cargo horizon-mod fits universalgrid.hmod --build 0b14f8a
```

Do **not** run `cargo fmt --all`: it reaches into the vendored `.horizon/sdk` and
rewrites the SDK's own sources. The delivered `universalgrid.hmod` lives in the
port root, never in `target/`; `Cargo.lock` is generated for a build and removed
before packaging (the package must not carry it).

The in-game leg needs the **parent** built into the same game:
`refinedstorage` ships the grid block this item opens. Build a folder holding both
ports with `horizon-launcher native-build <folder> --instance e2e
--trust-native-code`, then `tools/e2e.sh`.

Gap discipline: the family table in `notes.md` is the truth. The grid-type
selector, keybinds, radial menu, cursor memory, model switch, recipe and Curios
tag are **gaps with symbols** — do not "finish" them by inventing a parent item
or a recipe that cannot craft.
