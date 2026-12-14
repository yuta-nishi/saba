# saba

[『［作って学ぶ］ブラウザのしくみ』](https://amzn.asia/d/dcEmU3E)を読みながら実装するブラウザアプリ。Wasabi OS上で動くGUIアプリケーションとして作る。

実装は章ごとにブランチを切り、PRで`main`に積み上げる。

## 構成

アプリ本体とブラウザエンジンを分離したCargo workspaceにする。

```
.
├── src/          # アプリ本体（エントリポイント、noli依存）
└── core/         # saba_core: ブラウザのコアロジック（no_std）
```

今後、ネットワーク層とUI層は`net/`、`ui/`に追加する。

## ツールチェーン

`rust-toolchain.toml`はstable（`1.100.1`固定）。`saba_core`の開発・テストはstableで行う。

Wasabi向けバイナリのビルドだけnightlyが必要（`noli`の依存であるwasabiの`font`が`#![feature(proc_macro_span)]`を使うため）。`run_on_wasabi.sh`が`RUSTUP_TOOLCHAIN=nightly`を設定するので通常は意識しなくてよい。

## ビルド

ホスト環境と target が異なるため、`cargo run`では動かない。Wasabi OSのダウンロードと実行を含むヘルパースクリプトを使う。

```sh
./run_on_wasabi.sh
```

`core`のテストはホスト上で実行する。

```sh
cargo test -p saba_core
```
