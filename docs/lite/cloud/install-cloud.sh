#!/usr/bin/env bash
set -euo pipefail
umask 077

source "$(dirname -- "${BASH_SOURCE[0]}")/env.sh"
source /etc/os-release
if [[ "$ID" != debian || "$VERSION_ID" != 13 || "$(uname -m)" != x86_64 ]]; then
    printf 'This setup expects Debian 13 x86_64.\n' >&2
    exit 1
fi

for tool in apt-get awk cc c++ curl dpkg-deb make pkg-config sha256sum; do
    command -v "$tool" >/dev/null || { printf 'Missing base tool: %s\n' "$tool" >&2; exit 1; }
done

cache="$CTDOZLITE_SETUP_DIR/cache"
sysroot="$cache/debian"
downloads="$cache/downloads"
mkdir -p "$downloads" "$CARGO_TARGET_DIR" "$CTDOZLITE_SETUP_DIR/logs"
rustup_init="$downloads/rustup-init-1.29.3"
rustup_hash=b1c8cb14e30889e7e2999e6b69e62d9e9b9ffc0f4df8180564d306d9680e6c55
if [[ ! -x "$CARGO_HOME/bin/rustup" ]]; then
    if [[ ! -f "$rustup_init" ]]; then
        curl --fail --silent --show-error --retry 3 --proto '=https' \
            https://static.rust-lang.org/rustup/archive/1.29.3/x86_64-unknown-linux-gnu/rustup-init \
            -o "$rustup_init.tmp"
        printf '%s  %s\n' "$rustup_hash" "$rustup_init.tmp" | sha256sum --check -
        mv -- "$rustup_init.tmp" "$rustup_init"
    fi
    printf '%s  %s\n' "$rustup_hash" "$rustup_init" | sha256sum --check -
    chmod u+x "$rustup_init"
    "$rustup_init" -y --no-modify-path --profile minimal --default-toolchain none
fi

if ! rustup run "$RUSTUP_TOOLCHAIN" rustc --version >/dev/null 2>&1 ||
   ! rustup run "$RUSTUP_TOOLCHAIN" rustfmt --version >/dev/null 2>&1 ||
   ! rustup run "$RUSTUP_TOOLCHAIN" cargo-clippy --version >/dev/null 2>&1; then
    rustup toolchain install "$RUSTUP_TOOLCHAIN" --profile minimal --component rustfmt --component clippy
fi

if [[ ! -f "$sysroot/.ctdozlite-ready" ]] || ! cmake --version >/dev/null 2>&1 ||
   ! pkg-config --exists alsa; then
    apt_dir="$cache/apt"
    mkdir -p "$apt_dir/lists/partial"
    cat > "$apt_dir/sources.list" <<'SOURCES'
deb [arch=amd64 signed-by=/usr/share/keyrings/debian-archive-keyring.gpg] https://deb.debian.org/debian trixie main
deb [arch=amd64 signed-by=/usr/share/keyrings/debian-archive-keyring.gpg] https://deb.debian.org/debian-security trixie-security main
SOURCES
    # Keep this metadata-only update from running the system cache cleanup hook.
    printf '%s\n' '#clear APT::Update::Post-Invoke;' > "$apt_dir/local.conf"
    apt_opts=(
        -c "$apt_dir/local.conf"
        -o "Dir::Etc::sourcelist=$apt_dir/sources.list"
        -o Dir::Etc::sourceparts=-
        -o "Dir::State::lists=$apt_dir/lists"
        -o Acquire::Languages=none
        -o APT::Update::Error-Mode=any
    )
    apt-get "${apt_opts[@]}" update
    stage="$(mktemp -d "$cache/debian-stage.XXXXXX")"
    trap 'rm -rf -- "$stage"' EXIT
    mkdir -p "$stage/root"
    cd -- "$stage"
    apt-get "${apt_opts[@]}" download cmake cmake-data librhash1 libuv1t64 libasound2-dev libasound2t64
    for deb in ./*.deb; do
        dpkg-deb --extract "$deb" "$stage/root"
        dpkg-deb --show "$deb" >> "$stage/root/packages.tsv"
    done
    pc="$stage/root/usr/lib/x86_64-linux-gnu/pkgconfig/alsa.pc"
    # Resolve paths relative to the extracted .pc file so the cache is relocatable.
    sed -i 's|^prefix=/usr$|prefix=${pcfiledir}/../../..|' "$pc"
    mkdir -p "$sysroot"
    cp -a "$stage/root/." "$sysroot/"
    touch "$sysroot/.ctdozlite-ready"
    cd -- "$CTDOZLITE_SETUP_DIR"
fi

rustc --version
cargo --version
rustfmt --version
cargo clippy --version
cmake --version
pkg-config --modversion alsa
pkg-config --cflags --libs alsa
cat "$sysroot/packages.tsv"
