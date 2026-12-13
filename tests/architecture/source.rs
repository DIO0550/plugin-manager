//! ファイルの配置ではなく mod 宣言に従って参照元と参照先を決める。

use super::configuration::in_production;
use super::public_paths::PublicPaths;
use super::references::References;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use syn::ext::IdentExt;
use syn::{Expr, Item, ItemMod, Lit, Meta};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SourceError {
    #[error("{0} の読み込みに失敗: {1}")]
    Read(PathBuf, #[source] std::io::Error),
    #[error("{0} の構文エラー: {1}")]
    Syntax(PathBuf, #[source] syn::Error),
    #[error("{0} が mod 宣言で自身を再帰的に読み込んでいる")]
    Recursive(PathBuf),
    #[error("{0} と {1} の両方にモジュールがある")]
    Ambiguous(PathBuf, PathBuf),
}

pub(super) struct Dependency {
    pub file: PathBuf,
    pub line: usize,
    pub from: String,
    pub to: String,
}

pub(super) struct Source {
    file: PathBuf,
    directory: PathBuf,
    module: Vec<String>,
    inline: bool,
}

impl Source {
    pub fn module_tree(main: &Path) -> Result<ModuleTree, SourceError> {
        let root = Self {
            file: main.to_path_buf(),
            directory: main.parent().unwrap_or(Path::new("")).to_path_buf(),
            module: Vec::new(),
            inline: false,
        };
        let mut tree = ModuleTree::default();
        tree.read(&root)?;
        Ok(tree)
    }

    fn child(&self, module: &ItemMod) -> Result<Self, SourceError> {
        let name = module.ident.unraw().to_string();
        let mut path = self.module.clone();
        path.push(name.clone());
        let mut child = Self {
            file: self.file.clone(),
            directory: self.directory.join(&name),
            module: path,
            inline: module.content.is_some(),
        };
        let explicit = module.attrs.iter().find(|a| a.path().is_ident("path"));
        if let Some(attr) = explicit {
            let Meta::NameValue(pair) = &attr.meta else {
                return Err(self.invalid_path(attr));
            };
            let Expr::Lit(expr) = &pair.value else {
                return Err(self.invalid_path(attr));
            };
            let Lit::Str(path) = &expr.lit else {
                return Err(self.invalid_path(attr));
            };
            let base = if self.inline {
                &self.directory
            } else {
                self.file.parent().unwrap_or(Path::new(""))
            };
            let location = base.join(path.value());
            if child.inline {
                child.directory = location;
            } else {
                child.directory = location.parent().unwrap_or(Path::new("")).to_path_buf();
                child.file = location;
            }
            return Ok(child);
        }
        if child.inline {
            return Ok(child);
        }
        let flat = child.directory.with_extension("rs");
        let nested = child.directory.join("mod.rs");
        child.file = match (flat.exists(), nested.exists()) {
            (true, true) => return Err(SourceError::Ambiguous(flat, nested)),
            (false, true) => nested,
            _ => flat,
        };
        Ok(child)
    }

    fn invalid_path(&self, attr: &syn::Attribute) -> SourceError {
        SourceError::Syntax(
            self.file.clone(),
            syn::Error::new_spanned(attr, "path には文字列を指定してください"),
        )
    }
}

#[derive(Default)]
pub(super) struct ModuleTree {
    roots: BTreeMap<String, String>,
    active_files: BTreeSet<PathBuf>,
    pub(super) dependencies: Vec<Dependency>,
    pub(super) public_paths: PublicPaths,
}

impl ModuleTree {
    fn read(&mut self, source: &Source) -> Result<(), SourceError> {
        let file = &source.file;
        let read_error = |e| SourceError::Read(file.clone(), e);
        let canonical = file.canonicalize().map_err(read_error)?;
        if !self.active_files.insert(canonical.clone()) {
            return Err(SourceError::Recursive(file.clone()));
        }
        let code = fs::read_to_string(file).map_err(read_error)?;
        let parsed = syn::parse_file(&code).map_err(|e| SourceError::Syntax(file.clone(), e))?;
        if in_production(&parsed.attrs) {
            self.scan(source, &parsed.items)?;
        }
        self.active_files.remove(&canonical);
        Ok(())
    }

    fn scan(&mut self, source: &Source, items: &[Item]) -> Result<(), SourceError> {
        let refs = References::new(items, &source.module);
        self.public_paths
            .register((&source.module, &source.file), &refs.modules, refs.paths);
        if source.module.is_empty() {
            for module in &refs.modules {
                let name = module.ident.unraw().to_string();
                self.roots.insert(name.clone(), name);
            }
            for (name, target) in refs.root_imports {
                if self.roots.contains_key(&target) {
                    self.roots.insert(name, target);
                }
            }
        }
        let from = source.module.first().map(String::as_str).unwrap_or("main");
        let mut seen = BTreeSet::new();
        for ident in refs.targets {
            let Some(to) = self.roots.get(&ident.unraw().to_string()) else {
                continue;
            };
            let line = ident.span().start().line;
            let is_new_dependency = to != from && seen.insert((line, to));
            if !is_new_dependency {
                continue;
            }
            self.dependencies.push(Dependency {
                file: source.file.clone(),
                line,
                from: from.to_string(),
                to: to.clone(),
            });
        }
        for module in refs.modules {
            let child = source.child(module)?;
            match &module.content {
                Some((_, items)) => self.scan(&child, items)?,
                None => self.read(&child)?,
            }
        }
        Ok(())
    }
}
