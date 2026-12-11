# Tái tạo môi trường Codex Cloud

Clone nhánh `lite/implementation` vào thư mục workspace. Nếu đã có checkout, dùng `git status --short --branch` để nhận diện thay đổi cục bộ trước khi cập nhật. [Nhánh dự án](https://github.com/huykhue-maker/ctdozlite/tree/lite/implementation)

Script dành cho Debian 13 x86-64. Cloud cần sẵn `apt-get`, `dpkg-deb`, `curl`, C/C++ compiler, `make`, `pkg-config`, `awk` và `sha256sum`. Script xác minh Rustup bằng SHA-256, cài Rust 1.100.1 và giải nén CMake/ALSA trong cache riêng bằng quyền thường. Mạng cần GitHub, Rust dist, crates.io và kho Debian.

Chạy từ thư mục gốc của bản clone.

```bash
setup_dir=/workspace/ctdozlite-setup
install -d -m 700 "$setup_dir"
install -m 644 docs/lite/cloud/env.sh "$setup_dir/env.sh"
install -m 755 docs/lite/cloud/install-cloud.sh "$setup_dir/install-cloud.sh"
bash "$setup_dir/install-cloud.sh"
source "$setup_dir/env.sh"
export CMAKE_POLICY_VERSION_MINIMUM=3.5
```

Nếu cache đã được khôi phục, có thể `source` trực tiếp rồi kiểm tra `rustc -V`, `cargo -V`, `cmake --version` và `pkg-config --modversion alsa`. Registry và build artifacts nằm trong `cache/` cạnh `env.sh`. Mặc định Cargo dùng bốn build jobs. Dùng `CTDOZLITE_BUILD_JOBS=2` trước khi `source` nếu bộ nhớ hạn chế.

```bash
python3 scripts/check_invariants.py
cargo test --locked --no-default-features --features lite
cargo test --locked --manifest-path tools/windows-testkit/Cargo.toml
rustup target add x86_64-pc-windows-msvc
cargo check --locked --manifest-path tools/windows-testkit/Cargo.toml \
  --target x86_64-pc-windows-msvc --all-targets
cargo build --locked --no-default-features --features lite,testkit-fixtures --bin TestKitFixture
fixture_dir=$(mktemp -d)
"$CARGO_TARGET_DIR/debug/TestKitFixture" "$fixture_dir" 0 1000,10000,50000
cat "$fixture_dir/evidence.json"
```

`cargo check` target MSVC trên Linux kiểm tra kiểu và các nhánh biên dịch Windows. Build PE, kiểm tra app-local DLL và chạy ZIP cần Windows CI. Dùng GitHub Actions cho gói x64. Giữ hồ sơ tạm, báo cáo cá nhân và cache ngoài Git. [Workflow Windows x64](../../.github/workflows/windows-lite.yml)
