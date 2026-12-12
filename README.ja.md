# PLM - Plugin Manager CLI

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)
[![Rust](https://img.shields.io/badge/rust-2021-orange.svg)](https://www.rust-lang.org/)

AIコーディングアシスタント（OpenAI Codex、VSCode Copilot、Google Antigravity、Gemini CLI）のプラグインを統合管理するRust製CLIツールです。Claude Code Pluginsをインポートして他の環境にデプロイできます。Skills、Agents、Prompts、Instructionsのダウンロード、インストール、同期をシームレスに行えます。

[English README](README.md)

## 特徴

- **マルチ環境対応**: OpenAI Codex、VSCode Copilot、Google Antigravity、Gemini CLI、Cursor、OpenCode にプラグインを単一ツールでデプロイ
- **Claude Code Pluginインポート**: 既存のClaude Code Pluginsをインポートして他の環境で使用
- **コンポーネントタイプ**: Skills、Agents、Prompts、Instructionsに対応
- **マーケットプレイス連携**: マーケットプレイスからプラグインを検索・インストール
- **スコープ管理**: 個人レベル（`~/.codex/`、`~/.copilot/`、`~/.gemini/antigravity/`、`~/.gemini/skills/`）またはプロジェクトレベル（`.codex/`、`.github/`、`.gemini/skills/`）でインストール
- **TUIインターフェース**: 対話型ターミナルUIでプラグインを管理
- **環境間同期**: 異なる環境間でプラグインを同期

## インストール

### インストールスクリプト（Linux / macOS）

最も簡単な方法は、[GitHub Releases](https://github.com/DIO0550/plugin-manager/releases) からプラットフォームに合ったビルド済みバイナリをダウンロードして `~/.local/bin` に配置するインストールスクリプトです：

```bash
curl -fsSL https://raw.githubusercontent.com/DIO0550/plugin-manager/main/scripts/install.sh | sh
```

環境変数でカスタマイズ可能：

```bash
# 特定のバージョンをインストール
PLM_VERSION=v0.5.0 curl -fsSL https://raw.githubusercontent.com/DIO0550/plugin-manager/main/scripts/install.sh | sh

# 配置先ディレクトリを変更
PLM_INSTALL_DIR=/usr/local/bin curl -fsSL https://raw.githubusercontent.com/DIO0550/plugin-manager/main/scripts/install.sh | sudo -E sh
```

配置先ディレクトリが `PATH` に含まれていない場合、スクリプトが `$SHELL` を見て `.bashrc` / `.zshrc` / `~/.config/fish/config.fish` のいずれかに `export PATH=...` 行を自動追記します（冪等）。`PLM_NO_MODIFY_PATH=1` を設定すると追記をスキップし、追記行を表示するだけになります。

### 手動ダウンロード

[Releases ページ](https://github.com/DIO0550/plugin-manager/releases) からアーカイブをダウンロードして `plm` バイナリを展開してください：

```bash
# 例: Linux x86_64
VERSION=v0.5.0
curl -fsSL -o plm.tar.gz \
  "https://github.com/DIO0550/plugin-manager/releases/download/${VERSION}/plm-${VERSION}-x86_64-unknown-linux-gnu.tar.gz"
tar xzf plm.tar.gz
install -m 0755 plm ~/.local/bin/plm
```

対応ターゲット：

| OS | アーキテクチャ | アセット拡張子 |
|----|----------------|----------------|
| Linux  | x86_64  | `x86_64-unknown-linux-gnu.tar.gz` |
| Linux  | aarch64 | `aarch64-unknown-linux-gnu.tar.gz` |
| macOS  | x86_64  | `x86_64-apple-darwin.tar.gz` |
| macOS  | aarch64 | `aarch64-apple-darwin.tar.gz` |
| Windows | x86_64 | `x86_64-pc-windows-gnu.zip` |

### ソースからビルド

```bash
git clone https://github.com/DIO0550/plugin-manager.git
cd plugin-manager
cargo build --release
```

バイナリは `target/release/plm` に生成されます。

### 必要要件

- Rust 2021 エディション以降（ソースからビルドする場合のみ）
- Git（プラグインダウンロード用）

## クイックスタート

```bash
# GitHubからプラグインをインストール
plm install owner/repo

# ターゲットとスコープを指定してインストール
plm install owner/repo --target codex --scope personal

# インストール済みプラグイン一覧
plm list

# TUIでプラグイン管理
plm managed
```

## コマンド一覧

### 基本コマンド

| コマンド | 説明 | 詳細 |
|---------|------|------|
| `install` | プラグインをインストール | GitHub (`owner/repo`) またはマーケットプレイス (`plugin@market`) から |
| `list` | インストール済みプラグイン一覧 | `--json`, `--simple`, `--outdated` フラグに対応 |
| `info` | プラグインの詳細表示 | コンポーネント、作者、デプロイ状態を表示 |
| `enable` | プラグインを有効化 | キャッシュからターゲットにデプロイ |
| `disable` | プラグインを無効化 | ターゲットから削除、キャッシュは保持 |
| `uninstall` | プラグインを削除 | キャッシュを含め完全に削除 |
| `update` | プラグインを更新 | 利用可能な更新をチェック・適用 |

### 設定コマンド

| コマンド | 説明 | 詳細 |
|---------|------|------|
| `target` | ターゲット管理 | `list`, `add`, `remove` サブコマンド |
| `marketplace` | マーケットプレイス管理 | `list`, `add`, `remove`, `update` サブコマンド |

### プラグイン開発

| コマンド | 説明 | 詳細 |
|---------|------|------|
| `init` | テンプレート生成 | 新規プラグインのスケルトンを作成 |

### その他

| コマンド | 説明 | 詳細 |
|---------|------|------|
| `sync` | 環境間同期 | プラグインを同期 |
| `import` | Claude Code Pluginからインポート | 既存プラグインを変換・デプロイ |
| `managed` | TUIインターフェース | ビジュアルなプラグイン管理 |

## 使用例

### ターゲット管理

```bash
# 設定済みターゲット一覧
plm target list

# ターゲット環境を追加
plm target add codex
plm target add antigravity

# ターゲット環境を削除
plm target remove copilot
```

### マーケットプレイス管理

```bash
# 登録済みマーケットプレイス一覧
plm marketplace list

# マーケットプレイスを追加
plm marketplace add owner/marketplace-repo

# マーケットプレイスのキャッシュを更新
plm marketplace update
```

### プラグインのインストール

```bash
# GitHubリポジトリからインストール
plm install owner/repo

# 特定のコンポーネントタイプのみインストール
plm install owner/repo --type skills --type agents

# 特定のターゲットにインストール
plm install owner/repo --target codex --target copilot

# プロジェクトスコープでインストール
plm install owner/repo --scope project

# マーケットプレイスからインストール
plm install plugin-name@marketplace-name

# 強制再ダウンロード（キャッシュ無視）
plm install owner/repo --force
```

### コンポーネント管理

```bash
# インストール済みコンポーネント一覧
plm list

# コンポーネントの詳細表示
plm info component-name

# コンポーネントの有効化/無効化
plm enable component-name
plm disable component-name

# コンポーネントの削除
plm uninstall component-name

# コンポーネントの更新
plm update
```

### プラグインの作成

```bash
# 新規プラグインテンプレートを生成
plm init my-plugin --type skill
```

## 対応環境

| 環境 | Skills | Agents | Prompts | Instructions |
|------|:------:|:------:|:-------:|:------------:|
| OpenAI Codex | 対応 | - | - | 対応 |
| VSCode Copilot | 対応† | 対応 | 対応 | 対応 |
| Google Antigravity | 対応 | -\* | -\* | -\* |
| Gemini CLI | 対応 | - | - | 対応 |
| Cursor | 対応 | 対応 | 対応 | 対応 |
| OpenCode | 対応 | 対応 | 対応 | 対応 |

\* Antigravity 公式は Agents（`agent.md`）/ Workflows（スラッシュコマンド）/ Rules・`AGENTS.md`・`GEMINI.md` をサポート。PLM 実装は未着手（[#400](https://github.com/DIO0550/plugin-manager/issues/400)）。OpenCode は opt-in（`plm target add opencode`）。Hooks/Plugins（JS/TS）は対象外。詳細は [`docs/concepts/targets.md`](docs/concepts/targets.md) / Epic [#416](https://github.com/DIO0550/plugin-manager/issues/416)。

† Copilot Skills は Personal（`~/.copilot/skills/`）と Project（`.github/skills/`）の両スコープに対応します。

## 設定

PLMの設定は `~/.plm/config.toml` に保存されます。

### コンポーネントレジストリ

インストール済みコンポーネントは各スコープの `components.json` で追跡されます。

## 開発

[開発ハーネスの導入と使い方](harness/README.md) に、初回の Git フック設定と PR 前の検査をまとめています。

```bash
# ビルド
cargo build

# テスト実行
cargo test

# チェック（バイナリ生成なしの高速コンパイル）
cargo check

# フォーマット
cargo fmt

# リント
cargo clippy
```

## サードパーティライセンス

`cargo-about` を使用してサードパーティライセンス一覧を生成できます：

```bash
cargo install --locked cargo-about
cargo about generate --fail -o THIRD_PARTY_LICENSES.md about.md.hbs
```

## ライセンス

MIT License - 詳細は [LICENSE](LICENSE) ファイルを参照してください。
