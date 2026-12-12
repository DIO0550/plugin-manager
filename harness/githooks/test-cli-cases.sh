#!/usr/bin/env bash
# Cargo がない環境でもビルドと CLI テストの受け渡しを確認する。
set -euo pipefail
script="$(cd "$(dirname "$0")" && pwd)/test-cli.sh"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
cd "$tmp"
# Git フックから起動した場合も、元の作業ツリーには書き込まない。
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_COMMON_DIR CARGO_TARGET_DIR CARGO_BIN_EXE_plm
git init -q
export PATH="$PWD:$PATH"
cat >cargo <<'STUB'
#!/usr/bin/env bash
set -euo pipefail
case "$1" in
  build)
    [ "$*" = 'build --locked' ]
    [ -z "${FAIL_BUILD:-}" ] || exit 19
    mkdir -p "$(dirname "$EXPECTED")"
    touch "$EXPECTED"
    ;;
  test)
    [ -f "$EXPECTED" ]
    [ "$CARGO_BIN_EXE_plm" = "$EXPECTED" ]
    [ "$*" = 'test --locked cli::tests' ]
    echo tested
    ;;
  *) exit 2 ;;
esac
STUB
chmod +x cargo

export EXPECTED="$PWD/target/debug/plm"
[ "$(bash "$script" cli::tests)" = tested ]
echo 'ok   標準の出力先とテスト名を渡す'

export CARGO_TARGET_DIR="$PWD/build output" EXPECTED="$PWD/build output/debug/plm"
[ "$(bash "$script" cli::tests)" = tested ]
echo 'ok   スペースを含む CARGO_TARGET_DIR を使う'

export CARGO_TARGET_DIR='.target' EXPECTED="$PWD/.target/debug/plm.exe"
[ "$(bash "$script" cli::tests)" = tested ]
echo 'ok   相対パスと .exe 付きの実行ファイルを扱う'

status=0
output="$(FAIL_BUILD=1 bash "$script" cli::tests)" || status=$?
[ "$status" = 19 ]
[ -z "$output" ]
echo 'ok   ビルドに失敗したら古い実行ファイルでテストしない'
