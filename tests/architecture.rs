//! 本番モジュールの依存方向・循環依存・公開口・外部クレートの検査と回帰テスト。

#[path = "architecture/check.rs"]
mod check;
#[path = "architecture/cycles_test.rs"]
mod cycles_test;
#[path = "architecture/external_crates_test.rs"]
mod external_crates_test;
#[path = "architecture/known_cycles.rs"]
mod known_cycles;
#[path = "architecture/known_external.rs"]
mod known_external;
#[path = "architecture/public_paths_test.rs"]
mod public_paths_test;

use std::fs;
use std::path::Path;
use tempfile::TempDir;

#[test]
fn production_modules_respect_dependency_rules() {
    let violations = check::violations(
        Path::new("src/main.rs"),
        known_cycles::CYCLIC_EDGES,
        known_external::USES,
    )
    .unwrap_or_else(|error| panic!("本番モジュールの解析失敗: {error}"));
    assert!(violations.is_empty(), "\n{}", violations.join("\n"));
}

struct Project(TempDir);

impl Project {
    fn new(main: &str) -> Self {
        let project = Self(tempfile::tempdir().expect("テスト用のディレクトリを作成できない"));
        project.write("main.rs", main);
        project
    }

    fn write(&self, path: &str, source: &str) {
        let file = self.0.path().join(path);
        fs::create_dir_all(file.parent().expect("ファイルに親ディレクトリがない"))
            .expect("モジュールのディレクトリを作成できない");
        fs::write(file, source).expect("テスト用のソースを書き込めない");
    }

    fn violations(&self) -> Vec<String> {
        self.violations_with(&[])
    }

    fn violations_with(&self, known_cycles: &[&str]) -> Vec<String> {
        check::violations(&self.0.path().join("main.rs"), known_cycles, &[])
            .expect("テスト用のソースを解析できない")
    }
}

#[test]
fn a_grouped_reexport_reports_the_file_target_and_reason_until_removed() {
    let project = Project::new("mod plugin; mod tui {} mod error {}");
    project.write("plugin.rs", "mod nested;");
    project.write("plugin/nested.rs", "pub use crate::{error, tui as screen};");
    let errors = project.violations();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains("nested.rs:1"));
    assert!(errors[0].contains("plugin → tui"));
    assert!(errors[0].contains("UI"));
    project.write("plugin/nested.rs", "pub use crate::error;");
    assert!(project.violations().is_empty());
}

#[test]
fn business_modules_cannot_access_any_presentation_module() {
    let project = Project::new(
        r#"
        mod cli {} mod commands {} mod tui {} mod output {}
        mod application {
            use crate::{cli, commands as handlers};
            fn run() { crate::tui::show(); }
            type Message = crate::output::Message;
        }
    "#,
    );
    let errors = project.violations();
    assert_eq!(errors.len(), 4, "{errors:?}");
    for target in ["cli", "commands", "tui", "output"] {
        assert!(errors
            .iter()
            .any(|e| e.contains(&format!("application → {target}"))));
    }
}

#[test]
fn presentation_modules_can_call_each_other_and_business_modules() {
    let project = Project::new(
        r#"
        mod tui {} mod cli {} mod application {}
        mod commands { use crate::{tui, application}; }
        fn main() { self::commands::dispatch(); }
    "#,
    );
    assert!(project.violations().is_empty());
}

#[test]
fn io_modules_only_depend_on_error_and_themselves_within_the_crate() {
    let project = Project::new(
        r#"
        mod error {} mod plugin {}
        mod fs { use crate::{error, plugin}; }
        mod http { mod inner { use super::super::{error, fs}; } }
    "#,
    );
    let errors = project.violations();
    assert_eq!(errors.len(), 2, "{errors:?}");
    assert!(errors.iter().any(|e| e.contains("fs → plugin")));
    assert!(errors.iter().any(|e| e.contains("http → fs")));
}

#[test]
fn parser_rejects_internal_io_and_use_cases_but_allows_std_and_local_names() {
    let project = Project::new(
        r#"
        mod fs {} mod http {} mod application {} mod install {} mod tui {}
        mod parser {
            use std::fs;
            mod tui { pub struct Local; }
            use self::tui::Local;
            fn load() {
                fs::read("crate::http::ignored");
                // use crate::tui;
                use crate::{application, install};
                super::fs::read();
                crate::http::send();
            }
        }
    "#,
    );
    let errors = project.violations();
    assert_eq!(errors.len(), 4, "{errors:?}");
    for target in ["application", "install", "fs", "http"] {
        assert!(errors
            .iter()
            .any(|e| e.contains(&format!("parser → {target}"))));
    }
}

#[test]
fn only_test_exclusive_code_is_excluded_across_platforms() {
    let project = Project::new(
        r#"
        mod cli {}
        mod plugin {
            #[cfg(test)] mod missing;
            #[cfg(all(test, unix))] #[path = "absent.rs"] mod tests;
            #[cfg(test)] fn helper() { crate::cli::run(); }
            #[cfg(test)] use crate::cli;
            #[cfg(not(test))] use crate::cli as production;
            #[cfg(any(test, windows))] mod other { use crate::cli; }
        }
    "#,
    );
    assert_eq!(project.violations().len(), 2);
}

#[test]
fn only_declared_modules_are_checked_including_explicit_paths() {
    let project = Project::new(r#"mod cli {} #[path="alternate.rs"] mod plugin;"#);
    project.write("orphan.rs", "invalid Rust");
    project.write("alternate.rs", "use super::cli;");
    assert_eq!(project.violations().len(), 1);
}

#[test]
fn unreadable_or_invalid_module_is_reported_with_its_path() {
    let project = Project::new("mod missing;");
    let main = project.0.path().join("main.rs");
    let missing = check::violations(&main, &[], &[]).expect_err("宣言済みファイルが存在しない");
    assert!(missing.to_string().contains("missing.rs"));
    project.write("missing.rs", "use crate::{");
    let invalid = check::violations(&main, &[], &[]).expect_err("Rust の構文が壊れている");
    assert!(invalid.to_string().contains("missing.rs"));
}

#[test]
fn names_imported_at_the_crate_root_keep_their_original_module() {
    let project = Project::new(
        r#"
        mod cli { pub struct Cli; }
        mod error { pub struct Error; }
        use crate::{cli::Cli, error::Error as Failure};
        mod http {
            type Allowed = crate::Failure;
            type Forbidden = crate::Cli;
        }
    "#,
    );
    let errors = project.violations();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains("http → cli"));
}

#[test]
fn a_crate_alias_is_resolved_in_its_own_scope() {
    let project = Project::new(
        r#"
        mod cli {}
        mod plugin {
            use crate as root;
            fn run() { root::cli::run(); }
            mod inner {
                fn run() { root::cli::run(); }
                mod root { pub mod cli {} }
            }
        }
    "#,
    );
    let errors = project.violations();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains("plugin → cli"));
}

#[test]
fn test_only_statements_are_skipped_inside_production_methods() {
    let project = Project::new(
        r#"
        mod cli {} mod output {}
        mod plugin {
            struct Plugin;
            impl Plugin {
                #[cfg(test)]
                fn helper() { crate::cli::run(); }
                fn count() -> usize {
                    #[cfg(test)] return crate::cli::count();
                    #[cfg(unix)] return crate::output::count();
                    0
                }
            }
        }
    "#,
    );
    let errors = project.violations();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains("plugin → output"));
}

#[test]
fn a_local_import_in_main_does_not_rebind_a_root_module() {
    let project = Project::new(
        r#"
        mod error {} mod cli {} mod plugin { use crate::cli; }
        fn main() { use crate::error as cli; }
    "#,
    );
    let errors = project.violations();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains("plugin → cli"));
}

#[test]
fn a_shared_prefix_in_a_grouped_import_is_reported_once() {
    let project = Project::new(
        r#"
        mod cli { pub struct Cli; pub enum Command {} }
        mod parser { use crate::cli::{Cli, Command}; }
    "#,
    );
    assert_eq!(project.violations().len(), 1);
}

#[test]
fn nested_inline_and_directory_modules_keep_their_top_level_owner() {
    let project = Project::new("mod cli {} mod plugin { mod cache; }");
    project.write("plugin/cache/mod.rs", "mod loader;");
    project.write("plugin/cache/loader.rs", "use super::super::super::cli;");
    let errors = project.violations();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains("loader.rs:1: plugin → cli"));
}

#[test]
fn a_recursive_path_is_reported_instead_of_recursing_indefinitely() {
    let project = Project::new(r#"#[path="main.rs"] mod plugin;"#);
    let error = check::violations(&project.0.path().join("main.rs"), &[], &[])
        .expect_err("自身を読み込もうとする mod 宣言は拒否する");
    assert!(error.to_string().contains("main.rs"));
}
