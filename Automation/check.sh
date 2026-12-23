#!/usr/bin/env bash
# Every check this repository has. The hooks, CI and you all run this script.
#
#   check.sh             everything; run it before finishing a task
#   check.sh quick       formatting, crate rules, lints (pre-commit)
#   check.sh <stage>...  any of: format rules lint test docs demos outside
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

fail() {
    echo "check.sh: $*" >&2
    exit 1
}

log=$(mktemp)
trap 'rm -f "$log"' EXIT

format() {
    cargo fmt --all --check || fail "run 'cargo fmt --all'"
}

# What AGENTS.md says about crates, as far as a script can tell.
rules() {
    local crates name kind features direct tree
    crates=$(cargo metadata --format-version 1 --no-deps | jq -r '
        .packages[] | select(.manifest_path | test("/crates/")) | [
            .name,
            (.metadata.ouranos.kind // "missing"),
            (.features | keys | join(" ")) + " ",
            ([.dependencies[].name] | unique | join(" ")) + " "
        ] | @tsv')
    while IFS=$'\t' read -r name kind features direct; do
        [[ $name == ouranos_* ]] || fail "crates/$name: the name must start with ouranos_"
        grep -q "crates/$name)" README.md || fail "$name is missing from the table in README.md"
        grep -q 'include_str!("../README.md")' "crates/$name/src/lib.rs" ||
            fail "$name: lib.rs must include the README, so that its examples are tested"
        grep -qx '\[lints\]' "crates/$name/Cargo.toml" || fail "$name: add '[lints] workspace = true'"

        for dependency in $direct; do
            case $dependency in
            ouranos_rng) ;;
            ouranos_*) fail "$name depends on $dependency: feature crates never depend on each other" ;;
            bevy) fail "$name depends on all of bevy: name the bevy_* crates it needs" ;;
            esac
        done

        tree=(cargo tree --quiet --package "$name" --edges normal --prefix none)
        case $kind in
        pure)
            [[ " $features " != *" bevy "* ]] || fail "$name is pure, so it can't have a bevy feature"
            tree+=(--all-features)
            ;;
        stateful) [[ " $features " == *" bevy "* ]] || fail "$name is stateful, so it needs a bevy feature" ;;
        bevy) continue ;;
        *) fail "$name: set kind under [package.metadata.ouranos] to pure, stateful or bevy" ;;
        esac
        if "${tree[@]}" | grep '^bevy'; then
            fail "$name must build without Bevy by default"
        fi
    done <<<"$crates"
}

# One crate and one set of features at a time: built together, crates share their features, and
# a missing one goes unnoticed.
each_feature() {
    local command=$1
    shift
    cargo hack "$command" --quiet --workspace --exclude demos \
        --each-feature --exclude-features default "$@" >"$log" 2>&1 && return
    cat "$log" >&2
    exit 1
}

lint() {
    each_feature clippy --all-targets -- --deny warnings
}

run_tests() {
    each_feature test
    awk '/^test result: ok/ { total += $4 } END { print total " tests passed, counting each set of features" }' "$log"
}

docs() {
    RUSTDOCFLAGS="--deny warnings" cargo doc --quiet --no-deps --all-features
}

demos() {
    cargo clippy --quiet --package demos --all-targets -- --deny warnings
}

outside() {
    Automation/outside-game.sh
}

[ $# -gt 0 ] || set -- quick test docs demos outside
for stage in "$@"; do
    case $stage in
    quick) set -- format rules lint ;;
    *) set -- "$stage" ;;
    esac
    for step in "$@"; do
        echo "== $step"
        case $step in
        test) run_tests ;;
        format | rules | lint | docs | demos | outside) "$step" ;;
        *) fail "unknown stage '$step'" ;;
        esac
    done
done
