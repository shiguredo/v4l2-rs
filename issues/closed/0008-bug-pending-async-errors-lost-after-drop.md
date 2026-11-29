# pending_async_errors が Drop 後に配送されず silently 失われる問題を修正する

- Created: 2026-08-21
- Completed: 2026-11-29
- Branch: feature/fix-pending-async-errors-lost-after-drop
- Polished: 2026-08-23

## 目的

`H264Encoder` / `H264Decoder` / `ImageConverter` は `Arc<Mutex<VecDeque<Error>>>` として `pending_async_errors` を持ち、`RequeueToken::requeue` の失敗を保持する設計だが、これを配送するのは Poller の `handle_event` 冒頭のみ。Drop は先に `Poller::stop` を呼ぶため、コーデック Drop 後にフレームが Drop されて追加された `requeue` 失敗は永久に配送されない。フレームを外部スレッドに配布したケースで発生する silent なエラー消失を修正する。

## 現状

- `src/encoder.rs::EncoderShared::drain_pending_async_errors` は `pending_async_errors` を drain するのみ
- 配送タイミングは `H264Encoder::handle_event` の冒頭 1 箇所のみ（`decoder.rs` / `converter.rs` も同型）
- `H264Encoder::drop` は先に `poller.stop()` を呼び、そのあと `pending_async_errors` の drain は行っていない
- コーデック Drop 後にフレームが別スレッドで Drop されて `RequeueToken::requeue` が失敗を積んでも、ハンドラーへ配送されず握りつぶされる（`issues/closed/0003-bug-frame-outlives-codec-fd.md` の別角度でもある）

## 設計方針

コーデック Drop 後はハンドラーが存在しない（`start_poller` が `handler.take()` で消費し、poller 停止とともに破棄される）ため、Drop 後の `requeue` 失敗はハンドラーへ配送できない。よって `RequeueToken::requeue` の失敗時に tracing のイベントを発行する。

- `RequeueToken::requeue` は enqueue 失敗時に、既存どおり `pending_async_errors` へ push する（コーデック生存中は `handle_event` 冒頭でユーザーへ配信される既存経路）
- これに加えて、enqueue 失敗時に `tracing::error!` でイベントを発行する。メッセージは英語とし、バッファインデックスとエラーを構造化フィールドに含める。これにより、コーデック Drop 後に配信不能になっても、subscriber を設定した利用者はエラーを観測できる
- ログは shiguredo-rust 規約に従って tracing を使う。subscriber を設定していないアプリケーションではイベントは破棄されるが、ライブラリが利用者の同意なく標準エラー出力へ書くよりも、出力先の決定を利用者に委ねる方が適切である
- `eprintln!` は採用しない。ライブラリがプロセスの標準エラー出力へ直接書くと、利用者は出力の有無・出力先・フォーマットを制御できない
- `Cargo.toml` に `tracing = "0.1"` を追加する
- コーデック Drop 側（`H264Encoder::drop` 等）の変更は不要。Drop 時点で drain しても、その後に積まれるエラーは捕捉できないため
- `flush_errors(&mut H)` のような明示 API は不採用。handler は `start_poller` の `handler.take()` で poller スレッドのクロージャに移動済みであり、ユーザーが `&mut H` を渡せないため
- `issues/closed/0003-bug-frame-outlives-codec-fd.md` は案 A（`CaptureQueue` / `OutputQueue` / `BufferSet` の fd を `Arc<OwnedFd>` に変更して共有）で確定済み（案 B の `!Send` 化、案 C の無効化フラグは不採用）。0003 適用後、コーデック Drop 後の `requeue` は open 済み fd への QBUF になり「成功するか EINVAL」を返す。成功時はエラーが発生せず、EINVAL 時のみ本 issue の対象（push + tracing イベントの発行）となる

## 完了条件

- コーデック Drop 後にフレームが Drop されて `requeue` が失敗した場合でも、`tracing::error!` のイベントが発行され、subscriber を設定した利用者がエラーを観測できる
- 通常運用でパフォーマンスへの影響が無視できる
- `cargo test --workspace` および `cargo clippy --workspace --all-targets -- -D warnings` が成功する

## 変更対象

- `Cargo.toml` / `Cargo.lock`（`tracing` の追加）
- `src/encoder.rs`（`RequeueToken::requeue` への tracing イベント追加）
- `src/decoder.rs`（同上）
- `src/converter.rs`（同上）
- `CHANGES.md`（`[FIX]` として追加）

## 解決方法

`RequeueToken::requeue` の再キュー失敗時に `tracing::error!` のイベントを発行するようにした。`pending_async_errors` への push は既存どおり行い、コーデック生存中は既存の経路でハンドラーへ配送される。

- `Cargo.toml` に `tracing = "0.1"` を追加した
- `src/encoder.rs` / `src/decoder.rs` / `src/converter.rs` の `RequeueToken::requeue` で、失敗時に `index` と `error` フィールドを持つ `tracing::error!` イベントを発行する
- subscriber を設定していないアプリケーションではイベントは破棄されるが、ライブラリが標準エラー出力へ直接書かず、出力先の決定を利用者に委ねる設計とした
