use super::Project;

const MUTUAL: &[&str] = &["a → b", "b → a"];

#[test]
fn a_new_mutual_dependency_reports_both_references_once() {
    let project = Project::new("mod a; mod b;");
    project.write("a.rs", "use crate::b;");
    project.write("b.rs", "\nuse crate::a;");
    let errors = project.violations();
    assert_eq!(errors.len(), 1, "{errors:?}");
    let error = &errors[0];
    assert!(error.contains("a → b → a"));
    assert!(error.contains("a.rs:1: a → b"));
    assert!(error.contains("b.rs:2: b → a"));
}

#[test]
fn an_indirect_cycle_reports_the_path_and_each_reference() {
    let project = Project::new("mod a; mod b; mod c;");
    project.write("a.rs", "mod inner { use crate::b; }");
    project.write("b.rs", "pub use crate::c;");
    project.write("c.rs", "fn run() { super::a::run(); }");
    let errors = project.violations();
    assert_eq!(errors.len(), 1, "{errors:?}");
    let error = &errors[0];
    assert!(error.contains("a → b → c → a"));
    assert!(error.contains("a.rs:1: a → b"));
    assert!(error.contains("b.rs:1: b → c"));
    assert!(error.contains("c.rs:1: c → a"));
}

#[test]
fn a_diamond_with_local_and_test_only_references_has_no_cycle() {
    let project = Project::new(
        r#"
        mod a { use crate::{b, c}; }
        mod b { use crate::d; }
        mod c { use crate::d; }
        mod d {
            mod inner { use crate::d; }
            #[cfg(test)] use crate::a;
        }
        "#,
    );
    assert!(project.violations().is_empty());
}

#[test]
fn a_new_edge_inside_an_existing_cycle_is_rejected() {
    let project = Project::new(
        "mod a { use crate::{b, c}; } mod b { use crate::c; } mod c { use crate::a; }",
    );
    let errors = project.violations_with(&["a → b", "b → c", "c → a"]);
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains("a → c → a"));
}

#[test]
fn replacing_a_cycle_with_another_of_equal_size_fails_in_both_directions() {
    let project = Project::new("mod a { use crate::c; } mod c { use crate::a; }");
    let errors = project.violations_with(MUTUAL);
    assert!(errors.iter().any(|error| error.contains("a → c → a")));
    assert!(errors.iter().any(|error| error.contains("a → b")));
    assert!(errors.iter().any(|error| error.contains("b → a")));
}

#[test]
fn a_surviving_one_way_reference_requires_no_record() {
    let project = Project::new("mod a { use crate::b; } mod b {}");
    let errors = project.violations_with(MUTUAL);
    assert!(errors.iter().any(|error| error.contains("a → b")));
    assert!(project.violations().is_empty());
}

#[test]
fn breaking_one_cycle_keeps_the_other_cycle_through_the_shared_module() {
    let project =
        Project::new("mod a { use crate::b; } mod b { use crate::c; } mod c { use crate::b; }");
    let errors = project.violations_with(&["a → b", "b → a", "b → c", "c → b"]);
    assert_eq!(errors.len(), 2, "{errors:?}");
    for edge in MUTUAL {
        assert!(errors.iter().any(|error| error.contains(edge)));
    }
    assert!(project.violations_with(&["b → c", "c → b"]).is_empty());
}

#[test]
fn a_retired_cycle_cannot_return_while_another_cycle_remains() {
    let project =
        Project::new("mod a {use crate::b;} mod b {use crate::a;} mod c; mod d {use crate::c;}");
    project.write("c.rs", "");
    assert!(project.violations_with(MUTUAL).is_empty());
    project.write("c.rs", "use crate::d;");
    let errors = project.violations_with(MUTUAL);
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains("c → d → c"));
}

#[test]
fn moving_or_repeating_references_keeps_the_same_cyclic_edges() {
    let project = Project::new("mod a; mod b { use crate::a; }");
    project.write("a.rs", "use crate::b;");
    assert!(project.violations_with(MUTUAL).is_empty());
    project.write("a.rs", "\n\nuse crate::b;\nfn run() { crate::b::run(); }");
    assert!(project.violations_with(MUTUAL).is_empty());
}

#[test]
fn known_cycles_never_exempt_a_forbidden_direction() {
    let project = Project::new("mod plugin { use crate::cli; } mod cli { use crate::plugin; }");
    let errors = project.violations_with(&["cli → plugin", "plugin → cli"]);
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains("UI"));
}
