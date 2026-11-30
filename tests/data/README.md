# テスト用ビットストリーム

`tests/test_decoder.rs` で使用するビットストリームです。

## `bframe-320x240-h264.h264`

H.264 High Profile、320x240、30 フレームの Annex B ビットストリームです。
B フレームを 20 枚含むため、デコード結果の出力順は入力順と一致しません。
各フレームは単色で、フレーム番号 `n` の luma は `16 + (n % 20) * 7` です。
合成映像から生成したもので、外部データのライセンスは含みません。

次のコマンドで生成しています。

```bash
ffmpeg -y -f lavfi -i "color=c=black:s=320x240:r=30:d=1" \
  -vf "geq=lum=16+mod(N\,20)*7:cb=128:cr=128" \
  -c:v libx264 -profile:v high -pix_fmt yuv420p -bf 3 -g 30 -keyint_min 30 \
  -sc_threshold 0 -x264-params "aud=1:b-pyramid=normal:bframes=3" \
  -qp 10 -f h264 bframe-320x240-h264.h264
```

## `resolution-change-shrink-320x240-to-160x128-h264.h264`

H.264 High Profile の Annex B ビットストリームを 3 つ連結したものです。
先頭から 320x240 の 15 フレーム、160x128 の 15 フレーム、320x240 の 15 フレームが並びます。
各フレームは単色で、フレーム番号 `n` の luma は `16 + (n % 15) * 8` です。
解像度が縮小する方向の変更で、古い `DecodedFrame` を drop しても新しい CAPTURE バッファが
破壊されないことを検証するために使用します。
合成映像から生成したもので、外部データのライセンスは含みません。

次のコマンドで生成しています。

```bash
ffmpeg -y -f lavfi -i "color=c=black:s=320x240:r=30:d=0.5" \
  -vf "geq=lum=16+mod(N\,15)*8:cb=128:cr=128" \
  -c:v libx264 -profile:v high -pix_fmt yuv420p -bf 0 -g 15 -keyint_min 15 \
  -sc_threshold 0 -x264-params "aud=1" -qp 10 -f h264 a.h264
ffmpeg -y -f lavfi -i "color=c=black:s=160x128:r=30:d=0.5" \
  -vf "geq=lum=16+mod(N\,15)*8:cb=128:cr=128" \
  -c:v libx264 -profile:v high -pix_fmt yuv420p -bf 0 -g 15 -keyint_min 15 \
  -sc_threshold 0 -x264-params "aud=1" -qp 10 -f h264 b.h264
cat a.h264 b.h264 a.h264 > resolution-change-shrink-320x240-to-160x128-h264.h264
```

## `resolution-change-grow-320x240-to-1280x720-h264.h264`

H.264 High Profile の Annex B ビットストリームを 3 つ連結したものです。
先頭から 320x240 の 15 フレーム、640x480 の 15 フレーム、1280x720 の 15 フレームが並びます。
各フレームは単色で、フレーム番号 `n` の luma は `16 + (n % 15) * 8` です。
解像度が拡大する方向の変更で、古い `DecodedFrame` を drop しても新しい CAPTURE バッファが
破壊されないことを検証するために使用します。
合成映像から生成したもので、外部データのライセンスは含みません。

次のコマンドで生成しています。

```bash
ffmpeg -y -f lavfi -i "color=c=black:s=320x240:r=30:d=0.5" \
  -vf "geq=lum=16+mod(N\,15)*8:cb=128:cr=128" \
  -c:v libx264 -profile:v high -pix_fmt yuv420p -bf 0 -g 15 -keyint_min 15 \
  -sc_threshold 0 -x264-params "aud=1" -qp 10 -f h264 a.h264
ffmpeg -y -f lavfi -i "color=c=black:s=640x480:r=30:d=0.5" \
  -vf "geq=lum=16+mod(N\,15)*8:cb=128:cr=128" \
  -c:v libx264 -profile:v high -pix_fmt yuv420p -bf 0 -g 15 -keyint_min 15 \
  -sc_threshold 0 -x264-params "aud=1" -qp 10 -f h264 b.h264
ffmpeg -y -f lavfi -i "color=c=black:s=1280x720:r=30:d=0.5" \
  -vf "geq=lum=16+mod(N\,15)*8:cb=128:cr=128" \
  -c:v libx264 -profile:v high -pix_fmt yuv420p -bf 0 -g 15 -keyint_min 15 \
  -sc_threshold 0 -x264-params "aud=1" -qp 10 -f h264 c.h264
cat a.h264 b.h264 c.h264 > resolution-change-grow-320x240-to-1280x720-h264.h264
```
