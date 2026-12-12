# Personal/Project スコープ

PLMのインストールスコープについて説明します。

## スコープの種類

| スコープ | 説明 | 用途 |
|----------|------|------|
| **Personal** | ユーザーのホームディレクトリに配置 | 全プロジェクトで使用 |
| **Project** | プロジェクトディレクトリに配置 | 特定プロジェクトのみ |

## Personal の配置先を解決できない場合

`HOME` が未設定、空、空白のみ、または相対パスの場合、PLM は Personal の配置と列挙をスキップします。作業ディレクトリに `~` というフォルダは作成しません。非 UTF-8 でも絶対パスの `HOME` はそのまま使用します。OpenCode は絶対パスの `XDG_CONFIG_HOME` を優先するため、`HOME` がなくてもその配下に配置できます。

`plm sync` は同期元と同期先の両方で配置先を解決できるスコープだけを同期します。Personal が利用できなくても Project の配置先は変わりません。PLM のキャッシュや設定には別途、有効な `PLM_HOME` または `HOME` が必要です。`PLM_HOME` は Personal の配置先には使いません。

## 配置場所

### Codex

| 種別 | Personal | Project |
|------|----------|---------|
| Skills | `~/.codex/skills/` | `.codex/skills/` |
| Agents | `~/.codex/agents/` | `.codex/agents/` |
| Instructions | `~/.codex/AGENTS.md` | `AGENTS.md` |

### Copilot

| 種別 | Personal | Project |
|------|----------|---------|
| Skills | - | `.github/skills/` |
| Agents | `~/.copilot/agents/` | `.github/agents/` |
| Commands | - | `.github/prompts/` |
| Instructions | - | `.github/copilot-instructions.md` |

### Antigravity

| 種別 | Personal | Project |
|------|----------|---------|
| Skills | `~/.gemini/config/skills/` | `.agents/skills/` |
| Hooks | `~/.gemini/config/hooks.json` | `.agents/hooks.json` |

### Gemini CLI

| 種別 | Personal | Project |
|------|----------|---------|
| Skills | `~/.gemini/skills/` | `.gemini/skills/` |
| Instructions | `~/.gemini/GEMINI.md` | `GEMINI.md` |

> 公式は User `~/.agents/skills/` / Workspace `.agents/skills/` エイリアスも探索する（同一階層では `.agents/` が優先）。PLM の配置先は上表のまま。

### Cursor

| 種別 | Personal | Project |
|------|----------|---------|
| Skills | `~/.cursor/skills/` | `.cursor/skills/` |
| Agents | `~/.cursor/agents/` | `.cursor/agents/` |
| Commands | `~/.cursor/commands/` | `.cursor/commands/` |
| Instructions | - | `AGENTS.md` |
| Hooks | `~/.cursor/hooks.json` | `.cursor/hooks.json` |

### OpenCode

| 種別 | Personal | Project |
|------|----------|---------|
| Skills | `~/.config/opencode/skills/` | `.opencode/skills/` |
| Agents | `~/.config/opencode/agents/` | `.opencode/agents/` |
| Commands | `~/.config/opencode/commands/` | `.opencode/commands/` |
| Instructions | `~/.config/opencode/AGENTS.md` | `AGENTS.md` |

## スコープの選択

### コマンドラインでの指定

```bash
# Personalスコープ
plm install owner/repo --scope personal

# Projectスコープ（デフォルト）
plm install owner/repo --scope project
```

### インタラクティブ選択

`--scope`未指定時は選択UIが表示されます:

```
? Select scope:
> ( ) personal - ~/.codex/, ~/.copilot/, ~/.cursor/, ~/.config/opencode/
  (x) project  - .codex/, .github/, .cursor/, .opencode/
```

## 使い分けガイド

### Personal スコープを使う場合

- すべてのプロジェクトで共通して使いたいSkill
- 個人的なワークフローやツール
- チームで共有しないコンポーネント

```bash
# 個人的なコードフォーマッターを全プロジェクトで使用
plm install my-formatter --scope personal
```

### Project スコープを使う場合

- プロジェクト固有のコーディング規約
- チームで共有するコンポーネント
- リポジトリにコミットして共有したい場合

```bash
# チームで共有するリンターをプロジェクトにインストール
plm install team/linter --scope project
```

## Copilotの特殊事情

Copilotはグローバルファイル（`~/.copilot/`等）を直接読み込みません。Personalスコープでインストールした場合、VSCode設定への参照追加が必要です:

```json
// settings.json (User)
{
  "github.copilot.chat.codeGeneration.instructions": [
    {
      "file": "~/.copilot/agents/my-agent.agent.md"
    }
  ],
  "github.copilot.chat.codeGeneration.useInstructionFiles": true
}
```

PLMはPersonalスコープでのCopilotインストール時に、この設定を自動で追加します。

## デフォルト設定

> **⚠️ 未実装**: デフォルトスコープの設定機能（`~/.plm/config.toml` の `default_scope`）は未実装です。現在は `--scope` オプションで指定するか、未指定時の対話（TUI）選択を使用してください。

将来的に `~/.plm/config.toml` でデフォルトスコープを設定できるようにする予定です:

```toml
[general]
default_scope = "personal"  # または "project"
```

## 関連

- [concepts/targets](./targets.md) - ターゲット環境の詳細
- [reference/config](../reference/config.md) - 設定ファイル
