# 変更履歴

- CHANGE
  - 後方互換のない変更
- ADD
  - 後方互換がある追加
- UPDATE
  - 後方互換がある変更
- FIX
  - バグ修正

## develop

- [CHANGE] `H264Decoder` の `timestamp_us` は保留中のフレーム間で一意であることを要求する
  - @melpon
- [UPDATE] `shiguredo_libcamera` を 2026.2.0 に更新する
  - @melpon
- [FIX] `H264Decoder` が B フレームを含むストリームで `user_data` とフレームの対応を誤る問題を修正する
  - @melpon
- [FIX] 解像度変更中に古い `DecodedFrame` が drop されると、古い CAPTURE バッファへの再キューが新しい CAPTURE バッファを破壊する問題を修正する
  - @melpon
- [FIX] コーデックの Drop 後にフレームの再キューが失敗した場合に、エラーが通知されず失われる問題を修正する
  - @melpon
- [FIX] `ImageConverter` が奇数解像度で `sizeimage` を不足させ、大きな解像度でオーバーフローする問題を修正する
  - @melpon
- [FIX] Poller が ioctl の `EINTR` で永久停止し、以降のフレームを受け取れなくなる問題を修正する
  - @melpon

### misc

- [ADD] `H264Decoder` の B フレーム時の `user_data` 対応と重複した `timestamp_us` の拒否を検証する実機テストを追加する
  - @melpon
- [ADD] `ImageConverter` の奇数解像度での変換と過大な解像度の拒否を検証する実機テストを追加する
  - @melpon

## 2026.2.0

**リリース日**: 2026-08-25

- [CHANGE] MSRV (rust-version) を 1.93 に上げる
  - @voluntas
- [FIX] 極端に大きな解像度で `yuv420_size()` が算術オーバーフローでパニックする問題を修正する
  - @voluntas
- [FIX] `yuv420_size()` が奇数 stride / height で平面分割と必要なバイト数が一致しない問題を修正する
  - @melpon
- [FIX] Poller がアイドル状態の `POLLERR` で busy loop に陥る問題を修正し、`POLLHUP` / `POLLNVAL` はデバイス切断として終了するようにする
  - @melpon
- [FIX] `EncodedFrame` / `DecodedFrame` / `ConvertedFrame` がコーデック本体より長寿命化すると、クローズ済み fd に ioctl が発行される問題を修正する
  - @melpon

### misc

- [ADD] フォーマット変換 API のパニック耐性を検証する fuzz ターゲットを追加する
  - @voluntas
- [UPDATE] prek の cargo test を pre-push のみで実行するように変更し、cargo clippy に `--all-targets` を追加する
  - @voluntas

## 2026.1.0

**リリース日**: 2026-06-23
