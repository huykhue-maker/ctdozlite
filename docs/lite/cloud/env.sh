# Source this file from Bash before building.
CTDOZLITE_SETUP_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)"
export CTDOZLITE_SETUP_DIR
export CARGO_HOME="$CTDOZLITE_SETUP_DIR/cache/cargo"
export RUSTUP_HOME="$CTDOZLITE_SETUP_DIR/cache/rustup"
export RUSTUP_TOOLCHAIN=1.100.1
export CARGO_TARGET_DIR="$CTDOZLITE_SETUP_DIR/cache/target"
export CARGO_BUILD_JOBS="${CTDOZLITE_BUILD_JOBS:-4}"
export CARGO_REGISTRIES_CRATES_IO_PROTOCOL=sparse
_ctdozlite_sysroot="$CTDOZLITE_SETUP_DIR/cache/debian"
export PATH="$CARGO_HOME/bin:$_ctdozlite_sysroot/usr/bin:$PATH"
export PKG_CONFIG_PATH="$_ctdozlite_sysroot/usr/lib/x86_64-linux-gnu/pkgconfig${PKG_CONFIG_PATH:+:$PKG_CONFIG_PATH}"
export LD_LIBRARY_PATH="$_ctdozlite_sysroot/usr/lib/x86_64-linux-gnu${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
unset _ctdozlite_sysroot
