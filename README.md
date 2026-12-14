# saba

A browser built while reading 『［作って学ぶ］ブラウザのしくみ』. It runs as a GUI application on Wasabi OS.

Each chapter is implemented on its own branch and merged into `main` through a pull request.

## Layout

The browser core and the runtime environment on Wasabi OS (the `noli` dependency and build steps) are kept in separate repositories. This repository is a Cargo workspace that only contains the browser core.

```text
.
└── core/    # saba_core: browser core logic (no_std)
```

## Development

```sh
cargo test -p saba_core
cargo clippy -p saba_core --all-targets
```

The toolchain is pinned in `rust-toolchain.toml`.
