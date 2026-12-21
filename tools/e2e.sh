#!/usr/bin/env bash
# In-game check for Universal Grid 0.2.4 — the wireless grid and its open key.
#
# The game is built from TWO ports: `refinedstorage` (the parent whose grid the
# item opens) and this one. Locally `ports/universalgrid/tools/bundle-game.sh
# build` makes it. A hosted run (the workflow exports LAUNCHER) builds a one-mod
# game from this branch, so `hosted_prepare_two_mod` below rebuilds the pair:
# the parent tree is cloned from its published repository and both are
# `native-build`-ed into one game.
#
#   eval "$(ports/universalgrid/tools/bundle-game.sh env)"
#   bash ports/universalgrid/tools/e2e.sh
#
# The End arena (stone floor at y=63, the network at y=64):
#   controller 40,64,0 - cable 41,64,0 - disk drive 42,64,0 - grid 43,64,0
#
# What is asserted, and can fail:
#  A  both items register, are giveable and read back; an unknown id is refused;
#  B  the parent network holds 8 items in 2 resources after the seed deposits;
#  C  right-clicking the grid with the item binds it (the parsed /universalgrid
#     info reply names the grid) and does not open the grid's own menu;
#  D  12 blocks away (outside reach), use opens the grid's 54-slot view with the
#     network's gold and diamonds, and the open cost 5 FE (1000 -> 995);
#  E  clicking a view slot withdraws into the inventory, costs 5 FE (-> 990), and
#     the view follows the network (the diamonds move up into the freed slot);
#  F  clicking an inventory slot deposits, costs 5 FE (-> 985), and the network
#     total rises by the deposited stack;
#  G  with 3 FE the item opens nothing and says so; an unbound item opens nothing;
#  H  the creative variant opens with 0 FE and still holds 0;
#  I  a broken bound grid is refused by name;
#  J  the model switch: two unbound frames of the item are identical (the
#     control), and after binding the frame changes by the active model.
#  K  the creative tab: both grids are appended to the parent's Refined
#     Storage tab (found by clicking the tab strip, read back from the grid's
#     slot widgets at the tab's end).
#  L  the open keybind: the registered key's press (the control socket's
#     `key`) opens the held bound grid's 54-slot view and costs 5 FE; with an
#     unbound grid it opens nothing and says so.
#  M  the switch keybind: its press opens this mod's own type selector; the
#     wireless entry opens the held bound grid's 54-slot view (5 FE), while
#     the crafting and monitor entries stay on the screen and name the
#     parent item this pack does not ship; each entry draws the jar's tab
#     sprite (the one under the mouse is the selected tab), asserted from
#     the frame's pixel colours, never from the plain fill.
#  N  the parent grid screen draws the tab strip (three tabs at its right
#     edge, the selected type's tab highlighted, from the jar's sprites); a
#     click sends the type payload - a blocked type names its parent and the
#     menu stays, the wireless tab with no grid in hand refuses.
#
# SELFTEST=1 runs every phase, then inverts G's "unbound opens nothing", J's
# "the model switches", K's "the parent tab lists both grids", L's "an
# unbound grid's key opens nothing", M's "the monitor entry opens nothing"
# and M's "the hovered entry draws the selected tab", and N's "the selected
# tab draws the selected sprite": an inverted assertion
# that HOLDS means
# the assertion cannot fail, so the selftest leg exits 0 (a workflow error);
# when they all fail as designed it exits 1, which is the required
# inverted-leg result. The control leg is the same Nightly without the
# packages (`GAME=$CONTROL_GAME`), which fails at A's first give.
set -Eeuo pipefail
export LC_ALL=C

HERE=$(cd "$(dirname "$0")" && pwd)
PORT=$(cd "$HERE/.." && pwd)
# The campaign root when this port sits under <campaign>/ports/<mod>/; a hosted
# run checks the port out as the repository root (gh-slice.sh prepare), where
# there is no campaign tree.
CLONE=$(cd "$PORT/../.." && pwd)
if [ ! -d "$CLONE/ports/_shared" ]; then
    CLONE=$(dirname "$PORT")
fi
CTL=${CTL:-$CLONE/ports/_shared/bin/horizon-7ec3f5b/horizon-ctl}
GAME=${GAME:-}
RES=${RES:-${HORIZON_RES:-/home/adlf/Desktop/horizon/.local/horizon-client/26.3}}
TMP=${E2E_TMP:-/tmp/opencode}
SOCK=${SOCK:-$TMP/universalgrid-e2e.sock}
SELFTEST=${SELFTEST:-0}
KEEP=${KEEP:-0}
# The launcher data of a hosted run, read before the scratch home below
# replaces XDG_DATA_HOME/XDG_CONFIG_HOME for the game launch: the two-mod
# build runs the launcher against the instance the workflow created.
# GitHub exports XDG_DATA_HOME; CircleCI exports only E2E_DATA/E2E_CONFIG;
# with neither set (a local fallback) the launcher's own default applies.
HOSTED_DATA_HOME=${XDG_DATA_HOME:-${E2E_DATA:-$HOME/.local/share}}
HOSTED_CONFIG_HOME=${XDG_CONFIG_HOME:-${E2E_CONFIG:-$HOSTED_DATA_HOME}}
WORLD=UniversalGridE2E
ITEM=universalgrid:wireless_universal_grid
CREATIVE=universalgrid:creative_wireless_universal_grid

[ -x "$CTL" ] || { echo "missing horizon-ctl: $CTL" >&2; exit 1; }
[ -n "$GAME" ] || {
    echo "GAME is unset: the package is compiled into the game by the launcher." >&2
    exit 1
}
[ -x "$GAME" ] || { echo "missing horizon-client: $GAME" >&2; exit 1; }
[ -d "$RES/assets" ] || { echo "missing prepared resources: $RES" >&2; exit 1; }

mkdir -p "$TMP"
SCRATCH=$(mktemp -d "$TMP/universalgrid-home.XXXXXX")
export HORIZON_HOME=$SCRATCH/game
export HORIZON_LAUNCHER_HOME=$SCRATCH/launcher
export XDG_DATA_HOME=$SCRATCH/data
export XDG_CONFIG_HOME=$SCRATCH/config
export HORIZON_NO_AUDIO=1
mkdir -p "$(dirname "$SOCK")" "$XDG_CONFIG_HOME"
rm -f "$SOCK"

ctl() { "$CTL" --socket "$SOCK" "$@"; }
say() { ctl chat "/$1" >/dev/null; }
# Keep the parent network charged: at this pin the drive serves its disk only
# while the network has energy (the parent's own harness charges the same way
# before every network read).
charge_net() { say "execute in minecraft:the_end run refinedstorage energy 40 64 0 1000"; ctl wait 4; }
fail() {
    echo "FAIL: $*" >&2
    ctl logs --lines 60 >&2 || true
    ctl screen >&2 || true
    # Repeated last: the log's tail must keep the verdict beside the EXIT line
    # the cleanup trap prints, or a log audit sees a dump and no verdict.
    echo "FAIL: $*" >&2
    exit 1
}

# The open menu's container slots (a chest menu's 54 are the view).
view() { ctl screen | jq -c '[.slots[] | select(.slot >= 300 and .item != null)]'; }
expect_view() { # expect_view JSON
    local got want
    got=$(view | jq -S -c .)
    want=$(jq -S -c . <<<"$1")
    [ "$got" = "$want" ] || fail "the view is $got, expected $want"
    echo "  view: $got"
}
screen_kind() { ctl screen | jq -r '.screen // "none"'; }
expect_no_menu() { # expect_no_menu WHY
    [ "$(screen_kind)" != container ] || fail "$1: a menu opened"
    echo "  no menu open ($1)"
}
count_of() { # count_of ITEM
    ctl inventory | jq -r --arg item "$1" \
        '[((.hotbar // [])[] | select(.item == $item) | .count), ((.main // [])[] | select(.item == $item) | .count)] | add // 0'
}
inv_slot() { # inv_slot ITEM
    ctl screen | jq -r --arg item "$1" \
        '[.slots[] | select(.slot < 36 and .item == $item)][0].slot // empty'
}
info() { say "universalgrid info"; ctl wait 4 >/dev/null; ctl messages 6 | jq -r '.chat[]' | grep -m1 'universalgrid:' || true; }
expect_info() { # expect_info TEXT
    local line
    line=$(info)
    echo "  info: $line"
    case "$line" in
        *"$1"*) ;;
        *) fail "expected /universalgrid info to say '$1', got '$line'" ;;
    esac
}
rs_info() { # rs_info X Y Z
    say "refinedstorage info $1 $2 $3"
    ctl wait 4 >/dev/null
    ctl messages 6 | jq -r '.chat[]' | grep -m1 -E 'Refined Storage network|No Refined Storage' || true
}
expect_rs() { # expect_rs X Y Z TEXT
    local line
    line=$(rs_info "$1" "$2" "$3")
    echo "  refinedstorage info($1,$2,$3): $line"
    case "$line" in
        *"$4"*) ;;
        *) fail "expected /refinedstorage info to say '$4', got '$line'" ;;
    esac
}
# The last line a command's refusal left in chat.
chat_has() { ctl messages 8 | jq -r '.chat[]' | grep -q -- "$1"; }
expect_chat() { # expect_chat TEXT WHY
    chat_has "$1" || fail "$2: no chat line with '$1'"
    echo "  chat has '$1' ($2)"
}

cleanup() {
    local status=$?
    ctl quit >/dev/null 2>&1 || true
    sleep 1
    if [ "$KEEP" = 1 ]; then
        echo "kept scratch: $SCRATCH" >&2
    else
        rm -rf "$SCRATCH" 2>/dev/null || true
    fi
    echo "EXIT:$status"
}
trap cleanup EXIT

launch() {
    rm -f "$SOCK"
    cd "$SCRATCH"
    "$CTL" --socket "$SOCK" launch \
        --game "$GAME" --world "$WORLD" --seed 20261105 --creative --offscreen --wait \
        --resources "$RES" >/dev/null
    ctl wait-ready 120
    ctl wait 40
}

arena() {
    ctl command "execute in minecraft:the_end run tp @s 40.5 64 3.5"
    local loaded=false
    for _ in $(seq 1 120); do
        ctl wait 5
        if [ "$(ctl block 40 63 0 | jq -r '.loaded // false')" = true ]; then
            loaded=true
            break
        fi
    done
    [ "$loaded" = true ] || fail "the End arena chunk never loaded"
    ctl command "execute in minecraft:the_end run fill 32 63 -8 56 63 24 minecraft:stone"
    ctl command "execute in minecraft:the_end run fill 32 64 -8 56 74 24 minecraft:air"
    ctl command "execute in minecraft:the_end run kill @e[type=item]"
    ctl wait 20
}

# --- the hosted leg: build the pair --------------------------------------
# The workflow builds a one-mod game from this branch, but this port cannot
# load without its parent: the view is the parent grid block entity's own 54
# slots and the parent's tick is the only writer to the network. So when
# LAUNCHER is set (a hosted run), the parent is cloned from its published
# repository and the pair is built here, the way bundle-game.sh does it
# locally. The parent tree is scratch: it is not this port and is not edited
# in the campaign. Its published main may name another game build, and one
# build folder must agree with the instance's Nightly, so its manifest pin is
# aligned to this port's pin in the clone only.
hosted_prepare_two_mod() {
    local pin pin7 versions tag d bundle parent export_dir export_root
    pin=$(python3 -c "import tomllib;print(tomllib.load(open('$PORT/horizon-mod.toml','rb'))['native']['horizon'])")
    pin7=${pin:0:7}
    export_dir=$TMP/two-mod-export
    if [ -f "$export_dir/native-mods.json" ] && python3 - "$export_dir/native-mods.json" <<'PY'
import json, sys
mods = {m["id"] for m in json.load(open(sys.argv[1])).get("mods", [])}
sys.exit(0 if {"refinedstorage", "universalgrid"} <= mods else 1)
PY
    then
        GAME=$export_dir/horizon-client
        CTL=$export_dir/horizon-ctl
        echo "  the hosted pair built by an earlier leg: $export_dir"
        return 0
    fi
    export_root=$(dirname "$GAME")
    if [ -f "$export_root/native-mods.json" ] && python3 - "$export_root/native-mods.json" <<'PY'
import json, sys
mods = {m["id"] for m in json.load(open(sys.argv[1])).get("mods", [])}
sys.exit(0 if "refinedstorage" in mods else 1)
PY
    then
        echo "  the hosted game already carries the parent (refinedstorage)"
        return 0
    fi
    data=${HOSTED_DATA_HOME:?a hosted run exports XDG_DATA_HOME or E2E_DATA}
    config=${HOSTED_CONFIG_HOME:-$data}
    versions=$data/horizon-launcher/versions
    mkdir -p "$TMP"
    parent=$TMP/parent-refined_storage
    bundle=$TMP/two-mod-bundle
    align_parent_pin() {
        python3 - "$parent/horizon-mod.toml" "$pin" <<'PY'
import re, sys
path, pin = sys.argv[1], sys.argv[2]
text = open(path).read()
new = re.sub(r'(?m)^horizon = "[0-9a-f]{40}"$', f'horizon = "{pin}"', text, count=1)
if new != text:
    open(path, "w").write(new)
    print(f"  parent scratch clone re-pinned to {pin[:7]}")
else:
    print(f"  parent scratch clone already names {pin[:7]}")
PY
    }
    clone_parent() { # clone_parent BRANCH
        rm -rf "$parent"
        if git clone --depth 1 --quiet --branch "$1" \
                https://github.com/AdLf0208/refined_storage.git "$parent" 2>/dev/null; then
            echo "  parent clone: $1 at $(git -C "$parent" rev-parse --short HEAD)"
        elif git clone --depth 1 --quiet https://github.com/AdLf0208/refined_storage.git "$parent"; then
            echo "  parent clone: main at $(git -C "$parent" rev-parse --short HEAD)"
        else
            echo "FAIL: cannot clone the parent port (AdLf0208/refined_storage)" >&2
            exit 1
        fi
        align_parent_pin
    }
    build_pair() {
        rm -rf "$bundle"
        mkdir -p "$bundle/refinedstorage" "$bundle/universalgrid"
        rsync -a --exclude .git --exclude .horizon --exclude target --exclude '*.hmod' --exclude '*.hnmod' \
            "$parent/" "$bundle/refinedstorage/"
        rsync -a --exclude .git --exclude .horizon --exclude target --exclude '*.hmod' --exclude '*.hnmod' \
            "$PORT/" "$bundle/universalgrid/"
        echo "  native-build of the pair (the parent is a runtime dependency, not a dev mod)"
        # The scratch home above redirected HORIZON_HOME/HORIZON_LAUNCHER_HOME for the
        # game launch; the launcher's instance lives in the workflow's own dirs.
        env -u HORIZON_HOME -u HORIZON_LAUNCHER_HOME \
            XDG_DATA_HOME="$data" XDG_CONFIG_HOME="$config" \
            "$LAUNCHER" native-build "$bundle" --instance "${HORIZON_E2E_INSTANCE:-e2e}" --trust-native-code --json \
            > "$TMP/native-build-two-mod.log" 2>&1
    }
    if [ ! -f "$parent/horizon-mod.toml" ]; then
        # The parent's test branch is its freshest bytes at this pin (its own
        # hosted e2e is green there); main may still be an older slice. A branch
        # that cannot be cloned falls back to main, whose pin is aligned below.
        clone_parent test/github-actions-refinedstorage
    else
        align_parent_pin
    fi
    if ! build_pair; then
        tail -n 30 "$TMP/native-build-two-mod.log" >&2
        # The parent's test branch is force-pushed by every slice of that port,
        # so a clone can catch it mid-flight (measured 2026-12-21: an
        # incomplete SavedDisk initializer). Retry once at main, its last
        # published source, and let the log say which parent the run used.
        echo "  the parent's test branch did not build; retrying at main"
        clone_parent main
        if ! build_pair; then
            tail -n 30 "$TMP/native-build-two-mod.log" >&2
            echo "FAIL: the launcher could not build the two-mod pair" >&2
            exit 1
        fi
    fi
    tag=""
    for d in $(ls -1dt "$versions"/native-"$pin7"-* 2>/dev/null); do
        if python3 - "$d/native-mods.json" <<'PY'
import json, sys
mods = {m["id"] for m in json.load(open(sys.argv[1])).get("mods", [])}
sys.exit(0 if {"refinedstorage", "universalgrid"} <= mods else 1)
PY
        then tag=$(basename "$d"); break; fi
    done
    [ -n "$tag" ] || { echo "FAIL: native-build reported success but no version carries both mods" >&2; exit 1; }
    export_dir=$TMP/two-mod-export
    rm -rf "$export_dir"
    mkdir -p "$export_dir"
    local f
    for f in "$versions/$tag"/horizon-client "$versions/$tag"/horizon-ctl "$versions/$tag"/lib*.so \
             "$versions/$tag"/horizon-wasm-std.wasm "$versions/$tag"/research-lock.json "$versions/$tag"/PLAY.txt; do
        [ -e "$f" ] && cp -a "$f" "$export_dir/"
    done
    cp -a "$versions/$tag/horizon-native-mods" "$export_dir/"
    cp -a "$versions/$tag/native-mods.json" "$export_dir/"
    GAME=$export_dir/horizon-client
    CTL=$export_dir/horizon-ctl
    echo "  the hosted pair: $tag -> $export_dir"
}

# The package read-backs (cargo horizon-mod check / fits) when the workflow's
# package-build step has left the tool and the built .hmod in the workspace.
# This function names the root .hmod, which is what makes gh-slice.sh prepare
# set BUILD_PACKAGE_IF_MISSING: a hosted run then proves the package builds at
# the pin and checks it, not just the source tree.
hosted_package_checks() {
    [ -f "$PORT/universalgrid.hmod" ] || return 0
    [ -x "$PORT/.hmod-tool/cargo-horizon-mod" ] || return 0
    local hmod=$PORT/universalgrid.hmod pin7
    pin7=$(python3 -c "import tomllib;print(tomllib.load(open('$PORT/horizon-mod.toml','rb'))['native']['horizon'][:7])")
    export PATH="$HOME/.cargo/bin:$PORT/.hmod-tool:$PATH"
    echo "== hosted package checks (cargo-horizon-mod on the built .hmod) =="
    echo "  package: $hmod ($(stat -c %s "$hmod") bytes, sha256 $(sha256sum "$hmod" | cut -d' ' -f1))"
    set +e
    env -u HORIZON_SDK_BASE cargo horizon-mod check "$hmod"
    echo "CHECK_EXIT:$?"
    env -u HORIZON_SDK_BASE cargo horizon-mod fits "$hmod" --build "$pin7"
    echo "FITS_EXIT:$?"
    set -e
}

if [ -n "${LAUNCHER:-}" ]; then
    hosted_prepare_two_mod
    hosted_package_checks
fi

echo "== launch (The End arena, parent + this package) =="
launch
arena

echo "== A: both items register and read back; an unknown id is refused =="
ctl give "$ITEM" 1 || fail "give $ITEM failed"
ctl give "$CREATIVE" 1 || fail "give $CREATIVE failed"
ctl wait 6
[ "$(count_of "$ITEM")" = 1 ] || fail "the wireless grid is not in the inventory"
[ "$(count_of "$CREATIVE")" = 1 ] || fail "the creative variant is not in the inventory"
echo "  inventory: $ITEM x1, $CREATIVE x1"
if ctl give universalgrid:no_such_item 1 >/dev/null 2>&1; then
    fail "give universalgrid:no_such_item succeeded"
fi
echo "  unknown id universalgrid:no_such_item refused"
ctl select "$ITEM" || fail "cannot select the wireless grid"
ctl wait 4
expect_info "unbound, energy 0/1000 FE"

echo "== B: the parent network is built and seeded =="
ctl command "execute in minecraft:the_end run setblock 40 64 0 refinedstorage:controller"
ctl command "execute in minecraft:the_end run setblock 41 64 0 refinedstorage:cable"
ctl command "execute in minecraft:the_end run setblock 42 64 0 refinedstorage:disk_drive"
ctl command "execute in minecraft:the_end run setblock 43 64 0 refinedstorage:grid"
ctl wait 12
charge_net
ctl give refinedstorage:1k_storage_disk 1
ctl wait 4
ctl select refinedstorage:1k_storage_disk
ctl wait 4
ctl command "execute in minecraft:the_end run tp @s 41.5 64 2.5"
ctl wait 4
ctl interact 42 64 0
ctl wait 8
[ "$(count_of refinedstorage:1k_storage_disk)" = 0 ] || fail "the disk stayed in the hand"
charge_net
expect_rs 43 64 0 "1 disks, 0 items in 0 resources"
ctl give minecraft:diamond 5
ctl give minecraft:gold_ingot 3
ctl wait 4
ctl command "execute in minecraft:the_end run tp @s 42.5 64 2.5"
ctl wait 4
charge_net
ctl interact 43 64 0
ctl wait 8
diamond_slot=$(inv_slot minecraft:diamond)
[ -n "$diamond_slot" ] || fail "no diamond stack in the grid menu's inventory"
ctl click-slot "$diamond_slot"
ctl wait 2
ctl click-slot 300
ctl wait 8
charge_net
gold_slot=$(inv_slot minecraft:gold_ingot)
[ -n "$gold_slot" ] || fail "no gold stack in the grid menu's inventory"
ctl click-slot "$gold_slot"
ctl wait 2
ctl click-slot 301
ctl wait 8
charge_net
expect_view '[{"slot":300,"item":"minecraft:gold_ingot","count":3},{"slot":301,"item":"minecraft:diamond","count":5}]'
expect_rs 43 64 0 "1 disks, 8 items in 2 resources"
ctl close
ctl wait 4

echo "== C: using the item on the grid binds it, and does not open the grid =="
ctl select "$ITEM"
ctl wait 4
ctl command "execute in minecraft:the_end run tp @s 42.5 64 2.5"
ctl wait 4
ctl interact 43 64 0
ctl wait 8
expect_chat "universalgrid: bound minecraft:the_end@43,64,0" "binding"
expect_no_menu "binding"
expect_info "bound minecraft:the_end@43,64,0, energy 0/1000 FE"
# A new grid is empty, as Refined Storage's wireless grid is: charge the harness
# control before it can open anything.
say "universalgrid charge 1000"
ctl wait 4
expect_info "energy 1000/1000 FE"

echo "== D: from beyond reach, the item opens the grid's view (5 FE) =="
ctl command "execute in minecraft:the_end run tp @s 55.5 64 3.5"
ctl wait 6
charge_net
ctl use-item
ctl wait 10
[ "$(screen_kind)" = container ] || fail "the wireless grid did not open a menu: $(ctl screen | jq -c '{screen,slots:(.slots|length)}')"
ctl screen | jq -e '[.slots[] | select(.slot >= 300)] | length == 54' >/dev/null \
    || fail "the view does not have 54 container slots: $(ctl screen | jq -c '[.slots[] | select(.slot >= 300)] | length')"
expect_view '[{"slot":300,"item":"minecraft:gold_ingot","count":3},{"slot":301,"item":"minecraft:diamond","count":5}]'
expect_info "energy 995/1000 FE"

echo "== E: a view slot withdraws into the inventory (5 FE), and the view follows =="
charge_net
ctl click-slot 300
ctl wait 10
[ "$(count_of minecraft:gold_ingot)" = 3 ] || fail "the withdrawn gold is not in the inventory: $(ctl inventory | jq -c '[.hotbar // [], .main // []]')"
expect_view '[{"slot":300,"item":"minecraft:diamond","count":5}]'
expect_info "energy 990/1000 FE"
charge_net
expect_rs 43 64 0 "1 disks, 5 items in 1 resources"

echo "== F: an inventory slot deposits (5 FE) =="
ctl give minecraft:stick 2
ctl wait 6
stick_slot=$(inv_slot minecraft:stick)
[ -n "$stick_slot" ] || fail "no stick stack in the view's inventory"
charge_net
ctl click-slot "$stick_slot"
ctl wait 10
[ "$(count_of minecraft:stick)" = 0 ] || fail "the sticks stayed in the inventory"
expect_view '[{"slot":300,"item":"minecraft:stick","count":2},{"slot":301,"item":"minecraft:diamond","count":5}]'
expect_info "energy 985/1000 FE"
charge_net
expect_rs 43 64 0 "1 disks, 7 items in 2 resources"
ctl close
ctl wait 4
expect_no_menu "after close"

echo "== G: below the cost and unbound, nothing opens =="
say "universalgrid charge 3"
ctl wait 4
expect_info "energy 3/1000 FE"
ctl use-item
ctl wait 8
expect_no_menu "3 FE is below the 5 FE open cost"
expect_chat "needs 5 FE and holds 3" "below the cost"
# The creative variant is given but not bound yet: the same click must open nothing.
ctl select "$CREATIVE"
ctl wait 4
ctl use-item
ctl wait 8
expect_no_menu "an unbound item opens nothing"
expect_chat "No grid is bound" "unbound"

echo "== H: the creative variant opens with no energy =="
say "universalgrid charge 0"
ctl wait 4
ctl command "execute in minecraft:the_end run tp @s 42.5 64 2.5"
ctl wait 4
charge_net
ctl interact 43 64 0
ctl wait 8
expect_chat "universalgrid: bound minecraft:the_end@43,64,0" "creative binding"
ctl command "execute in minecraft:the_end run tp @s 55.5 64 3.5"
ctl wait 6
charge_net
ctl use-item
ctl wait 10
[ "$(screen_kind)" = container ] || fail "the creative grid did not open a menu"
expect_info "energy 0/1000 FE (creative)"
ctl close
ctl wait 4

echo "== I: a broken bound grid is refused by name =="
ctl command "gamemode survival"
ctl give minecraft:diamond_pickaxe 1
ctl wait 4
ctl select minecraft:diamond_pickaxe
ctl command "execute in minecraft:the_end run tp @s 42.5 64 2.5"
ctl wait 6
ctl break 43 64 0 || fail "cannot break the bound grid"
ctl command "clear @s refinedstorage:grid"
ctl command "execute in minecraft:the_end run kill @e[type=item]"
ctl command "gamemode creative"
ctl wait 6
ctl select "$ITEM"
ctl wait 4
ctl command "execute in minecraft:the_end run tp @s 55.5 64 3.5"
ctl wait 4
ctl use-item
ctl wait 8
expect_no_menu "the bound grid is gone"
expect_chat "The bound Refined Storage grid is gone." "broken grid"

echo "== J: the model switch - a bound stack draws the active model =="
SHOTS=${SHOT_DIR:-$TMP/shots}
if [ "$SELFTEST" = 1 ]; then MODE=selftest; else MODE=default; fi
mkdir -p "$SHOTS"
# One static scene for every frame: no mobs animating in view, the grid placed,
# and the player at the same spot for every frame. The bind is the command, not
# a click: `ctl interact` faces the block, which turns the camera and makes the
# whole frame differ (measured: 615827 pixels, the first version of this phase);
# and the camera is not aimed at the grid either, whose screen face animates
# (measured: 153927 pixels between two unbound frames when it filled the view).
# Only the item's model may differ here.
ctl command "clear @s"
# The End keeps spawning endermen; one wanderer between two identical frames
# made them differ (measured 15012 px in the bottom half). Stop spawning
# before clearing the field, so the scene stays static through the long waits.
ctl command "gamerule spawn_mobs false"
ctl command "gamerule spawn_monsters false"
# Twice: the dragon's death animation drops its XP orbs after the first kill,
# and orbs drifting in view made identical frames differ (measured 17910).
ctl command "execute in minecraft:the_end run kill @e[type=!minecraft:player]"
ctl wait 200
ctl command "execute in minecraft:the_end run kill @e[type=!minecraft:player]"
ctl command "execute in minecraft:the_end run setblock 43 64 0 refinedstorage:grid"
ctl wait 8
ctl give "$ITEM" 1
ctl wait 6
ctl select "$ITEM"
ctl command "execute in minecraft:the_end run tp @s 42.5 64 2.5"
ctl wait 6
# Let every older chat line fade before the frames.
ctl wait 400
ctl screenshot "$SHOTS/j-unbound-1-$MODE.png"
ctl wait 20
ctl screenshot "$SHOTS/j-unbound-2-$MODE.png"
say "universalgrid bind 43 64 0"
ctl wait 8
expect_chat "universalgrid: bound" "model-switch binding"
# Let the bind line fade too: the after frames must differ only by the model.
ctl wait 300
ctl screenshot "$SHOTS/j-bound-1-$MODE.png"
ctl wait 20
ctl screenshot "$SHOTS/j-bound-2-$MODE.png"
if ! python3 - "$SHOTS/j-unbound-1-$MODE.png" "$SHOTS/j-unbound-2-$MODE.png" "$SHOTS/j-bound-1-$MODE.png" "$SHOTS/j-bound-2-$MODE.png" <<'PY'
import sys
from PIL import Image, ImageChops
def count(p, q, box):
    a = Image.open(p).convert("RGB")
    b = Image.open(q).convert("RGB")
    d = ImageChops.difference(a.crop(box), b.crop(box)).convert("L")
    return sum(1 for v in d.getdata() if v > 8)
# The hotbar icon is where the item's model shows deterministically: that HUD
# cell is opaque, while the world keeps drifting between frames (identical
# bottom-half pairs measured 4971-15012 px: endermen before the spawn rules,
# the controller's animated face, light settling) - the model switch is read
# where nothing else can change. The box is strictly inside the 16x16 icon
# (slot 0 at gui 122,218, scale 3): its older edges caught the XP bar above
# and the world left of the hotbar (measured 206 px on an identical pair,
# 2026-12-21), while this one measures 0/0 on the controls and 432 on the switch.
icon = (375, 668, 420, 708)
before = count(sys.argv[1], sys.argv[2], icon)
after = count(sys.argv[3], sys.argv[4], icon)
changed = count(sys.argv[2], sys.argv[3], icon)
w, h = Image.open(sys.argv[1]).size
half = count(sys.argv[2], sys.argv[3], (0, h // 2, w, h))
print(f"  control unbound-vs-unbound: {before} pixels differ (hotbar icon)")
print(f"  control bound-vs-bound: {after} pixels differ (hotbar icon)")
print(f"  bound-vs-unbound: {changed} pixels differ (hotbar icon; bottom half {half}, not asserted)")
# The icon cell held identical across both controls; the switch repaints it.
if before > 20 or after > 20:
    sys.exit(f"the icon frame is not stable ({before}/{after} pixels between identical pairs)")
if changed < 300:
    sys.exit(f"the model did not switch on binding ({changed} pixels differ)")
PY
then
    fail "the model switch assertion failed"
fi

echo "== K: both grids are in the parent's creative tab =="
# The creative screen's tab strip is mouse-region hit tests, not widgets: one
# diagnostic ui dump records what the screen does expose (the item grid is
# slot-900..944 with their stacks), then the parent tab is found by clicking
# the tab strip and reading the first display slots.
ctl command "clear @s"
ctl wait 4
ctl open-inventory
ctl wait 10
[ "$(screen_kind)" = creative ] || fail "the creative screen did not open"
KUI=$(ctl ui)
GW=$(jq -r '.gui_size[0] | floor' <<<"$KUI")
GH=$(jq -r '.gui_size[1] | floor' <<<"$KUI")
echo "  gui: ${GW}x${GH}"
echo "  widget kinds: $(jq -c '[.widgets[].kind] | group_by(.) | map({(.[0]): length}) | add' <<<"$KUI")"
echo "  tab widgets: $(jq -c '[.widgets[] | select(.kind == "tab") | .id]' <<<"$KUI")"
KOX=$(( (GW - 195) / 2 ))
KOY=$(( (GH - 136) / 2 ))
# The creative tab's shown item ids, in slot order (the grid slots are 900+).
creative_display() {
    ctl ui | jq -r '[.widgets[] | select(.kind == "slot" and (.id | test("^slot-9[0-9][0-9]$"))) | .stack.item // empty] | .[]'
}
tab_x() { # column
    if [ "$1" -ge 5 ]; then echo $(( KOX + 195 - 27 * (7 - $1) + 13 ));
    else echo $(( KOX + $1 * 27 + 13 )); fi
}
rs_tab=0
# The parent tab is the one showing Refined Storage's own items: the tab strip
# is mouse-region hit tests, so each tab position is clicked and its shown
# display slots read. It is recognised by a majority of `refinedstorage:` ids,
# not by two exact first items: the parent grows and reorders its tab between
# slices (the 2026-12-21 re-gate: controller/cable were no longer first).
for page in 0 1 2 3 4 5; do
    for row in top bottom; do
        if [ "$row" = top ]; then ty=$(( KOY - 12 )); else ty=$(( KOY + 148 )); fi
        for col in 0 1 2 3 4 5 6; do
            ctl click-at "$(tab_x "$col")" "$ty" >/dev/null
            ids=$(creative_display)
            total=$(printf '%s\n' "$ids" | grep -c . || true)
            rs=$(printf '%s\n' "$ids" | grep -c '^refinedstorage:' || true)
            if [ "$total" -gt 0 ] && [ "$rs" -ge 3 ] && [ "$rs" -gt $(( total / 2 )) ]; then
                rs_tab=1
                echo "  parent tab found: page $page $row column $col ($rs of $total shown items are refinedstorage; first: $(printf '%s\n' "$ids" | sed -n '1p'))"
                break 3
            fi
        done
    done
    # NeoForge's page buttons sit above the panel's corners.
    ctl click-at "$(( KOX + 185 ))" "$(( KOY - 40 ))" >/dev/null
done
[ "$rs_tab" = 1 ] || fail "the Refined Storage creative tab was not found in the tab strip"
# Scroll the grid to the tab's end: the parent's items fill page one, this
# port's two are appended after them.
ctl scroll-at "$(( KOX + 80 ))" "$(( KOY + 60 ))" -40 >/dev/null
ctl wait 4
ids=$(creative_display)
echo "  the parent tab's last page: $(printf '%s\n' "$ids" | tr '\n' ' ')"
printf '%s\n' "$ids" > "$SHOTS/k-display-$MODE.txt"
grep -qx "$ITEM" "$SHOTS/k-display-$MODE.txt" \
    || fail "the parent tab does not list $ITEM after scrolling to its end"
grep -qx "$CREATIVE" "$SHOTS/k-display-$MODE.txt" \
    || fail "the parent tab does not list $CREATIVE after scrolling to its end"
ctl screenshot "$SHOTS/k-parent-tab-$MODE.png"
echo "  both grids at the end of the parent tab: $ITEM, $CREATIVE"
ctl close
ctl wait 4

echo "== L: the open keybind opens the held grid's view =="
# The jar's open key is a Controls entry; its press asks the server, and the
# server opens the same view the item's own use does. The control socket's
# `key` sets the same mapping click a window press does.
ctl command "clear @s"
ctl wait 4
ctl command "execute in minecraft:the_end run tp @s 55.5 64 3.5"
ctl wait 6
# The negative first: an unbound grid's key opens nothing.
ctl give "$CREATIVE" 1
ctl wait 6
ctl select "$CREATIVE"
ctl wait 4
ctl key j tap
ctl wait 10
expect_no_menu "an unbound grid's open key opens nothing"
expect_chat "No grid is bound" "open key on an unbound grid"
# The positive: a bound, charged grid opens the same 54-slot view as use.
ctl give "$ITEM" 1
ctl wait 6
ctl select "$ITEM"
ctl wait 4
say "universalgrid charge 1000"
ctl wait 4
say "universalgrid bind 43 64 0"
ctl wait 8
expect_chat "universalgrid: bound" "keybind binding"
charge_net
ctl key j tap
ctl wait 10
[ "$(screen_kind)" = container ] || fail "the open keybind did not open a menu: $(ctl screen | jq -c '{screen,slots:(.slots|length)}')"
ctl screen | jq -e '[.slots[] | select(.slot >= 300)] | length == 54' >/dev/null \
    || fail "the keybind's view does not have 54 container slots: $(ctl screen | jq -c '[.slots[] | select(.slot >= 300)] | length')"
# The view is the network's: the two resources F left there, by count (the
# grid block was re-placed in J, so the slots are read as a set, not by index).
ctl screen | jq -e '[.slots[] | select(.slot >= 300 and .item != null)] | map({item, count}) | sort_by(.item) == [{"item":"minecraft:diamond","count":5},{"item":"minecraft:stick","count":2}]' >/dev/null \
    || fail "the keybind's view is not the network's two resources: $(view)"
expect_info "energy 995/1000 FE"
ctl close
ctl wait 4

echo "== M: the switch key opens the type selector; entries open or name their blocked parent =="
# The selector is this mod's own screen (the jar's radial menu): the switch
# key opens it, a click on the wireless entry opens the held grid's view,
# and the other two entries stay on the screen and name the parent item
# this pack does not ship.
ctl select "$ITEM"
ctl wait 4
say "universalgrid charge 1000"
ctl wait 4
charge_net
ctl key k tap
ctl wait 10
[ "$(screen_kind)" = mod ] || fail "the switch key did not open the selector: $(ctl screen | jq -c '{screen,slots:(.slots|length)}')"
MUI=$(ctl ui)
MGW=$(jq -r '.gui_size[0] // empty' <<<"$MUI")
MGH=$(jq -r '.gui_size[1] // empty' <<<"$MUI")
[ -n "$MGW" ] && [ -n "$MGH" ] || fail "the selector's ui reply has no gui_size: $MUI"
echo "  selector gui: ${MGW}x${MGH}, widgets: $(jq -c '[.widgets[].kind]' <<<"$MUI")"
# Park the mouse at the ring's middle (no entry) so this frame is the hover-free
# case: every entry draws the unselected tab.
ctl click-at "$(python3 -c "print(round($MGW / 2))")" "$(python3 -c "print(round($MGH / 2))")" >/dev/null
ctl wait 4
[ "$(screen_kind)" = mod ] || fail "the selector closed on a click between its entries"
# The selector as drawn, for the visual record (read-open beside the assertions).
ctl screenshot "$SHOTS/m-selector-$MODE.png"
# The ring's geometry mirrors src/runtime.rs (ENTRY, RING_RADIUS): entry i's
# centre is the screen's centre plus the radius at -90, 30 and 150 degrees.
entry_xy() { # entry_xy INDEX -> "X Y"
    python3 - "$1" "$MGW" "$MGH" <<'PY'
import math, sys
index, w, h = int(sys.argv[1]), float(sys.argv[2]), float(sys.argv[3])
rad = math.radians((-90.0, 30.0, 150.0)[index])
print(f"{w / 2 + 80 * math.cos(rad):.0f} {h / 2 + 80 * math.sin(rad):.0f}")
PY
}
# The last chat line, for the entries' refusals (an older line must not match).
expect_last_chat() { # expect_last_chat TEXT WHY
    local line
    line=$(ctl messages 1 | jq -r '.chat[-1] // empty')
    echo "  last chat: $line"
    case "$line" in
        *"$1"*) ;;
        *) fail "$2: expected the last chat line to carry '$1', got '$line'" ;;
    esac
}
read -r MX MY <<<"$(entry_xy 0)"
ctl click-at "$MX" "$MY" >/dev/null
ctl wait 10
[ "$(screen_kind)" = container ] || fail "the wireless entry did not open the view: $(ctl screen | jq -c '{screen,slots:(.slots|length)}')"
ctl screen | jq -e '[.slots[] | select(.slot >= 300)] | length == 54' >/dev/null \
    || fail "the selector's view does not have 54 container slots"
expect_info "energy 995/1000 FE"
ctl close
ctl wait 4
ctl key k tap
ctl wait 10
[ "$(screen_kind)" = mod ] || fail "the switch key did not reopen the selector"
read -r MX MY <<<"$(entry_xy 1)"
ctl click-at "$MX" "$MY" >/dev/null
ctl wait 8
[ "$(screen_kind)" = mod ] || fail "the crafting entry left the selector without opening anything"
expect_last_chat "refinedstorage_quartz_arsenal:wireless_crafting_grid" "the crafting entry names its inert parent"
# The hovered entry draws the selected tab sprite; the frame is read below.
ctl screenshot "$SHOTS/m-tab-hover-1-$MODE.png"
read -r MX MY <<<"$(entry_xy 2)"
ctl click-at "$MX" "$MY" >/dev/null
ctl wait 8
[ "$(screen_kind)" = mod ] || fail "the monitor entry left the selector without opening anything"
expect_last_chat "refinedstorage:wireless_autocrafting_monitor" "the monitor entry names its absent parent"
ctl screenshot "$SHOTS/m-tab-hover-2-$MODE.png"
# The entries are the jar's tab sprites, not the plain fill boxes: in each
# entry's top band (above the label text) the dominant colour is the 32x26
# sprite's body - 139,139,139 unselected, 198,198,198 selected - never the old
# fill (51,51,61); the ring's middle (the backdrop over the world) reads neither
# body colour. tab_sprite_check 1 inverts it for the SELFTEST leg.
tab_sprite_check() { # tab_sprite_check [invert]
    python3 - "$SHOTS/m-selector-$MODE.png" "$SHOTS/m-tab-hover-1-$MODE.png" "$SHOTS/m-tab-hover-2-$MODE.png" "$MGW" "$MGH" "${1:-0}" <<'PY'
import math, sys
from collections import Counter
from PIL import Image

idle, hover1, hover2 = sys.argv[1], sys.argv[2], sys.argv[3]
gui = (float(sys.argv[4]), float(sys.argv[5]))
invert = sys.argv[6] == "1"
BODY = {"selected": (198, 198, 198), "unselected": (139, 139, 139)}
PLAIN_FILL = (51, 51, 61)

def rects(gui):
    w, h = gui
    out = []
    for degrees in (-90.0, 30.0, 150.0):
        angle = math.radians(degrees)
        out.append([w / 2 + 80 * math.cos(angle) - 60, h / 2 + 80 * math.sin(angle) - 11, 120, 22])
    return out

def dominant(path, band):
    image = Image.open(path).convert("RGB")
    scale = image.width / gui[0]
    box = tuple(round(v * scale) for v in (band[0], band[1], band[0] + band[2], band[1] + band[3]))
    return Counter(image.crop(box).getdata()).most_common(1)[0][0]

def band(rect, fx0, fx1, fy0, fy1):
    return [rect[0] + rect[2] * fx0, rect[1] + rect[3] * fy0, rect[2] * (fx1 - fx0), rect[3] * (fy1 - fy0)]

def close(a, b, tol=3):
    return all(abs(x - y) <= tol for x, y in zip(a, b))

problems = []
seen = {}
for name, path in (("idle", idle), ("hover-1", hover1), ("hover-2", hover2)):
    for index, rect in enumerate(rects(gui)):
        colour = dominant(path, band(rect, 0.1, 0.9, 0.1, 0.25))
        seen[(name, index)] = colour
        print(f"  {name} entry {index}: dominant {colour}")
        want = BODY["selected"] if (name, index) in (("hover-1", 1), ("hover-2", 2)) else BODY["unselected"]
        if close(colour, PLAIN_FILL):
            problems.append(f"{name} entry {index} is still the plain fill {colour}")
        if not close(colour, want):
            problems.append(f"{name} entry {index}: {colour} is not the tab body {want}")
backdrop = dominant(hover1, band([gui[0] / 2 - 10, gui[1] / 2 - 5, 20, 10], 0, 1, 0, 1))
print(f"  backdrop at the ring's middle: {backdrop}")
for body in BODY.values():
    if close(backdrop, body):
        problems.append(f"the backdrop reads as the tab body {body}")
if invert:
    hovered = seen[("hover-1", 1)]
    print(f"  selftest M: hover-1 entry 1 dominant {hovered}")
    sys.exit(0 if not close(hovered, BODY["selected"]) else 1)
if problems:
    sys.exit("; ".join(problems))
PY
}
if ! tab_sprite_check 0; then
    fail "the selector's tab sprite assertion failed"
fi
ctl close
ctl wait 4
expect_no_menu "after closing the selector"

echo "== N: the parent grid screen draws the tab strip, and a tab sends the type payload =="
# Upstream's MixinAbstractBaseScreen draws three tabs at the parent grid
# screen's right edge, one per grid type, the selected type's tab highlighted,
# and a click re-opens the chosen type. This port's strip sends its own
# universalgrid:select_grid_type payload: a blocked type names its parent and
# the parent's menu stays, and the wireless tab with no grid in hand refuses.
ctl command "clear @s"
ctl wait 4
ctl command "execute in minecraft:the_end run tp @s 42.5 64 2.5"
ctl wait 6
charge_net
ctl interact 43 64 0
ctl wait 8
[ "$(screen_kind)" = container ] || fail "the parent grid menu did not open: $(ctl screen | jq -c '{screen,slots:(.slots|length)}')"
NSCREEN=$(ctl screen | jq -c '{screen, container, title}')
echo "  parent screen: $NSCREEN"
NUI=$(ctl ui)
NGW=$(jq -r '.gui_size[0] // empty | floor' <<<"$NUI")
NGH=$(jq -r '.gui_size[1] // empty | floor' <<<"$NUI")
[ -n "$NGW" ] && [ -n "$NGH" ] || fail "the parent menu's ui reply has no gui_size: $NUI"
NSLOT=$(jq -c '[.widgets[] | select(.id == "slot-300")][0].bounds // empty' <<<"$NUI")
[ -n "$NSLOT" ] || fail "the parent menu has no slot-300 widget: $(jq -c '[.widgets[] | select(.kind == "slot") | .id][0:5]' <<<"$NUI")"
NPX=$(jq -r '.[0] - 8 | floor' <<<"$NSLOT")
NPY=$(jq -r '.[1] - 18 | floor' <<<"$NSLOT")
echo "  gui: ${NGW}x${NGH}, slot-300 at $(jq -r '.[0:2] | @csv' <<<"$NSLOT") -> panel $NPX,$NPY (a centred 176x222 would be $(( (NGW - 176) / 2 )),$(( (NGH - 222) / 2 )))"
[ "$NPX" = "$(( (NGW - 176) / 2 ))" ] || fail "the panel origin $NPX is not the centred chest origin"
[ "$NPY" = "$(( (NGH - 222) / 2 ))" ] || fail "the panel origin $NPY is not the centred chest origin"
tab_xy() { # tab_xy INDEX -> the centre of that tab, GUI pixels
    echo "$(( NPX + 176 - 21 + 16 )) $(( NPY + 222 - 78 + 26 * $1 + 13 ))"
}
# The strip is the jar's three tab sprites: in each tab's left band (left of
# the icon) the dominant colour is the sprite body - 198,198,198 for the
# selected type, 139,139,139 otherwise - never the selector's plain fill.
tab_strip_check() { # tab_strip_check PNG SELECTED_INDEX [invert]
    python3 - "$1" "$NPX" "$NPY" "$NGW" "$NGH" "$2" "${3:-0}" <<'PY'
import sys
from collections import Counter
from PIL import Image

path = sys.argv[1]
panel = (float(sys.argv[2]), float(sys.argv[3]))
gui = (float(sys.argv[4]), float(sys.argv[5]))
selected = int(sys.argv[6])
invert = sys.argv[7] == "1"
BODY = {"selected": (198, 198, 198), "unselected": (139, 139, 139)}
PLAIN_FILL = (51, 51, 61)
image = Image.open(path).convert("RGB")
scale = image.width / gui[0]

def dominant(band):
    box = tuple(round(v * scale) for v in (band[0], band[1], band[0] + band[2], band[1] + band[3]))
    return Counter(image.crop(box).getdata()).most_common(1)[0][0]

def close(a, b, tol=6):
    return all(abs(x - y) <= tol for x, y in zip(a, b))

seen = []
for i in range(3):
    rect = [panel[0] + 176 - 21, panel[1] + 222 - 78 + 26 * i, 32, 26]
    colour = dominant([rect[0] + 3, rect[1] + 3, 6, 20])
    seen.append(colour)
    print(f"  tab {i}: dominant {colour}")

problems = []
for i, colour in enumerate(seen):
    want = BODY["selected"] if i == selected else BODY["unselected"]
    if close(colour, PLAIN_FILL):
        problems.append(f"tab {i} is the plain fill {colour}")
    if not close(colour, want):
        problems.append(f"tab {i}: {colour} is not the tab body {want}")
if invert:
    sys.exit(0 if not close(seen[0], BODY["selected"]) else 1)
if problems:
    sys.exit("; ".join(problems))
PY
}
ctl screenshot "$SHOTS/n-tabs-$MODE.png"
tab_strip_check "$SHOTS/n-tabs-$MODE.png" 0 || fail "the tab strip did not draw the selected wireless tab"
# Click the crafting tab: the blocked type answers with its parent item, and
# the parent's menu stays open (a blocked entry opens no menu).
read -r TX TY <<<"$(tab_xy 1)"
ctl click-at "$TX" "$TY" >/dev/null
ctl wait 8
expect_last_chat "refinedstorage_quartz_arsenal:wireless_crafting_grid" "the crafting tab names its inert parent"
[ "$(ctl screen | jq -c '{screen, container, title}')" = "$NSCREEN" ] \
    || fail "the parent's menu changed after the crafting tab: $(ctl screen | jq -c '{screen, container, title}')"
ctl screenshot "$SHOTS/n-tabs-crafting-$MODE.png"
tab_strip_check "$SHOTS/n-tabs-crafting-$MODE.png" 1 || fail "the clicked crafting tab is not the selected one"
# The wireless tab with no grid in hand: the server refuses by name and the
# parent's menu still stays.
read -r TX TY <<<"$(tab_xy 0)"
ctl click-at "$TX" "$TY" >/dev/null
ctl wait 8
expect_last_chat "Hold a Wireless Universal Grid to open it." "the wireless tab with no grid in hand"
[ "$(ctl screen | jq -c '{screen, container, title}')" = "$NSCREEN" ] \
    || fail "the parent's menu changed after the wireless tab: $(ctl screen | jq -c '{screen, container, title}')"
ctl close
ctl wait 4
expect_no_menu "after the parent's grid screen"

if [ "$SELFTEST" = 1 ]; then
    echo "== S: the inverted assertions must fail (SELFTEST=1) =="
    held=0
    # S-G: a fresh unbound creative item DOES open a menu.
    ctl give "$CREATIVE" 1
    ctl wait 6
    ctl select "$CREATIVE"
    ctl wait 4
    ctl use-item
    ctl wait 8
    if [ "$(screen_kind)" = container ]; then
        echo "  selftest G: an unbound item opened a menu (the assertion cannot fail: BAD)"
        held=$((held + 1))
        ctl close
        ctl wait 4
    else
        echo "  selftest G: an unbound item opened nothing (failed as designed)"
    fi
    # S-J: the bound stack KEEPS the inactive model (the inverse of J).
    if python3 - "$SHOTS/j-unbound-2-$MODE.png" "$SHOTS/j-bound-1-$MODE.png" <<'PY'
import sys
from PIL import Image, ImageChops
a = Image.open(sys.argv[1]).convert("RGB")
b = Image.open(sys.argv[2]).convert("RGB")
box = (375, 668, 420, 708)
d = ImageChops.difference(a.crop(box), b.crop(box)).convert("L")
changed = sum(1 for v in d.getdata() if v > 8)
print(f"  selftest J: {changed} pixels differ between the unbound and bound frames")
sys.exit(0 if changed < 300 else 1)
PY
    then
        echo "  selftest J: the model did not switch (the assertion cannot fail: BAD)"
        held=$((held + 1))
    else
        echo "  selftest J: the model switched (failed as designed)"
    fi
    # S-K: the parent tab does NOT list the grids (the inverse of K).
    if grep -qx "$ITEM" "$SHOTS/k-display-$MODE.txt" 2>/dev/null \
        || grep -qx "$CREATIVE" "$SHOTS/k-display-$MODE.txt" 2>/dev/null; then
        echo "  selftest K: the parent tab listed a universal grid (failed as designed)"
    else
        echo "  selftest K: the parent tab listed neither grid (the assertion cannot fail: BAD)"
        held=$((held + 1))
    fi
    # S-L: an unbound grid's open key DOES open a menu (the inverse of L).
    ctl command "clear @s"
    ctl give "$CREATIVE" 1
    ctl wait 6
    ctl select "$CREATIVE"
    ctl wait 4
    ctl key j tap
    ctl wait 10
    if [ "$(screen_kind)" = container ]; then
        echo "  selftest L: an unbound grid's key opened a menu (the assertion cannot fail: BAD)"
        held=$((held + 1))
        ctl close
        ctl wait 4
    else
        echo "  selftest L: an unbound grid's key opened nothing (failed as designed)"
    fi
    # S-M: the monitor entry DOES open a menu (the inverse of M).
    ctl key k tap
    ctl wait 10
    [ "$(screen_kind)" = mod ] || fail "selftest M: the switch key did not open the selector"
    read -r MX MY <<<"$(entry_xy 2)"
    ctl click-at "$MX" "$MY" >/dev/null
    ctl wait 8
    if [ "$(screen_kind)" = container ]; then
        echo "  selftest M: the monitor entry opened a menu (the assertion cannot fail: BAD)"
        held=$((held + 1))
        ctl close
        ctl wait 4
    else
        echo "  selftest M: the monitor entry opened nothing (failed as designed)"
        if [ "$(screen_kind)" = mod ]; then
            ctl close
            ctl wait 4
        fi
    fi
    # S-M-sprite: the hovered entry does NOT draw the selected tab body (the
    # inverse of M's sprite check).
    if tab_sprite_check 1; then
        echo "  selftest M: the tab sprite was not drawn (the assertion cannot fail: BAD)"
        held=$((held + 1))
    else
        echo "  selftest M: the tab sprite was drawn (failed as designed)"
    fi
    # S-N: the selected tab is NOT the selected sprite (the inverse of N's
    # strip check on the first frame, where the wireless tab is selected).
    if tab_strip_check "$SHOTS/n-tabs-$MODE.png" 0 1; then
        echo "  selftest N: the tab strip's selected sprite was not drawn (the assertion cannot fail: BAD)"
        held=$((held + 1))
    else
        echo "  selftest N: the tab strip's selected sprite was drawn (failed as designed)"
    fi
    if [ "$held" = 0 ]; then
        # The hosted workflow accepts only a non-zero exit carrying this marker
        # as the inverted leg's required result (the generic inversion's marker).
        fail "selftest: every inverted assertion failed as designed (this run is expected to fail) (selftest, must fail)"
    fi
    echo "selftest: $held inverted assertion(s) held - the harness cannot fail for them" >&2
else
    echo "PASS: both items register and read back and an unknown id is refused; the parent network seeded 8 items in 2 resources; using the item on the grid bound it without opening the grid; from 12 blocks away it opened the grid's 54-slot view with the network's gold and diamonds and charged 5 FE; a view-slot click withdrew the gold into the inventory (5 FE) and the view followed the network; an inventory click deposited 2 sticks (5 FE) and the network total rose by them; 3 FE opened nothing and an unbound item opened nothing; the creative variant opened at 0 FE and stayed at 0; a broken bound grid was refused by name; the bound item switched to the active model while two unbound frames stayed identical; both grids are listed at the end of the parent's creative tab; the open keybind opened the held bound grid's 54-slot view (5 FE) while an unbound grid's key opened nothing; and the switch key opened the type selector, whose wireless entry opened the same 54-slot view (5 FE) while the crafting and monitor entries stayed on the screen and named the parent items this pack does not ship"
fi
