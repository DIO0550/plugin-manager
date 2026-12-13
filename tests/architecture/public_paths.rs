//! 子モジュールから再公開された項目について、利用側が通る公開経路を検査する。

use proc_macro2::Ident;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use syn::ext::IdentExt;
use syn::ItemMod;

type Segments = Vec<String>;

pub(super) enum ImportBinding {
    Export(String),
    Local(String),
}

pub(super) struct PathReference {
    path: Segments,
    line: usize,
    binding: Option<ImportBinding>,
    imported: usize,
}

#[derive(Clone, Default)]
pub(super) struct ImportScope {
    aliases: BTreeMap<String, Segments>,
}

impl ImportScope {
    pub(super) fn bind(&mut self, name: &Ident, parts: &[&Ident]) {
        let path = parts.iter().map(|id| id.unraw().to_string()).collect();
        self.aliases.insert(name.unraw().to_string(), path);
    }

    pub(super) fn access(
        &self,
        owner: &[String],
        parts: &[&Ident],
        binding: Option<ImportBinding>,
    ) -> Option<PathReference> {
        let first = parts.first()?;
        let mut path: Segments = parts.iter().map(|id| id.unraw().to_string()).collect();
        if path[0] == "self" {
            path.remove(0);
        }
        let mut seen = BTreeSet::new();
        let mut suffix = path.len();
        while let Some(alias) = self.aliases.get(path.first()?) {
            if !seen.insert(path[0].clone()) {
                break;
            }
            suffix = suffix.min(path.len() - 1);
            path.splice(..1, alias.iter().cloned());
        }
        let mut target = owner.to_vec();
        for part in path {
            match part.as_str() {
                "crate" => target.clear(),
                "super" => {
                    target.pop()?;
                }
                "self" => {}
                _ => target.push(part),
            }
        }
        let imported = target.len().saturating_sub(suffix);
        Some(PathReference {
            path: target,
            line: first.span().start().line,
            binding,
            imported,
        })
    }
}

struct ModuleUses {
    owner: Segments,
    file: PathBuf,
    accesses: Vec<PathReference>,
}

#[derive(Default)]
pub(super) struct PublicPaths {
    exports: BTreeMap<Segments, Segments>,
    aliases: BTreeMap<Segments, Segments>,
    modules: Vec<ModuleUses>,
}

impl PublicPaths {
    pub(super) fn register(
        &mut self,
        module: (&[String], &Path),
        children: &[&ItemMod],
        accesses: Vec<PathReference>,
    ) {
        let (owner, file) = module;
        let local: BTreeSet<_> = children
            .iter()
            .map(|m| m.ident.unraw().to_string())
            .collect();
        for access in &accesses {
            let Some(binding) = &access.binding else {
                continue;
            };
            let mut named = owner.to_vec();
            match binding {
                ImportBinding::Local(name) => {
                    named.push(name.clone());
                    self.aliases.insert(named, access.path.clone());
                }
                ImportBinding::Export(name) => {
                    let child = access
                        .path
                        .strip_prefix(owner)
                        .and_then(|path| path.first());
                    if child.is_some_and(|id| local.contains(id)) {
                        named.push(name.clone());
                        self.exports.insert(access.path.clone(), named);
                    }
                }
            }
        }
        self.modules.push(ModuleUses {
            owner: owner.to_vec(),
            file: file.to_path_buf(),
            accesses,
        });
    }

    pub(super) fn violations(&self) -> Vec<String> {
        self.modules
            .iter()
            .flat_map(|module| {
                module.accesses.iter().filter_map(|access| {
                    let public = self.public_path(&module.owner, access)?;
                    Some(format!(
                        "{}:{}: crate::{} は公開口を迂回しています。crate::{} を使用してください",
                        module.file.display(),
                        access.line,
                        access.path.join("::"),
                        public.join("::")
                    ))
                })
            })
            .collect()
    }

    fn public_path(&self, owner: &[String], access: &PathReference) -> Option<Segments> {
        let mut path = access.path.as_slice();
        let mut imported = access.imported;
        let mut expanded;
        let mut visited = BTreeSet::new();
        // super:: や crate:: から参照される別のモジュールの別名は、全宣言の収集後に展開する。
        while let Some(end) = (1..path.len())
            .rev()
            .find(|&end| self.aliases.contains_key(&path[..end]))
        {
            if !visited.insert(path[..end].to_vec()) {
                return None;
            }
            let alias = &self.aliases[&path[..end]];
            imported = alias.len();
            expanded = [alias.as_slice(), &path[end..]].concat();
            path = &expanded;
        }
        let mut path = self.reexport(owner, path, imported)?;
        let mut seen = BTreeSet::new();
        while seen.insert(path.clone()) {
            let Some(next) = self.reexport(owner, &path, 0) else {
                break;
            };
            path = next;
        }
        Some(path)
    }

    fn reexport(&self, owner: &[String], path: &[String], imported: usize) -> Option<Segments> {
        // import 時に報告済みの接頭辞は、別名を使うたびに報告しない。
        for end in (imported + 1..=path.len()).rev() {
            let Some(public) = self.exports.get(&path[..end]) else {
                continue;
            };
            if owner.starts_with(&public[..public.len() - 1]) {
                continue;
            }
            let mut suggestion = public.clone();
            suggestion.extend_from_slice(&path[end..]);
            return Some(suggestion);
        }
        None
    }
}
