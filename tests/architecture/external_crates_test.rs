use super::Project;

#[test]
fn each_crate_is_allowed_in_its_own_modules() {
    let project = Project::new(
        r#"
        use clap::Parser;
        mod cli { #[derive(Debug, ::clap::Parser)] struct Cli; }
        mod commands {
            use clap as args;
            use comfy_table::Table;
            mod list { type Table = comfy_table::Table; }
        }
        mod tui { mod view { use ratatui::{self as ui, Frame}; use ::crossterm::event; } }
        mod http { fn client() -> reqwest::Client { reqwest::Client::new() } }
        "#,
    );
    assert!(project.violations().is_empty());
}

#[test]
fn forbidden_paths_report_the_file_line_crate_and_allowed_modules() {
    for (source, name, allowed) in [
        (
            "pub use ratatui::{widgets::Block as Panel};",
            "ratatui",
            "tui",
        ),
        (
            "fn f() { use ::crossterm as terminal; }",
            "crossterm",
            "tui",
        ),
        ("type Data = comfy_table::Table;", "comfy_table", "commands"),
        (
            "#[derive(Debug, ::clap::ValueEnum)] enum Kind {}",
            "clap",
            "main・cli・commands",
        ),
        ("fn f() { ::reqwest::Client::new(); }", "reqwest", "http"),
    ] {
        let project = Project::new("mod plugin;");
        project.write("plugin.rs", &format!("\n{source}"));
        let errors = project.violations();
        assert_eq!(errors.len(), 1, "{source}: {errors:?}");
        let error = &errors[0];
        assert!(error.contains("plugin.rs:2"), "{error}");
        assert!(error.contains(name), "{error}");
        assert!(error.contains(allowed), "{error}");
    }
}

#[test]
fn the_declared_module_owns_external_paths_even_in_a_shared_file() {
    let project = Project::new(
        r#"
        #[path = "plugin.rs"] mod tui;
        #[path = "tui.rs"] mod plugin;
        mod main { use clap::Parser; }
        "#,
    );
    project.write("plugin.rs", "use ratatui::Frame;");
    project.write("tui.rs", "use {ratatui::Frame, crossterm::event};");
    let errors = project.violations();
    assert_eq!(errors.len(), 3, "{errors:?}");
    assert!(errors
        .iter()
        .any(|e| e.contains("main.rs:4") && e.contains("clap")));
    for name in ["ratatui", "crossterm"] {
        assert!(errors
            .iter()
            .any(|e| e.contains("tui.rs:1") && e.contains(name)));
    }
}

#[test]
fn test_only_paths_are_excluded_but_possible_production_paths_are_checked() {
    let project = Project::new(
        r#"
        mod model {
            #[cfg(test)] use reqwest::Client;
            #[cfg(test)] #[derive(clap::ValueEnum)] enum Kind {}
            #[test] fn helper() { reqwest::Client::new(); }
            #[cfg(all(test, unix))] mod tests { use ratatui::Frame; }
            fn load() {
                #[cfg(test)] use comfy_table as tables;
                #[cfg(test)] let _ = reqwest::Client::new();
            }
            #[cfg(any(test, windows))] type Client = reqwest::Client;
        }
        "#,
    );
    let errors = project.violations();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains("main.rs:11") && errors[0].contains("reqwest"));
}

#[test]
fn local_names_do_not_hide_absolute_crate_references() {
    let project = Project::new(
        r#"
        mod model {
            mod reqwest { pub struct Client; }
            use reqwest::Client;
            type Local = self::reqwest::Client;
            use crate::model::reqwest as clap;
            type Alias = clap::Client;
            fn run() { let reqwest = "clap::Parser"; }
            type Remote = ::reqwest::Client;
        }
        "#,
    );
    let errors = project.violations();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains("main.rs:9") && errors[0].contains("reqwest"));
}

#[test]
fn a_crate_imported_at_the_root_cannot_be_used_through_an_alias_elsewhere() {
    let project = Project::new(
        r#"
        use clap as args;
        mod model { #[derive(super::args::ValueEnum)] enum Kind {} }
        "#,
    );
    let errors = project.violations();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains("clap::ValueEnum"));
}

impl Project {
    fn with_external_uses(&self, known: &[(&str, &str, usize)]) -> Vec<String> {
        super::check::violations(&self.0.path().join("main.rs"), &[], known)
            .expect("テスト用のソースを解析できない")
    }
}

#[test]
fn another_derive_via_an_existing_alias_is_a_new_use() {
    let project = Project::new("mod model;");
    let known = &[("model.rs", "clap::ValueEnum", 2)];
    let source = "use clap::ValueEnum as Arg; #[derive(Arg)] enum Kind {}";
    project.write("model.rs", &format!("\n\n{source}"));
    assert!(project.with_external_uses(known).is_empty());
    project.write(
        "model.rs",
        &format!("{source}\n#[derive(Arg)] enum Other {{}}"),
    );
    let errors = project.with_external_uses(known);
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains("model.rs:2") && errors[0].contains("clap::ValueEnum"));
}

#[test]
fn another_call_via_an_imported_type_is_a_new_use() {
    let project = Project::new("mod config;");
    project.write(
        "config.rs",
        "use reqwest::Client; fn client() { Client::new(); }",
    );
    let errors = project.with_external_uses(&[("config.rs", "reqwest::Client", 1)]);
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains("reqwest::Client::new"));
}

#[test]
fn removing_one_of_two_references_on_the_same_line_leaves_a_stale_record() {
    let project = Project::new("mod config;");
    let known = &[("config.rs", "reqwest::ClientBuilder", 2)];
    project.write(
        "config.rs",
        "fn add(b: reqwest::ClientBuilder) -> reqwest::ClientBuilder { b }",
    );
    assert!(project.with_external_uses(known).is_empty());
    project.write("config.rs", "fn add(b: reqwest::ClientBuilder) {}");
    let errors = project.with_external_uses(known);
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains("config.rs") && errors[0].contains("reqwest::ClientBuilder"));
    assert!(errors[0].contains("known_external"));
}

#[test]
fn replacing_a_recorded_reference_by_another_path_or_file_fails_both_checks() {
    let project = Project::new("mod model; mod other;");
    let known = &[("model.rs", "reqwest::Error", 1)];
    project.write("model.rs", "type Client = reqwest::Client;");
    project.write("other.rs", "type Error = reqwest::Error;");
    let errors = project.with_external_uses(known);
    assert_eq!(errors.len(), 3, "{errors:?}");
    assert!(errors
        .iter()
        .any(|e| e.contains("model.rs:1") && e.contains("reqwest::Client")));
    assert!(errors
        .iter()
        .any(|e| e.contains("other.rs:1") && e.contains("reqwest::Error")));
    assert!(errors
        .iter()
        .any(|e| e.contains("known_external") && e.contains("reqwest::Error")));
}

#[test]
fn bare_values_with_crate_names_are_not_external_paths() {
    let project = Project::new(
        r#"
        mod model {
            fn value(reqwest: usize) -> usize { reqwest }
            fn other() { let clap = 42; let _ = clap; }
        }
        "#,
    );
    assert!(project.violations().is_empty());
}

#[test]
fn an_absolute_alias_does_not_escape_its_block() {
    let project = Project::new(
        r#"
        mod model {
            mod api { pub struct Client; }
            fn one() { type Remote = api::Client; use ::reqwest as api; }
            fn two() { type Local = api::Client; }
        }
        "#,
    );
    let errors = project.violations();
    assert_eq!(errors.len(), 2, "{errors:?}");
    assert!(errors
        .iter()
        .all(|e| e.contains("main.rs:4") && e.contains("reqwest")));
    assert!(errors.iter().any(|e| e.contains("reqwest::Client")));
}

#[test]
fn extern_crate_and_glob_imports_are_checked_at_their_declarations() {
    let project = Project::new(
        r#"
        mod model {
            extern crate reqwest as web;
            use comfy_table::*;
            type Client = web::Client;
            #[cfg(test)] extern crate clap;
        }
        "#,
    );
    let errors = project.violations();
    assert_eq!(errors.len(), 3, "{errors:?}");
    for (line, name) in [(3, "reqwest"), (4, "comfy_table"), (5, "reqwest::Client")] {
        assert!(errors
            .iter()
            .any(|e| e.contains(&format!("main.rs:{line}")) && e.contains(name)));
    }
}

#[test]
fn an_external_reexport_still_requires_the_public_path() {
    let project = Project::new(
        r#"
        mod cli {
            pub mod raw { pub use clap::ValueEnum; }
            pub use raw::ValueEnum;
        }
        mod commands { use crate::cli::raw::ValueEnum; }
        "#,
    );
    let errors = project.violations();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains("crate::cli::ValueEnum"));
}

#[test]
fn extern_crate_self_refers_to_the_current_crate() {
    let project = Project::new(
        r#"
        extern crate self as plm;
        mod reqwest { pub struct Client; }
        mod model { type Local = crate::plm::reqwest::Client; }
        "#,
    );
    assert!(project.violations().is_empty());
}

#[test]
fn a_named_http_reexport_cannot_be_used_outside_http() {
    let project = Project::new(
        r#"
        mod http {
            mod raw { pub use reqwest::Client; }
            pub use raw::Client;
        }
        mod model { type Remote = crate::http::Client; }
        "#,
    );
    let errors = project.violations();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains("reqwest::Client"));
}
