#!/usr/bin/env bash
# 単体テスト内の assert_cmd がテスト実行ファイルから plm の場所を誤って推測するのを防ぐ。
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
cargo build --locked

target="${CARGO_TARGET_DIR:-target}"
binary="$(cd "$target/debug" && pwd)/plm"
if [ -f "$binary.exe" ]; then
  binary="$binary.exe"
fi
CARGO_BIN_EXE_plm="$binary" cargo test --locked "$@"
