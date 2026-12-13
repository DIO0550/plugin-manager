//! import を解決して、内部モジュールの公開経路と外部クレートの利用場所を検査する。

use super::external_crates::{allowed_modules, ExternalUses};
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

#[derive(Clone)]
enum Target {
    Internal(Segments),
    External(Segments),
}

pub(super) struct PathReference {
    target: Target,
    line: usize,
    binding: Option<ImportBinding>,
    imported: usize,
}

/// 名前解決前のパス。先頭の :: はローカルの同名モジュールや別名より優先される。
#[derive(Clone)]
pub(super) struct WrittenPath {
    parts: Segments,
    absolute: bool,
    line: usize,
}

impl WrittenPath {
    pub(super) fn new<'a>(
        parts: impl IntoIterator<Item = &'a Ident>,
        absolute: bool,
    ) -> Option<Self> {
        let mut parts = parts.into_iter().peekable();
        let line = parts.peek()?.span().start().line;
        let mut parts: Segments = parts.map(|id| id.unraw().to_string()).collect();
        // extern crate self as ... は現在のクレートを指す。
        let current_crate = absolute && parts[0] == "self";
        if current_crate {
            parts[0] = "crate".to_owned();
        }
        Some(Self {
            parts,
            absolute: absolute && !current_crate,
            line,
        })
    }

    pub(super) fn is_crate_root(&self) -> bool {
        matches!(self.parts.as_slice(), [root] if root == "crate")
    }
}

#[derive(Clone, Default)]
pub(super) struct ImportScope {
    aliases: BTreeMap<String, WrittenPath>,
    children: BTreeSet<String>,
}

impl ImportScope {
    pub(super) fn declare(&mut self, name: &Ident) {
        self.children.insert(name.unraw().to_string());
    }

    pub(super) fn bind(&mut self, name: &Ident, path: WrittenPath) {
        self.aliases.insert(name.unraw().to_string(), path);
    }

    pub(super) fn is_bound(&self, name: &Ident) -> bool {
        self.aliases.contains_key(&name.unraw().to_string())
    }

    pub(super) fn access(
        &self,
        owner: &[String],
        written: WrittenPath,
        binding: Option<ImportBinding>,
    ) -> Option<PathReference> {
        let WrittenPath {
            mut parts,
            mut absolute,
            line,
        } = written;
        let mut local = parts[0] == "self";
        if local {
            parts.remove(0);
        }
        let mut seen = BTreeSet::new();
        let mut suffix = parts.len();
        while !absolute {
            let Some(alias) = self.aliases.get(parts.first()?) else {
                break;
            };
            if !seen.insert(parts[0].clone()) {
                break;
            }
            suffix = suffix.min(parts.len() - 1);
            absolute = alias.absolute;
            local = alias.parts[0] == "self";
            parts.splice(..1, alias.parts.iter().cloned());
        }
        let first = parts.first()?;
        let external_name = !local && !self.children.contains(first);
        let external = absolute || (external_name && allowed_modules(first).is_some());
        if external {
            return Some(PathReference {
                target: Target::External(parts),
                line,
                binding,
                imported: 0,
            });
        }
        let mut target = owner.to_vec();
        for part in parts {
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
            target: Target::Internal(target),
            line,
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
    bindings: BTreeMap<Segments, Target>,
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
            let (ImportBinding::Local(name) | ImportBinding::Export(name)) = binding;
            let mut named = owner.to_vec();
            named.push(name.clone());
            self.bindings.insert(named.clone(), access.target.clone());
            let Target::Internal(path) = &access.target else {
                continue;
            };
            if matches!(binding, ImportBinding::Local(_)) {
                self.aliases.insert(named, path.clone());
                continue;
            }
            let child = path.strip_prefix(owner).and_then(|path| path.first());
            if child.is_some_and(|id| local.contains(id)) {
                self.exports.insert(path.clone(), named);
            }
        }
        self.modules.push(ModuleUses {
            owner: owner.to_vec(),
            file: file.to_path_buf(),
            accesses,
        });
    }

    pub(super) fn violations(&self, main: &Path, known: &[(&str, &str, usize)]) -> Vec<String> {
        let mut external = ExternalUses::default();
        let mut errors = Vec::new();
        for module in &self.modules {
            let source = (module.owner.as_slice(), module.file.as_path());
            for access in &module.accesses {
                if let Some(path) = self.external_path(access) {
                    external.record(source, &path, access.line);
                }
                let Target::Internal(path) = &access.target else {
                    continue;
                };
                let Some(public) = self.public_path(&module.owner, path, access.imported) else {
                    continue;
                };
                errors.push(format!(
                    "{}:{}: crate::{} は公開口を迂回しています。crate::{} を使用してください",
                    module.file.display(),
                    access.line,
                    path.join("::"),
                    public.join("::")
                ));
            }
        }
        errors.extend(external.violations(main, known));
        errors
    }

    // 公開口の検査には利用側が書いた経路を残し、クレートの判定だけ再公開元までたどる。
    fn external_path(&self, access: &PathReference) -> Option<Segments> {
        let mut target = access.target.clone();
        let mut visited = BTreeSet::new();
        loop {
            let path = match target {
                Target::External(path) => return Some(path),
                Target::Internal(path) => path,
            };
            let end = (1..=path.len())
                .rev()
                .find(|&end| self.bindings.contains_key(&path[..end]))?;
            if !visited.insert(path[..end].to_vec()) {
                return None;
            }
            target = self.bindings[&path[..end]].clone();
            let (Target::Internal(parts) | Target::External(parts)) = &mut target;
            parts.extend_from_slice(&path[end..]);
        }
    }

    fn public_path(
        &self,
        owner: &[String],
        path: &[String],
        mut imported: usize,
    ) -> Option<Segments> {
        let mut path = path;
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
