.PHONY: build release check fmt lint lint-architecture test ci clean audit help

# デフォルト: ヘルプ表示
help:
	@echo "Usage: make [target]"
	@echo ""
	@echo "Targets:"
	@echo "  build    - 開発ビルド"
	@echo "  release  - リリースビルド"
	@echo "  check    - 高速コンパイル確認"
	@echo "  fmt      - フォーマット"
	@echo "  lint     - モジュール依存の検査と Clippy"
	@echo "  lint-architecture - モジュール依存の検査のみ"
	@echo "  test     - テスト実行"
	@echo "  ci       - fmt + lint + test"
	@echo "  clean    - ビルド成果物削除"
	@echo "  audit    - 依存関係セキュリティ監査"

build:
	cargo build

release:
	cargo build --release

check:
	cargo check

fmt:
	cargo fmt

lint: lint-architecture
	cargo clippy --locked -- -D warnings

lint-architecture:
	cargo test --locked --test architecture

test:
	cargo test

ci: fmt lint test

clean:
	cargo clean

audit:
	cargo deny check
