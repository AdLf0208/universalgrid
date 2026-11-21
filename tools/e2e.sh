#!/usr/bin/env bash
# In-game check for Universal Grid 0.2.0 — the wireless grid.
#
# The game is built from TWO ports: `refinedstorage` (the parent whose grid the
# item opens) and this one. `ports/universalgrid/tools/bundle-game.sh build`
# makes it; `launcher-game.sh build universalgrid` exports the control game.
#
#   eval "$(ports/universalgrid/tools/bundle-game.sh env)"
#   build-slot.sh run --job W1-universalgrid --port ports/universalgrid --step e2e -- \
#       bash ports/universalgrid/tools/e2e.sh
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
#  I  a broken bound grid is refused by name.
#
# SELFTEST=1 flips G's "unbound opens nothing" into "unbound opens", so the run
# must FAIL (EXIT:1). The control leg is the same Nightly without the packages
# (`GAME=$CONTROL_GAME`), which fails at A's first give.
set -Eeuo pipefail
export LC_ALL=C

CLONE=$(cd "$(dirname "$0")/../../.." && pwd)
PORT=$CLONE/ports/universalgrid
CTL=${CTL:-$CLONE/ports/_shared/bin/horizon-1d63e0a5/horizon-ctl}
GAME=${GAME:-}
RES=${RES:-${HORIZON_RES:-/home/adlf/Desktop/horizon/.local/horizon-client/26.3}}
TMP=${E2E_TMP:-/tmp/opencode}
SOCK=${SOCK:-$TMP/universalgrid-e2e.sock}
SELFTEST=${SELFTEST:-0}
KEEP=${KEEP:-0}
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
fail() {
    echo "FAIL: $*" >&2
    ctl logs --lines 60 >&2 || true
    ctl screen >&2 || true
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
ctl give refinedstorage:1k_storage_disk 1
ctl wait 4
ctl select refinedstorage:1k_storage_disk
ctl wait 4
ctl command "execute in minecraft:the_end run tp @s 41.5 64 2.5"
ctl wait 4
ctl interact 42 64 0
ctl wait 8
[ "$(count_of refinedstorage:1k_storage_disk)" = 0 ] || fail "the disk stayed in the hand"
expect_rs 43 64 0 "1 disks, 0 items in 0 resources"
ctl give minecraft:diamond 5
ctl give minecraft:gold_ingot 3
ctl wait 4
ctl command "execute in minecraft:the_end run tp @s 42.5 64 2.5"
ctl wait 4
ctl interact 43 64 0
ctl wait 8
diamond_slot=$(inv_slot minecraft:diamond)
[ -n "$diamond_slot" ] || fail "no diamond stack in the grid menu's inventory"
ctl click-slot "$diamond_slot"
ctl wait 2
ctl click-slot 300
ctl wait 8
gold_slot=$(inv_slot minecraft:gold_ingot)
[ -n "$gold_slot" ] || fail "no gold stack in the grid menu's inventory"
ctl click-slot "$gold_slot"
ctl wait 2
ctl click-slot 301
ctl wait 8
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
ctl use-item
ctl wait 10
[ "$(screen_kind)" = container ] || fail "the wireless grid did not open a menu: $(ctl screen | jq -c '{screen,slots:(.slots|length)}')"
ctl screen | jq -e '[.slots[] | select(.slot >= 300)] | length == 54' >/dev/null \
    || fail "the view does not have 54 container slots: $(ctl screen | jq -c '[.slots[] | select(.slot >= 300)] | length')"
expect_view '[{"slot":300,"item":"minecraft:gold_ingot","count":3},{"slot":301,"item":"minecraft:diamond","count":5}]'
expect_info "energy 995/1000 FE"

echo "== E: a view slot withdraws into the inventory (5 FE), and the view follows =="
ctl click-slot 300
ctl wait 10
[ "$(count_of minecraft:gold_ingot)" = 3 ] || fail "the withdrawn gold is not in the inventory: $(ctl inventory | jq -c '[.hotbar // [], .main // []]')"
expect_view '[{"slot":300,"item":"minecraft:diamond","count":5}]'
expect_info "energy 990/1000 FE"
expect_rs 43 64 0 "1 disks, 5 items in 1 resources"

echo "== F: an inventory slot deposits (5 FE) =="
ctl give minecraft:stick 2
ctl wait 6
stick_slot=$(inv_slot minecraft:stick)
[ -n "$stick_slot" ] || fail "no stick stack in the view's inventory"
ctl click-slot "$stick_slot"
ctl wait 10
[ "$(count_of minecraft:stick)" = 0 ] || fail "the sticks stayed in the inventory"
expect_view '[{"slot":300,"item":"minecraft:stick","count":2},{"slot":301,"item":"minecraft:diamond","count":5}]'
expect_info "energy 985/1000 FE"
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
if [ "$SELFTEST" = 1 ]; then
    echo "(selftest: asserting the unbound creative item DOES open a menu)"
    [ "$(screen_kind)" = container ] || fail "selftest: an unbound item opened nothing (as designed, so this run fails)"
else
    expect_no_menu "an unbound item opens nothing"
    expect_chat "No grid is bound" "unbound"
fi

echo "== H: the creative variant opens with no energy =="
say "universalgrid charge 0"
ctl wait 4
ctl command "execute in minecraft:the_end run tp @s 42.5 64 2.5"
ctl wait 4
ctl interact 43 64 0
ctl wait 8
expect_chat "universalgrid: bound minecraft:the_end@43,64,0" "creative binding"
ctl command "execute in minecraft:the_end run tp @s 55.5 64 3.5"
ctl wait 6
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

echo "PASS: both items register and read back and an unknown id is refused; the parent network seeded 8 items in 2 resources; using the item on the grid bound it without opening the grid; from 12 blocks away it opened the grid's 54-slot view with the network's gold and diamonds and charged 5 FE; a view-slot click withdrew the gold into the inventory (5 FE) and the view followed the network; an inventory click deposited 2 sticks (5 FE) and the network total rose by them; 3 FE opened nothing and an unbound item opened nothing; the creative variant opened at 0 FE and stayed at 0; and a broken bound grid was refused by name"
