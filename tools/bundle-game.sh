#!/usr/bin/env bash
# Build one game that carries BOTH this port and its parent (refinedstorage),
# because the item opens the parent's grid block entity and its tick. The
# launcher's `native-build` takes a folder of mods; `launcher-game.sh` takes one
# port, so this wrapper does the two-mod build and then exports it where
# `hosted workflow env (gh-slice.sh) universalgrid` looks.
#
#   ports/universalgrid/tools/bundle-game.sh build   # build + export
#   ports/universalgrid/tools/bundle-game.sh env     # the exports the e2e reads
#
# The control game is the same Nightly without any package: run
# `ports/tools/gh-slice.sh prepare (hosted) universalgrid` once, which exports it.
set -uo pipefail

TOOLS=$(cd "$(dirname "$0")" && pwd)
PORT=$(cd "$TOOLS/.." && pwd)
CAMPAIGN=$(cd "$PORT/../.." && pwd)
ROOT=$CAMPAIGN/ports

LAUNCHER_VERSION=0.2.110
LAUNCHER=$ROOT/_shared/bin/launcher-$LAUNCHER_VERSION/horizon-launcher
SDK_PIN=7ec3f5b46c2cd06bff377e8080bffef3e7edff19
PIN=${SDK_PIN:0:7}
E2E_ROOT=${HORIZON_E2E_ROOT:-$HOME/.cache/horizon-e2e}
DATA=$E2E_ROOT/root/data
CONFIG=$E2E_ROOT/root/config
HOME_DIR=$E2E_ROOT/root/home
VERSIONS=$DATA/horizon-launcher/versions
INSTANCE=${HORIZON_E2E_INSTANCE:-e2e}
NIGHTLY=nightly-2026-12-13-7ec3f5b

die() { echo "bundle-game: $*" >&2; exit "${2:-1}"; }

[ -x "$LAUNCHER" ] || die "blocked(launcher): $LAUNCHER is not installed" 2
[ -d "$VERSIONS/$NIGHTLY" ] || die "blocked(nightly): $NIGHTLY is not installed" 2
# The parent's sources. A sibling job may be mid-slice in the live tree (a
# half-registered block entity type crashes the game at load), so this can be
# pointed at a snapshot: `REFINEDSTORAGE_SRC=<dir>`. Default: the live port.
PARENT=${REFINEDSTORAGE_SRC:-$ROOT/refinedstorage}
[ -d "$PARENT" ] || die "blocked(refinedstorage): no port tree at $PARENT" 2
[ -f "$PARENT/horizon-mod.toml" ] || die "blocked(refinedstorage): no manifest at $PARENT" 2

launcher() {
    env XDG_DATA_HOME="$DATA" XDG_CONFIG_HOME="$CONFIG" HOME="$HOME_DIR" \
        "$LAUNCHER" "$@"
}

# The newest build carrying both mods, its manifest byte-identical to the port's.
built() {
    local tag newest="" newest_t=0
    for tag in "$VERSIONS"/native-"$PIN"-*; do
        [ -d "$tag" ] || continue
        [ -d "$tag/horizon-native-mods/refinedstorage" ] || continue
        cmp -s "$tag/horizon-native-mods/universalgrid/horizon-mod.toml" \
            "$PORT/horizon-mod.toml" || continue
        local t
        t=$(stat -c %Y "$tag")
        if [ "$t" -gt "$newest_t" ]; then newest=${tag##*/}; newest_t=$t; fi
    done
    [ -n "$newest" ] && echo "$newest"
}

export_version() { # tag outdir
    local tag=$1 out=$2 f
    rm -rf "$out"
    mkdir -p "$out" || die "cannot create $out" 3
    for f in "$VERSIONS/$tag"/horizon-client "$VERSIONS/$tag"/horizon-ctl \
             "$VERSIONS/$tag"/lib*.so "$VERSIONS/$tag"/horizon-wasm-std.wasm \
             "$VERSIONS/$tag"/research-lock.json "$VERSIONS/$tag"/PLAY.txt; do
        [ -e "$f" ] || continue
        ln -f "$f" "$out/" 2>/dev/null || cp -a "$f" "$out/"
    done
    [ -d "$VERSIONS/$tag/horizon-native-mods" ] && cp -a "$VERSIONS/$tag/horizon-native-mods" "$out/"
    [ -f "$VERSIONS/$tag/native-mods.json" ] && cp -a "$VERSIONS/$tag/native-mods.json" "$out/"
    [ -f "$out/horizon-client" ] || die "no horizon-client in $out" 9
}

env_block() {
    local out=$E2E_ROOT/$PIN/universalgrid
    printf 'export GAME=%q\n' "$out/horizon-client"
    printf 'export CTL=%q\n' "$out/horizon-ctl"
    printf 'export CONTROL_GAME=%q\n' "$E2E_ROOT/$PIN/control/horizon-client"
    printf 'export RES=%q\n' "$VERSIONS/$NIGHTLY/.local/horizon-client/26.3"
    printf 'export HORIZON_RES=%q\n' "$VERSIONS/$NIGHTLY/.local/horizon-client/26.3"
    printf 'export E2E_TMP=%q\n' "$E2E_ROOT/scratch"
    printf 'export SOCK=%q\n' "$E2E_ROOT/scratch/universalgrid-e2e.sock"
}

case "${1:-}" in
    build)
        bundle=$E2E_ROOT/scratch/universalgrid-bundle
        # Real copies: the launcher refuses a symlink inside a "content mod".
        # `target/` is disposable and never read by a build.
        rm -rf "$bundle"
        mkdir -p "$bundle/refinedstorage" "$bundle/universalgrid" || die "cannot create $bundle" 3
        for pair in "$PARENT:$bundle/refinedstorage" "$PORT:$bundle/universalgrid"; do
            src=${pair%%:*}
            dst=${pair#*:}
            tar -C "$src" -cf - --exclude=./target . | tar -C "$dst" -xf - \
                || die "cannot copy $src" 3
        done
        echo "bundle-game: native-build $bundle (refinedstorage + universalgrid)" >&2
        launcher native-build "$bundle" --instance "$INSTANCE" --trust-native-code --json >&2 \
            || die "native-build failed" 10
        tag=$(built) || die "native-build reported success but no version carries both mods" 10
        export_version "$tag" "$E2E_ROOT/$PIN/universalgrid"
        echo "bundle-game: $tag exported to $E2E_ROOT/$PIN/universalgrid" >&2
        env_block
        ;;
    env)
        tag=$(built) || die "no two-mod build; run: $0 build" 2
        echo "# built from $tag" >&2
        env_block
        ;;
    *) die "usage: $0 build|env" 64 ;;
esac
