#!/bin/sh
# Fetches what comes with the app: English and the shared parts. "get.sh vi" also puts Vietnamese into packs/, as the app itself does on request.
# From Telegram's page, and checks that they are the ones this app was tested with.
set -eu
cd "$(dirname "$0")"
sum() { if command -v sha256sum >/dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d' ' -f1; }
while read -r want f; do
  [ -f "$f" ] && [ "$(sum "$f")" = "$want" ] && continue
  curl -fsSL --retry 5 --retry-all-errors "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models/$f.gz" | gunzip > "$f.part"
  [ "$(sum "$f.part")" = "$want" ] || { echo "$f: wrong content" >&2; exit 1; }
  mv "$f.part" "$f"
done <<EOF
93d31b5893148bc52012611ad0075fd84d1b51eee5b32bac8fca39fa1c8afdf3 en-es-it-pt.tzf
f6f4407b41e05e277e7f5cfd9b9ae957b1dfe763c6076a934734c0b448e09b31 silero_vad.onnx
fd4535843d26625a3267b5ca269e145007c62188da718672930bb409653e64bc tinylid.bin
0a1d94dd4580a67ba3a38946ff66681e2640bf02e411604410a12b6103896ac9 tinypar.tpar
EOF
[ "${1:-}" = vi ] || exit 0
mkdir -p ../packs && cd ../packs
[ -f vi.tzf ] && [ "$(sum vi.tzf)" = 6c4f2ad58ad6444bae8c636c98d0ed6ef8305f266bac5769d948dcb366ade31f ] && exit 0
curl -fsSL --retry 5 --retry-all-errors https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models/vi.tzf.gz | gunzip > vi.tzf
[ "$(sum vi.tzf)" = 6c4f2ad58ad6444bae8c636c98d0ed6ef8305f266bac5769d948dcb366ade31f ]
