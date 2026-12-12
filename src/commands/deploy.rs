//! plm の配置系コマンド集約モジュール。
//!
//! `install` / `link` / `unlink` / `sync` / `import` を束ねる。

pub mod import;
pub mod install;
pub mod link;
pub mod sync;
pub mod unlink;

fn print_matcher_warnings(output: &crate::component::DeploymentOutput) {
    use crate::component::DeploymentOutput;
    use crate::hooks::converter::ConversionWarning;
    use crate::install::format::format_individual_warning;

    let DeploymentOutput::HookConverted(hook) = output else {
        return;
    };
    for warning in &hook.warnings {
        if matches!(warning, ConversionWarning::UnsupportedMatcher { .. }) {
            eprintln!("{}", format_individual_warning(warning));
        }
    }
}

fn print_feature_flag_warning(outcome: &crate::target::FeatureFlagOutcome) {
    if let Some(warning) = outcome.warning() {
        eprintln!("Warning: {warning}");
    }
}
