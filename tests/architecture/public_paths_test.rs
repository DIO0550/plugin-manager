use super::Project;

fn project_with_meta(consumer: &str) -> Project {
    let project = Project::new("mod commands; mod plugin;");
    project.write("commands.rs", consumer);
    project.write("plugin.rs", "pub mod meta;");
    project.write(
        "plugin/meta.rs",
        r#"
        pub(crate) mod manifest_resolve {
            pub fn has_manifest() {}
            pub fn resolve_manifest_path() {}
        }
        pub(crate) use self::manifest_resolve::{has_manifest, resolve_manifest_path};
        "#,
    );
    project
}

#[test]
fn grouped_imports_report_each_bypassed_public_path_even_on_one_line() {
    let project = project_with_meta(
        "\nuse crate::plugin::meta::manifest_resolve::{has_manifest, resolve_manifest_path as resolve};",
    );
    let errors = project.violations();
    assert_eq!(errors.len(), 2, "{errors:?}");
    for name in ["has_manifest", "resolve_manifest_path"] {
        let error = errors.iter().find(|e| e.contains(name)).unwrap();
        assert!(error.contains("commands.rs:2"));
        assert!(error.contains(&format!("crate::plugin::meta::manifest_resolve::{name}")));
        assert!(error.contains(&format!("crate::plugin::meta::{name}")));
    }
}

#[test]
fn a_nested_public_path_can_be_imported_reexported_or_aliased() {
    let project = project_with_meta(
        r#"
        pub(crate) use crate::plugin::meta::{has_manifest as check, resolve_manifest_path};
        use crate::plugin::meta as metadata;
        fn load() { metadata::has_manifest(); }
        "#,
    );
    assert!(project.violations().is_empty());
}

#[test]
fn a_sibling_cannot_reexport_an_implementation_from_the_same_top_level_module() {
    let project = project_with_meta("");
    project.write("plugin.rs", "pub mod meta; mod cache;");
    project.write(
        "plugin/cache.rs",
        "pub(crate) use super::meta::manifest_resolve::has_manifest as check;",
    );
    let errors = project.violations();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains("crate::plugin::meta::has_manifest"));
}

#[test]
fn a_module_alias_does_not_hide_a_bypass_in_a_function() {
    let project = project_with_meta(
        r#"
        fn pack() {
            use crate::plugin::{meta::manifest_resolve as resolver, meta};
            resolver::has_manifest();
            meta::resolve_manifest_path();
        }
        "#,
    );
    let errors = project.violations();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains("commands.rs:4"));
    assert!(errors[0].contains("crate::plugin::meta::has_manifest"));
}

#[test]
fn a_renamed_reexport_is_suggested_with_the_associated_function() {
    let project = Project::new(
        r#"
        mod api {
            pub mod inner { pub struct Thing; }
            pub use inner::{Thing as PublicThing};
        }
        mod consumer {
            use crate::api::PublicThing;
            fn run() { crate::api::inner::Thing::new(); }
        }
        "#,
    );
    let errors = project.violations();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains("crate::api::PublicThing::new"));
}

#[test]
fn module_internal_references_and_other_nested_public_items_are_allowed() {
    let project = Project::new(
        r#"
        mod api {
            pub mod inner { pub struct Item; pub struct Other; }
            pub use inner::Item;
            mod helper { use super::inner::Item; }
            type Local = crate::api::inner::Item;
        }
        mod consumer { use crate::api::{Item, inner::Other}; }
        mod other { pub mod inner { pub struct Item; } }
        mod example { pub use crate::other::inner::Item; }
        mod more { type Allowed = crate::other::inner::Item; }
        "#,
    );
    assert!(project.violations().is_empty());
}

#[test]
fn the_alias_of_a_module_is_the_public_prefix_for_types() {
    let project = Project::new(
        r#"
        mod api {
            pub mod nested { pub mod raw { pub struct Name; } }
            pub(crate) use self::nested::raw as names;
        }
        mod consumer {
            type Allowed = crate::api::names::Name;
            type Forbidden = super::api::nested::raw::Name;
        }
        "#,
    );
    let errors = project.violations();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains("crate::api::names::Name"));
}

#[test]
fn private_imports_test_only_exports_and_shadowed_aliases_create_no_public_rule() {
    let project = Project::new(
        r#"
        mod api {
            pub mod inner { pub struct Open; pub struct Test; pub struct Private; }
            pub use inner::Open;
            #[cfg(test)] pub use inner::Test;
            use inner::Private;
        }
        mod client {
            use crate::api::inner::{Test, Private};
            #[cfg(test)] use crate::api::inner::Open;
            fn first() { use crate::api::inner as local; }
            fn second() { local::Open::run(); }
            mod local { pub struct Open; }
        }
        "#,
    );
    assert!(project.violations().is_empty());
}

#[test]
fn a_self_qualified_alias_cannot_hide_an_internal_path() {
    let project = project_with_meta(
        r#"
        use crate::plugin::meta as metadata;
        fn pack() { self::metadata::manifest_resolve::has_manifest(); }
        "#,
    );
    let errors = project.violations();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains("crate::plugin::meta::has_manifest"));
}

#[test]
fn a_suggestion_follows_named_reexports_to_the_visible_boundary() {
    let project = Project::new(
        r#"
        mod api {
            pub mod nested {
                pub mod inner { pub struct Item; }
                pub use inner::Item as Name;
            }
            pub use nested::Name as PublicName;
        }
        mod client { use crate::api::nested::inner::Item; }
        "#,
    );
    let errors = project.violations();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains("crate::api::PublicName"));
}

#[test]
fn an_unnamed_reexport_does_not_provide_an_alternative_path() {
    let project = Project::new(
        r#"
        mod api {
            pub mod inner { pub trait Trait {} }
            pub use inner::Trait as _;
        }
        mod client { use crate::api::inner::Trait; }
        "#,
    );
    assert!(project.violations().is_empty());
}

#[test]
fn a_direct_child_can_be_reexported_under_a_public_name() {
    let project = Project::new(
        r#"
        mod api {
            pub mod raw { pub struct Item; }
            pub use self::raw as names;
        }
        mod client {
            use crate::api::names::Item;
            type Forbidden = crate::api::raw::Item;
        }
        "#,
    );
    let errors = project.violations();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains("crate::api::names::Item"));
}

#[test]
fn a_child_module_cannot_bypass_the_public_path_through_a_parent_alias() {
    let project = Project::new(
        r#"
        mod api {
            pub mod inner { pub struct Item; }
            pub use inner::Item;
        }
        mod client {
            use crate::api::inner as raw;
            mod child {
                type ViaSuper = super::raw::Item;
                type ViaRoot = crate::client::raw::Item;
                type Allowed = crate::api::Item;
            }
        }
        "#,
    );
    let errors = project.violations();
    assert_eq!(errors.len(), 2, "{errors:?}");
    assert!(errors
        .iter()
        .all(|error| error.contains("crate::api::Item")));
}
