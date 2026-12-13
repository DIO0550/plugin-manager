//! PLM のトップレベルモジュール間の依存方向と循環を検査する。

mod configuration;
mod cycles;
mod references;
mod source;

use cycles::DependencyGraph;
use source::{Dependency, Source};
use std::path::Path;

const UI: &[&str] = &["cli", "commands", "tui", "output"];

impl Dependency {
    fn direction(&self) -> String {
        format!("{} → {}", self.from, self.to)
    }

    fn reference(&self) -> String {
        format!(
            "{}:{}: {}",
            self.file.display(),
            self.line,
            self.direction()
        )
    }

    fn violation(&self) -> Option<&'static str> {
        let from = self.from.as_str();
        let to = self.to.as_str();
        let reaches_ui = from != "main" && !UI.contains(&from) && UI.contains(&to);
        if reaches_ui {
            return Some("UI の呼び出しは CLI・TUI 側で行う");
        }
        let crosses_io_boundary = matches!(from, "fs" | "http") && to != "error";
        if crosses_io_boundary {
            return Some("I/O モジュールから参照できる他の内部モジュールは error のみ");
        }
        let parser_calls_use_case =
            from == "parser" && matches!(to, "application" | "install" | "fs" | "http");
        if parser_calls_use_case {
            return Some("parser からユースケースや内部の I/O を呼び出さない");
        }
        None
    }
}

/// 宣言された本番モジュールにある依存違反を、参照位置とともに返す。
///
/// # Errors
/// モジュールの読み込みや Rust 構文の解析に失敗した場合は、対象のパスを含むエラーを返す。
pub(super) fn violations(
    main: &Path,
    known_cycles: &[&str],
) -> Result<Vec<String>, source::SourceError> {
    let dependencies = Source::dependencies_of(main)?;
    let directions = dependencies.iter().filter_map(|edge| {
        let reason = edge.violation()?;
        Some(format!("{}: {reason}", edge.reference()))
    });
    let cycles = DependencyGraph::new(&dependencies).violations(known_cycles);
    Ok(directions.chain(cycles).collect())
}
