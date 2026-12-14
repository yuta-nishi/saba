# saba

A browser built while reading 『［作って学ぶ］ブラウザのしくみ』. It runs as a GUI application on Wasabi OS.

Each chapter is implemented on its own branch and merged into `main` through a pull request.

## Layout

The browser core and the OS-side runtime (ELF loader, syscalls, framebuffer mapping) are kept in separate repositories.

```text
.
├── src/     # saba: the application (std), entry point and I/O implementations
└── core/    # saba_core: browser core logic (no_std + alloc)
```

`saba_core` has no OS dependencies. The HTTP client is a trait there; the `std` implementation lives in `src/`.

## Development

The same code runs on the host for development.

```sh
cargo test --workspace
cargo clippy --workspace --all-targets
cargo run -- http://127.0.0.1:8000/index.html
```

Hostnames are not resolved yet, so pass an IP literal.

## Cross-compiling for Wasabi OS

Wasabi runs static non-PIE ELF binaries built for the Linux ABI, so the target is `x86_64-unknown-linux-musl`. Linker settings live in `.cargo/config.toml`.

```sh
cargo build --release --target x86_64-unknown-linux-musl
# -> target/x86_64-unknown-linux-musl/release/saba
```

The toolchain is pinned in `rust-toolchain.toml`.
