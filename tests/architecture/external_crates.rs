//! 利用場所を制限する外部クレートと、範囲外に残る参照の照合。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(super) fn allowed_modules(name: &str) -> Option<&'static [&'static str]> {
    match name {
        "ratatui" | "crossterm" => Some(&["tui"]),
        "comfy_table" => Some(&["commands"]),
        "clap" => Some(&["main", "cli", "commands"]),
        "reqwest" => Some(&["http"]),
        _ => None,
    }
}

struct Locations {
    allowed: &'static [&'static str],
    lines: Vec<usize>,
}

#[derive(Default)]
pub(super) struct ExternalUses {
    locations: BTreeMap<(PathBuf, String), Locations>,
}

impl ExternalUses {
    pub(super) fn record(&mut self, source: (&[String], &Path), path: &[String], line: usize) {
        let (module, file) = source;
        let Some(allowed) = path.first().and_then(|name| allowed_modules(name)) else {
            return;
        };
        let permitted = match module.first() {
            None => allowed.contains(&"main"),
            Some(owner) => owner != "main" && allowed.contains(&owner.as_str()),
        };
        if permitted {
            return;
        }
        self.locations
            .entry((file.to_owned(), path.join("::")))
            .or_insert_with(|| Locations {
                allowed,
                lines: Vec::new(),
            })
            .lines
            .push(line);
    }

    pub(super) fn violations(mut self, main: &Path, known: &[(&str, &str, usize)]) -> Vec<String> {
        let root = main.parent().unwrap_or(Path::new(""));
        let mut errors = Vec::new();
        for &(file, path, expected) in known {
            let key = (root.join(file), path.to_owned());
            let locations = self.locations.get_mut(&key);
            let actual = locations.as_ref().map_or(0, |uses| uses.lines.len());
            if actual < expected {
                errors.push(format!(
                    "{file} の {path} は残り {actual} 件です。known_external.rs の記録（{expected} 件）を減らすか削除してください"
                ));
            }
            if let Some(uses) = locations {
                uses.lines.sort_unstable();
                uses.lines.drain(..expected.min(actual));
            }
        }
        for ((file, path), Locations { allowed, lines }) in self.locations {
            for line in lines {
                errors.push(format!(
                    "{}:{line}: {path} の利用は {} に限定されています",
                    file.display(),
                    allowed.join("・")
                ));
            }
        }
        errors
    }
}
