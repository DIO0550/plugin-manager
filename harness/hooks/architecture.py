"""Claude Code と Codex で、依存違反を修正するまで Git 操作を止める。"""

import json
from pathlib import Path
import re
import shlex
import subprocess
import sys


ROOT = Path(__file__).resolve().parents[2]
# 引用された区切り語の本文はシェルが展開しない。後続のコマンドは残す。
QUOTED_HEREDOC = re.compile(
    r"""(?m)(<<-?[ \t]*(['"])(\w+)\2[^\n]*\n)(?s:.*?)^\t*\3$"""
)
PREFIXES = {"env", "command", "exec", "if", "then", "else", "elif", "while", "until", "do", "{", "!"}
LINT_TIMEOUT_SECONDS = 540
INPUTS = ["src/*.rs", "tests/architecture.rs", "tests/architecture/*.rs", "Cargo.toml", "Cargo.lock"]


def is_git_write(command: str) -> bool:
    """Bash の入力を実行せず、通常の git commit / push とその連結を識別する。"""
    may_write = "git" in command and ("push" in command or "commit" in command)
    if not may_write:
        return False
    separators = ";&|()\n"
    shell = QUOTED_HEREDOC.sub(r"\1", command)
    lexer = shlex.shlex(shell, posix=True, punctuation_chars=separators)
    lexer.whitespace = " \t\r"
    lexer.commenters = ""
    try:
        words = iter(list(lexer))
    except ValueError:
        # ヒアドキュメント中の Rust のライフタイムなどで引用を分解できなければ、検査側に倒す。
        return True
    at_start = True
    for word in words:
        is_separator = bool(word) and not word.strip(separators)
        if is_separator:
            at_start = True
            continue
        is_command = at_start and "=" not in word and word not in PREFIXES
        if not is_command:
            continue
        at_start = False
        if Path(word).name != "git":
            continue
        for argument in words:
            if argument in ("-c", "-C", "--git-dir", "--work-tree"):
                next(words, None)
                continue
            if argument.startswith("-"):
                continue
            if argument in ("commit", "push"):
                return True
            break
    return False


if __name__ == "__main__":
    event = json.load(sys.stdin)
    match event["hook_event_name"]:
        case "PreToolUse":
            if not is_git_write(event["tool_input"]["command"]):
                sys.exit(0)
        case "Stop":
            if event["stop_hook_active"]:
                sys.exit(0)
            changes = subprocess.check_output(
                ["git", "status", "--porcelain", "--untracked-files=all", "--", *INPUTS],
                cwd=ROOT,
            )
            if not changes:
                sys.exit(0)
        case _:
            sys.exit("未対応のフックです")

    lint = subprocess.run(
        ["make", "lint-architecture"],
        cwd=ROOT,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        timeout=LINT_TIMEOUT_SECONDS,
    )
    if lint.returncode:
        print("依存検査に失敗しました。修正後に make lint-architecture を実行してください。", file=sys.stderr)
        sys.stderr.buffer.write(lint.stdout)
        sys.exit(2)
