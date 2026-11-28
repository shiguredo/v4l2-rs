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
