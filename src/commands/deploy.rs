//! plm の配置系コマンド集約モジュール。
//!
//! `install` / `link` / `unlink` / `sync` / `import` を束ねる。

pub mod import;
pub mod install;
pub mod link;
pub mod sync;
pub mod unlink;

fn print_feature_flag_warning(outcome: &crate::target::FeatureFlagOutcome) {
    if let Some(warning) = outcome.warning() {
        eprintln!("Warning: {warning}");
    }
}
