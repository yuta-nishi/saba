# saba

[『作って学ぶ］ブラウザのしくみ』](https://amzn.asia/d/dcEmU3E)を読みながら実装するブラウザ。Wasabi OS上で動くGUIアプリケーションとして作る。

実装は章ごとにブランチを切り、PRで`main`に積み上げる。

## 構成

ブラウザ本体と、Wasabi OS上の実行環境（`noli`の依存やビルド手順）は別のリポジトリで管理する。このリポジトリはブラウザのコアロジックのみを持つCargo workspace。

```
.
└── core/    # saba_core: ブラウザのコアロジック（no_std）
```

## 開発

```sh
cargo test -p saba_core
cargo clippy -p saba_core --all-targets
```

ツールチェーンは`rust-toolchain.toml`で固定している。
