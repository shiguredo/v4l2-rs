//! H.264 デコーダーのデコード結果と `user_data` の対応、および `timestamp_us` の重複拒否に関するテスト。
//!
//! このファイルのテストは Raspberry Pi の bcm2835-codec デバイス (`/dev/video10`) を必要とする。

use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use shiguredo_v4l2::v4l2_m2m::{
    DecodeInput, DecoderConfig, Error, FnDecodeHandler, H264Decoder, Resolution,
};

// B フレームを含む H.264 の Annex B ビットストリーム
const BFRAME_H264: &[u8] = include_bytes!("data/bframe-320x240-h264.h264");

// ストリームのフレーム数
const FRAME_COUNT: usize = 30;
// 投入するタイムスタンプの間隔 (30 FPS)
const FRAME_INTERVAL_US: i64 = 33_333;
// 単色フレームの luma 生成規則
const LUMA_BASE: f64 = 16.0;
const LUMA_STEP: f64 = 7.0;
const LUMA_CYCLE: usize = 20;
// 許容する luma の誤差
const LUMA_TOLERANCE: f64 = 2.0;
// 全体のタイムアウト
const TIMEOUT: Duration = Duration::from_secs(20);
// 出力が止まったと判断するまでの待ち時間
const IDLE_TIMEOUT: Duration = Duration::from_secs(2);
// 並べ替えの深さの上限。drain API がないため、末尾の最大 4 フレームは通知されない場合がある。
const MAX_REORDER_DEPTH: usize = 4;

// 表示位置 p のフレームをデコードしたアクセスユニットの入力 index。
// フィクスチャの各アクセスユニットのスライスヘッダの POC を昇順に並べて導出した。
const AU_ORDER: [i64; FRAME_COUNT] = [
    0, 3, 2, 4, 1, 7, 6, 8, 5, 11, 10, 12, 9, 15, 14, 16, 13, 18, 19, 17, 20, 23, 22, 24, 21, 27,
    26, 28, 25, 29,
];

struct OutputFrame {
    timestamp_us: i64,
    user_data: i64,
    average_luma: f64,
}

// Annex B の開始コードを走査し、AUD (NAL type 9) の位置でアクセスユニットを分割する。
fn split_access_units(data: &[u8]) -> Vec<&[u8]> {
    let mut aud_offsets = Vec::new();
    let mut i = 0;
    while i + 3 <= data.len() {
        let nal_offset = if data[i..].starts_with(&[0, 0, 0, 1]) {
            i + 4
        } else if data[i..].starts_with(&[0, 0, 1]) {
            i + 3
        } else {
            i += 1;
            continue;
        };
        if nal_offset < data.len() && data[nal_offset] & 0x1f == 9 {
            aud_offsets.push(i);
        }
        i = nal_offset + 1;
    }

    assert_eq!(
        aud_offsets.first().copied(),
        Some(0),
        "H.264 ストリームが AUD で始まっていません"
    );

    let mut units = Vec::new();
    for (n, &offset) in aud_offsets.iter().enumerate() {
        let end = aud_offsets.get(n + 1).copied().unwrap_or(data.len());
        units.push(&data[offset..end]);
    }
    units
}

// デコード済みフレームの Y 面の平均値を返す。
fn y_plane_average(data: &[u8], resolution: Resolution) -> f64 {
    let width = resolution.width as usize;
    let height = resolution.height as usize;
    let stride = resolution.stride as usize;
    assert!(
        data.len() >= stride * height,
        "デコード済みフレームのサイズが不足しています: len={}, stride={stride}, height={height}",
        data.len()
    );

    let mut sum = 0_u64;
    for y in 0..height {
        for x in 0..width {
            sum += data[y * stride + x] as u64;
        }
    }
    sum as f64 / (width * height) as f64
}

// アクセスユニットを入力バッファへコピーする。バッファが不足していれば即座に panic する。
fn fill_access_unit(buf: &mut [u8], access_unit: &[u8]) -> Option<usize> {
    assert!(
        access_unit.len() <= buf.len(),
        "アクセスユニットのサイズがバッファ容量を超えています: size={}, capacity={}",
        access_unit.len(),
        buf.len()
    );
    buf[..access_unit.len()].copy_from_slice(access_unit);
    Some(access_unit.len())
}

// B フレーム入りストリームをデコードし、出力フレームと解像度を返す。
fn decode_bframe_stream() -> (Vec<OutputFrame>, Resolution) {
    let access_units = split_access_units(BFRAME_H264);
    assert_eq!(
        access_units.len(),
        FRAME_COUNT,
        "アクセスユニット数が想定と異なります"
    );

    let (tx, rx) = mpsc::channel::<OutputFrame>();
    let resolution = Arc::new(Mutex::new(None::<Resolution>));

    let resolution_decoded = resolution.clone();
    let resolution_changed = resolution.clone();
    let mut decoder = H264Decoder::new(
        DecoderConfig {
            // B フレームの並べ替え中は CAPTURE バッファが滞留するため、
            // 既定の 4 では投入が詰まる。余裕を持たせる。
            output_buffer_count: 16,
            capture_buffer_count: 16,
            ..DecoderConfig::new()
        },
        FnDecodeHandler::<i64>::new(
            move |result| match result {
                Ok(frame) => {
                    let resolution = (*resolution_decoded
                        .lock()
                        .expect("解像度のロックに失敗しました"))
                    .expect("解像度が通知されていません");
                    let data = frame.data().expect("MMAP 出力のデータがありません");
                    let average_luma = y_plane_average(data, resolution);
                    let _ = tx.send(OutputFrame {
                        timestamp_us: frame.timestamp_us(),
                        user_data: *frame.user_data(),
                        average_luma,
                    });
                }
                Err(err) => panic!("デコードエラー: {err}"),
            },
            move |new_resolution| {
                *resolution_changed
                    .lock()
                    .expect("解像度のロックに失敗しました") = Some(new_resolution);
            },
        ),
    )
    .expect("デコーダーの初期化に失敗しました");

    let start = Instant::now();
    for (frame_no, access_unit) in access_units.iter().enumerate() {
        let timestamp_us = frame_no as i64 * FRAME_INTERVAL_US;

        // 出力バッファが一時的に枯渇する場合は、ポーラースレッドがバッファを返すまで待つ。
        loop {
            let result = decoder.decode(
                DecodeInput::Mmap(&mut |buf, _user_data| fill_access_unit(buf, access_unit)),
                timestamp_us,
                frame_no as i64,
            );
            match result {
                Ok(()) => break,
                Err(Error::NoAvailableBuffer) => {
                    assert!(
                        start.elapsed() < TIMEOUT,
                        "フレーム {frame_no} の投入がタイムアウトしました"
                    );
                    thread::sleep(Duration::from_millis(5));
                }
                Err(err) => panic!("フレーム {frame_no} の投入に失敗しました: {err}"),
            }
        }
        // デコーダーの処理を進める。
        thread::sleep(Duration::from_millis(5));
    }

    let mut outputs = Vec::new();
    let deadline = Instant::now() + TIMEOUT;
    // デコーダーは B フレームの並べ替えのため最後の数フレームを保持する。
    // これ以上出力が来なくなるまで回収する。
    loop {
        let now = Instant::now();
        assert!(now < deadline, "デコード結果の受信がタイムアウトしました");
        match rx.recv_timeout(IDLE_TIMEOUT) {
            Ok(output) => outputs.push(output),
            Err(mpsc::RecvTimeoutError::Timeout) => break,
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                panic!("デコード結果のチャネルが切断されました")
            }
        }
    }

    let resolution = *resolution.lock().expect("解像度のロックに失敗しました");
    let Some(resolution) = resolution else {
        panic!("解像度が通知されていません");
    };
    (outputs, resolution)
}

/// B フレームを含むストリームで、`user_data` と `timestamp_us` が対応するフレームの値になることを確認する。
#[test]
fn test_decode_bframe_user_data_mapping() {
    let (outputs, resolution) = decode_bframe_stream();

    assert_eq!(resolution.width, 320, "解像度の幅が想定と異なります");
    assert_eq!(resolution.height, 240, "解像度の高さが想定と異なります");
    assert!(
        outputs.len() >= FRAME_COUNT - MAX_REORDER_DEPTH,
        "出力フレーム数が不足しています: {}",
        outputs.len()
    );

    // フィクスチャが B フレームによる並べ替えを含むことを確認する。
    assert!(
        AU_ORDER.iter().enumerate().any(|(p, &au)| p as i64 != au),
        "フィクスチャが B フレームによる並べ替えを含んでいません"
    );

    for (output_index, output) in outputs.iter().enumerate() {
        // 出力はプレゼンテーション順になるため、単色フレームの luma が連番で並ぶ。
        let expected_luma = LUMA_BASE + ((output_index % LUMA_CYCLE) as f64) * LUMA_STEP;
        assert!(
            (output.average_luma - expected_luma).abs() <= LUMA_TOLERANCE,
            "出力 {output_index} の luma が想定と異なります: actual={:.3}, expected={expected_luma:.3}",
            output.average_luma
        );

        // user_data と timestamp_us は、表示位置に対応する入力アクセスユニットの値でなければならない。
        let expected_au = AU_ORDER[output_index];
        assert_eq!(
            output.user_data, expected_au,
            "出力 {output_index} の user_data が対応するアクセスユニットと一致しません: user_data={}, expected={expected_au}",
            output.user_data
        );
        assert_eq!(
            output.timestamp_us,
            expected_au * FRAME_INTERVAL_US,
            "出力 {output_index} の timestamp_us が対応するアクセスユニットと一致しません: timestamp_us={}, expected={}",
            output.timestamp_us,
            expected_au * FRAME_INTERVAL_US
        );
    }
}

/// 保留中のフレームと同じ `timestamp_us` を渡すと、投入前にエラーになることを確認する。
#[test]
fn test_decode_duplicate_timestamp_is_rejected() {
    let access_units = split_access_units(BFRAME_H264);
    assert!(
        access_units.len() >= 2,
        "アクセスユニットが 2 つ以上必要です"
    );

    let (started_tx, started_rx) = mpsc::channel::<()>();
    let (resume_tx, resume_rx) = mpsc::channel::<()>();
    let mut decoder = H264Decoder::new(
        DecoderConfig::new(),
        FnDecodeHandler::<i64>::new(
            |result| {
                if let Err(err) = result {
                    panic!("デコードエラー: {err}");
                }
            },
            move |_resolution| {
                let _ = started_tx.send(());
                // メインスレッドが重複投入を終えるまでポーラーを止める。
                // 送信側が drop された場合 (メインスレッドの panic 時) は即座に戻る。
                let _ = resume_rx.recv();
            },
        ),
    )
    .expect("デコーダーの初期化に失敗しました");

    // 解像度変更が通知されるまでフレームを投入する。コールバックは
    // 通知後にポーラーを止めるため、最後に投入したフレームは pending に残る。
    let start = Instant::now();
    let mut last_timestamp_us = 0;
    let mut started = false;
    for (frame_no, access_unit) in access_units.iter().enumerate() {
        let timestamp_us = frame_no as i64 * FRAME_INTERVAL_US;
        last_timestamp_us = timestamp_us;

        loop {
            let result = decoder.decode(
                DecodeInput::Mmap(&mut |buf, _user_data| fill_access_unit(buf, access_unit)),
                timestamp_us,
                frame_no as i64,
            );
            match result {
                Ok(()) => break,
                Err(Error::NoAvailableBuffer) => {
                    assert!(
                        start.elapsed() < TIMEOUT,
                        "フレーム {frame_no} の投入がタイムアウトしました"
                    );
                    thread::sleep(Duration::from_millis(5));
                }
                Err(err) => panic!("フレーム {frame_no} の投入に失敗しました: {err}"),
            }
        }

        if started_rx.try_recv().is_ok() {
            started = true;
            break;
        }
        thread::sleep(Duration::from_millis(5));
    }
    if !started {
        started_rx
            .recv_timeout(TIMEOUT)
            .expect("解像度変更が通知されませんでした");
    }

    let mut fill = |buf: &mut [u8], _user_data: &i64| fill_access_unit(buf, access_units[0]);
    let err = decoder
        .decode(DecodeInput::Mmap(&mut fill), last_timestamp_us, 1)
        .expect_err("重複した timestamp_us が拒否されませんでした");
    assert!(
        matches!(err, Error::InvalidFormat { .. }),
        "重複時のエラーが InvalidFormat ではありません: {err}"
    );

    // ポーラーを再開して、デコーダーを正常に drop できるようにする。
    drop(resume_tx);
}
