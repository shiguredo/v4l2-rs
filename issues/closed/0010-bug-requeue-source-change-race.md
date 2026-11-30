# RequeueToken::requeue と handle_source_change の race で stale な QBUF / REQBUFS が新規バッファ再確保を壊す問題を修正する

- Created: 2026-08-21
- Completed: 2026-11-30
- Branch: feature/fix-requeue-source-change-race
- Polished: 2026-08-23

## 目的

`src/decoder.rs` の `H264Decoder::handle_source_change` と `src/decoder.rs` の `RequeueToken::requeue` の間の race を解消する。

古い `DecodedFrame` が drop されたときの QBUF が、新しい CAPTURE バッファの QBUF と競合すると、SOURCE_CHANGE のバッファ再確保が失敗する。また、古い `CaptureQueue` の drop が `REQBUFS(count=0)` を発行すると、同じ fd / buffer type の新しいバッファを解放してしまう。

## 現状

- `src/decoder.rs` の `RequeueToken::requeue` は `CaptureQueue::enqueue` を呼ぶ
- `src/queue.rs` の `CaptureQueue::enqueue` は runtime ロックを取らずに `VIDIOC_QBUF` を発行する
- `H264Decoder::handle_source_change` は CAPTURE キューを外して `REQBUFS` で新しいバッファを確保する
- 古い `DecodedFrame` は古い `Arc<CaptureQueue>` を保持しているため、`handle_source_change` の途中でも `enqueue` が呼ばれ得る
- タイミング次第で、新しい `REQBUFS` の後に古いインデックスへの QBUF が入り、新しい CAPTURE バッファが QUEUED 状態になって `enqueue_all` が EINVAL で失敗する
- 古い `CaptureQueue` の最後の参照が drop されると、`BufferSet::drop` の `REQBUFS(count=0)` が新しいバッファを解放する

## 設計方針

CAPTURE キューごとに有効状態を持ち、再キューとキュー無効化を同じロックで直列化する。

- `src/queue.rs` の `CaptureQueue` に `active: Mutex<bool>` を追加する
- `CaptureQueue::enqueue` は `active` をロックし、false なら QBUF せずに成功を返す。true の間はロックを保持したまま QBUF する
- `CaptureQueue::deactivate` は `active` を false にする
- `H264Decoder::handle_source_change` は古い CAPTURE キューを `deactivate` してから STREAMOFF し、その後で新しいバッファを `REQBUFS` で確保する
- `RequeueToken` は `Arc<CaptureQueue>` と index だけを保持し、runtime ロックや `Weak` を使わない
- `BufferSet::drop` の自動 `REQBUFS(count=0)` を削除する。古いキューの drop が新しいバッファを解放しないようにする
- `H264Decoder::drop` では現在の CAPTURE キューを `deactivate` してから STREAMOFF する

これにより、再キューが `deactivate` より前に始まった場合は STREAMOFF 前の QBUF になり、後に始まった場合は QBUF がスキップされる。新しい `REQBUFS` の後に stale な QBUF が入る経路がなくなる。

### poison の扱い

`active` を保護する `Mutex` が poison 状態になった場合は、回復せず panic する。

- `CaptureQueue::enqueue` と `CaptureQueue::deactivate` の `lock()` は `expect("capture queue lock poisoned")` とする
- `into_inner()` で poison を無視して処理を続けない
- poison はロック保持中の panic を意味し、CAPTURE キューの状態を正常とみなせないため
- `DecodedFrame` の drop 中に poison を踏んだ場合の二重 panic による abort は許容する

ロック内で panic しないことを不変条件にはしない。将来の変更でロック内に panic が入る可能性を排除できないため、poison を検出した時点で panic する。

## 前提

古い `DecodedFrame` が CAPTURE バッファを保持したまま新しい `REQBUFS` を発行するため、`V4L2_BUF_CAP_SUPPORTS_ORPHANED_BUFS` に対応したドライバーが必要になる。

bcm2835-codec では次のことを実機で確認済み。

- `REQBUFS` の `capabilities` に `V4L2_BUF_CAP_SUPPORTS_ORPHANED_BUFS` が含まれる
- CAPTURE バッファを mmap したまま再度 `REQBUFS` を発行しても成功する

ORPHANED 非対応のドライバーでは `REQBUFS` が EBUSY になる。その場合はエラーとして返し、stale QBUF によるバッファ破壊は発生させない。

## 完了条件

- SOURCE_CHANGE 処理中に古い `DecodedFrame` が drop されても、古いキューへの stale QBUF が新しい CAPTURE バッファを壊さない
- 古い `CaptureQueue` の drop が `REQBUFS(count=0)` を発行しない
- 解像度変更中に古い `DecodedFrame` を保持したまま新しい解像度へ移行するテストが成功する
- `cargo test --workspace` および `cargo clippy --workspace --all-targets -- -D warnings` が成功する

## 変更対象

- `src/decoder.rs`（`RequeueToken` / `H264Decoder::handle_source_change` / `H264Decoder::drop`）
- `src/buffer.rs`（`BufferSet::drop` の自動 `REQBUFS(count=0)` 削除）
- `src/queue.rs`（`CaptureQueue` の active 状態）
- `tests/test_decoder.rs`（解像度変更中の古いフレーム保持テスト）
- `CHANGES.md`

## 解決方法

- `CaptureQueue` に `active: Mutex<bool>` を追加し、`enqueue` と `deactivate` を同じロックで直列化した
- `H264Decoder::handle_source_change` は古い CAPTURE キューを `deactivate` してから STREAMOFF し、新しいバッファを `REQBUFS` で確保するようにした
- `BufferSet::drop` の自動 `REQBUFS(count=0)` を削除し、古いキューの drop が新しいバッファを解放しないようにした
- `H264Decoder::drop` でも現在の CAPTURE キューを `deactivate` するようにした
- poison 状態は `into_inner()` で回復せず、`expect("capture queue lock poisoned")` で panic するようにした
- bcm2835-codec で ORPHANED 対応と、mmap 保持中の再 `REQBUFS` 成功を実機確認した
- 解像度変更中に古い `DecodedFrame` を保持する縮小・拡大テストを追加した

`cargo test --workspace`、`cargo clippy --workspace --all-targets -- -D warnings`、
`cargo fmt --all -- --check` が Raspberry Pi で成功することを確認した。
