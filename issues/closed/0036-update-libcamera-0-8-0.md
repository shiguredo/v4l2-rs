# shiguredo_libcamera を 2026.2.0 に更新して libcamera 0.8.0 に対応する

- Created: 2026-11-29
- Completed: 2026-11-29
- Branch: feature/update-libcamera-0-8-0
- Polished:

## 目的

Raspberry Pi OS trixie の libcamera 0.8.0 で `v4l2_m2m_libcamera_encode` をビルドできるようにし、CI の `Build (aarch64)` と Raspberry Pi 上の `Run libcamera_encode` を復旧する。

## 現状

- CI run [46237005306](https://github.com/shiguredo/v4l2-rs/actions/runs/46237005306) の `Build (aarch64)` で `Check` が失敗し、`Verify (Raspberry Pi)` は build 失敗のため実行されていない。
- sysroot には `libcamera-dev 0.8.0+rpt20261104-1` がインストールされる。
- `examples/v4l2_m2m_libcamera_encode/Cargo.toml` は `shiguredo_libcamera = "2026.1.0"` を指定しており、`Cargo.lock` も 2026.1.0 のまま。
- `shiguredo_libcamera 2026.1.0` の C++ ビルドは `-std=c++17` で行われ、libcamera 0.8.0 のヘッダが要求する `std::span` (C++20) を解釈できず、ビルドに失敗する。
- `shiguredo_libcamera 2026.2.0` が公開されている。crate の `build.rs` は C++20 を指定し、`std::span` を使う API に追従している。
- 2026-10-23 と 2026-10-26 の schedule CI も同じ失敗をしており、今回の変更に起因する新規の失敗ではない。

## 設計方針

- `shiguredo_libcamera` を 2026.2.0 に更新し、`Cargo.lock` を再生成する。
- 2026.2.0 で API 差分があれば `examples/v4l2_m2m_libcamera_encode/src/main.rs` を追従させる。
- 2026.2.0 でも libcamera 0.8.0 に対応できない場合は `shiguredo_libcamera` 側に issue を作り、修正版を取り込む。CI から `v4l2_m2m_libcamera_encode` を恒久的に除外する回避策は取らない。
- C++ 標準や sysroot のパッケージをこのリポジトリ側で場当たり的に変更するのではなく、crate の対応版への更新を優先する。

## 完了条件

- `cargo check --workspace --target aarch64-unknown-linux-gnu` が成功する。
- `cargo clippy --workspace --all-targets --target aarch64-unknown-linux-gnu -- -D warnings` が成功する。
- `cargo build -p v4l2_m2m_libcamera_encode --target aarch64-unknown-linux-gnu --release` が成功する。
- CI の `Build (aarch64)` と `Verify (Raspberry Pi)` の `Run libcamera_encode` が成功する。
- 実機で `cargo test --workspace` から `--exclude v4l2_m2m_libcamera_encode` を外しても成功する。

## 解決方法

`shiguredo_libcamera` を 2026.2.0 に更新し、`Cargo.lock` を再生成した。2026.2.0 は C++20 でビルドされ、libcamera 0.8.0 の `std::span` を使う API に対応している。example の Rust コードに API 差分はなく、変更は不要だった。`CHANGES.md` に `[UPDATE]` を追加した。

Raspberry Pi (libcamera 0.8.0) で `cargo check --workspace`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo build -p v4l2_m2m_libcamera_encode --release`、`cargo test --workspace` が成功することを確認した。

## 変更対象

- `examples/v4l2_m2m_libcamera_encode/Cargo.toml`
- `Cargo.lock`
- `examples/v4l2_m2m_libcamera_encode/src/main.rs` (API 差分がある場合)
- `CHANGES.md` (`[UPDATE]`)
