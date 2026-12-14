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

## ビルド

ホスト環境と target が異なるため、`cargo run`では動かない。Wasabi OSのダウンロードと実行を含むヘルパースクリプトを使う。

```sh
./run_on_wasabi.sh
```

`core`のテストはホスト上で実行する。

```sh
cargo test -p saba_core
```
