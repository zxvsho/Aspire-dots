#!/usr/bin/env bash
set -euo pipefail

root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
cache="${XDG_CACHE_HOME:-$HOME/.cache}/aspire/tuigreet"
revision=01dfb274a87da6541569f78d9c5b2078689df7e9
mkdir -p "$cache"
src="$(mktemp -d "$cache/source.XXXXXX")"
trap 'rm -rf -- "$src"' EXIT

git -C "$src" init --quiet
git -C "$src" fetch --quiet --depth 1 https://github.com/tuigreet/tuigreet.git "$revision"
git -C "$src" checkout --quiet --detach FETCH_HEAD
git -C "$src" apply "$root/tuigreet-aspire.patch"
cargo build --locked --release -p tuigreet --manifest-path "$src/Cargo.toml" --target-dir "$cache/target" >&2
printf '%s\n' "$cache/target/release/tuigreet"
