//! import、式、型、derive のパスから、本番コードが参照するモジュールとクレートを取り出す。

use super::configuration::in_production;
use super::public_paths::{ImportBinding, ImportScope, PathReference, WrittenPath};
use proc_macro2::Ident;
use std::collections::BTreeMap;
use syn::ext::IdentExt;
use syn::punctuated::Punctuated;
use syn::visit::{self, Visit};
use syn::{Block, Item, ItemMod, Path, Stmt, UseTree, Visibility};

pub(super) struct References<'ast> {
    pub modules: Vec<&'ast ItemMod>,
    pub targets: Vec<&'ast Ident>,
    pub root_imports: BTreeMap<String, String>,
    crate_aliases: Vec<&'ast Ident>,
    in_block: bool,
    owner: &'ast [String],
    scope: ImportScope,
    pub paths: Vec<PathReference>,
}

impl<'ast> References<'ast> {
    pub fn new(items: &'ast [Item], owner: &'ast [String]) -> Self {
        let mut refs = Self {
            modules: Vec::new(),
            targets: Vec::new(),
            root_imports: BTreeMap::new(),
            crate_aliases: Vec::new(),
            in_block: false,
            owner,
            scope: ImportScope::default(),
            paths: Vec::new(),
        };
        refs.register_imports(items.iter());
        for item in items {
            refs.visit_item(item);
        }
        refs
    }

    // use は宣言より前のパスにも有効なため、ブロックに入る時点で別名を把握する。
    fn register_imports(&mut self, items: impl Iterator<Item = &'ast Item>) {
        let mut imports = Vec::new();
        for item in items {
            match item {
                Item::Mod(module) if in_production(&module.attrs) => {
                    self.scope.declare(&module.ident)
                }
                Item::Use(import) if in_production(&import.attrs) => {
                    imports.extend(Import::from_use(import));
                }
                Item::ExternCrate(import) if in_production(&import.attrs) => {
                    let name = import
                        .rename
                        .as_ref()
                        .map(|(_, id)| id)
                        .unwrap_or(&import.ident);
                    imports.push(Import {
                        parts: vec![&import.ident],
                        binding: Some(name),
                        public: false,
                        absolute: true,
                    });
                }
                _ => {}
            }
        }
        for import in &imports {
            let Some(name) = import.binding else { continue };
            let Some(path) = import.written() else {
                continue;
            };
            if path.is_crate_root() {
                self.crate_aliases.push(name);
            }
            self.scope.bind(name, path);
        }
        for import in imports {
            self.record_import(import);
        }
    }

    fn record_path(&mut self, path: &Path) {
        if path.get_ident().is_some_and(|id| !self.scope.is_bound(id)) {
            return;
        }
        let parts = path.segments.iter().map(|part| &part.ident);
        let Some(written) = WrittenPath::new(parts, path.leading_colon.is_some()) else {
            return;
        };
        self.paths
            .extend(self.scope.access(self.owner, written, None));
    }

    // 同名の外部クレートや子モジュールを内部のトップレベルモジュールと区別する。
    fn target(&self, parts: impl Iterator<Item = &'ast Ident>) -> Option<&'ast Ident> {
        let mut depth = self.owner.len();
        for (index, part) in parts.enumerate() {
            match part.to_string().as_str() {
                "crate" => depth = 0,
                "self" => continue,
                "super" => depth = depth.checked_sub(1)?,
                _ if index == 0 && self.crate_aliases.contains(&part) => depth = 0,
                _ => return (depth == 0).then_some(part),
            }
        }
        None
    }

    fn record_import(&mut self, import: Import<'ast>) {
        let binding = import.binding.filter(|_| !self.in_block).map(|ident| {
            let name = ident.unraw().to_string();
            if import.public {
                ImportBinding::Export(name)
            } else {
                ImportBinding::Local(name)
            }
        });
        if let Some(path) = import.written() {
            self.paths
                .extend(self.scope.access(self.owner, path, binding));
        }
        if import.absolute {
            return;
        }
        let Some(target) = self.target(import.parts.into_iter()) else {
            return;
        };
        self.targets.push(target);
        let at_crate_root = self.owner.is_empty() && !self.in_block;
        if at_crate_root {
            if let Some(name) = import.binding {
                self.root_imports
                    .insert(name.unraw().to_string(), target.unraw().to_string());
            }
        }
    }
}

struct Import<'ast> {
    parts: Vec<&'ast Ident>,
    binding: Option<&'ast Ident>,
    public: bool,
    absolute: bool,
}

impl<'ast> Import<'ast> {
    fn from_use(import: &'ast syn::ItemUse) -> Vec<Self> {
        let public = match &import.vis {
            Visibility::Public(_) => true,
            Visibility::Restricted(scope) => scope.path.is_ident("crate"),
            Visibility::Inherited => false,
        };
        let mut leaves = Self::leaves(&import.tree, Vec::new(), public);
        for leaf in &mut leaves {
            leaf.absolute = import.leading_colon.is_some();
        }
        leaves
    }

    fn written(&self) -> Option<WrittenPath> {
        WrittenPath::new(self.parts.iter().copied(), self.absolute)
    }

    fn leaves(tree: &'ast UseTree, mut parts: Vec<&'ast Ident>, public: bool) -> Vec<Self> {
        let binding = match tree {
            UseTree::Path(path) => {
                parts.push(&path.ident);
                return Self::leaves(&path.tree, parts, public);
            }
            UseTree::Group(group) => {
                return group
                    .items
                    .iter()
                    .flat_map(|item| Self::leaves(item, parts.clone(), public))
                    .collect();
            }
            UseTree::Name(name) if name.ident == "self" => parts.last().copied(),
            UseTree::Name(name) => {
                parts.push(&name.ident);
                Some(&name.ident)
            }
            UseTree::Rename(rename) => {
                if rename.ident != "self" {
                    parts.push(&rename.ident);
                }
                (rename.rename != "_").then_some(&rename.rename)
            }
            UseTree::Glob(_) => None,
        };
        vec![Self {
            parts,
            binding,
            public,
            absolute: false,
        }]
    }
}

// syn は構文の種類ごとに属性を持つ。子ノードを訪問する前にテスト専用の部分木を除外する。
macro_rules! visit_production {
    ($($method:ident: $node:ident),* $(,)?) => {
        $(fn $method(&mut self, node: &'ast syn::$node) {
            if in_production(&node.attrs) {
                visit::$method(self, node);
            }
        })*
    };
}

impl<'ast> Visit<'ast> for References<'ast> {
    fn visit_item_mod(&mut self, module: &'ast ItemMod) {
        if in_production(&module.attrs) {
            self.modules.push(module);
        }
    }

    fn visit_block(&mut self, block: &'ast Block) {
        let has_imports = block.stmts.iter().any(|stmt| {
            matches!(
                stmt,
                Stmt::Item(Item::Use(_) | Item::ExternCrate(_) | Item::Mod(_))
            )
        });
        if !has_imports {
            return visit::visit_block(self, block);
        }
        let outer = self.crate_aliases.len();
        let was_in_block = std::mem::replace(&mut self.in_block, true);
        let outer_scope = self.scope.clone();
        self.register_imports(block.stmts.iter().filter_map(|stmt| match stmt {
            Stmt::Item(item) => Some(item),
            _ => None,
        }));
        visit::visit_block(self, block);
        self.scope = outer_scope;
        self.crate_aliases.truncate(outer);
        self.in_block = was_in_block;
    }

    fn visit_path(&mut self, path: &'ast Path) {
        if path.leading_colon.is_none() {
            self.targets
                .extend(self.target(path.segments.iter().map(|part| &part.ident)));
        }
        self.record_path(path);
        visit::visit_path(self, path);
    }

    fn visit_attribute(&mut self, attr: &'ast syn::Attribute) {
        if attr.path().is_ident("derive") {
            let paths = attr.parse_args_with(Punctuated::<Path, syn::Token![,]>::parse_terminated);
            if let Ok(paths) = paths {
                for path in &paths {
                    self.record_path(path);
                }
            }
            return;
        }
        visit::visit_attribute(self, attr);
    }

    visit_production! {
        visit_item_fn: ItemFn, visit_item_impl: ItemImpl, visit_impl_item_fn: ImplItemFn,
        visit_item_struct: ItemStruct, visit_item_enum: ItemEnum, visit_item_union: ItemUnion,
        visit_item_trait: ItemTrait, visit_trait_item_fn: TraitItemFn, visit_item_type: ItemType,
        visit_item_const: ItemConst, visit_item_static: ItemStatic, visit_item_macro: ItemMacro,
        visit_impl_item_const: ImplItemConst, visit_impl_item_type: ImplItemType,
        visit_trait_item_const: TraitItemConst, visit_trait_item_type: TraitItemType,
        visit_item_foreign_mod: ItemForeignMod, visit_item_trait_alias: ItemTraitAlias,
        visit_foreign_item_fn: ForeignItemFn, visit_foreign_item_static: ForeignItemStatic,
        visit_field: Field, visit_variant: Variant, visit_arm: Arm, visit_local: Local,
        visit_field_value: FieldValue, visit_pat_type: PatType, visit_stmt_macro: StmtMacro,
        visit_expr_array: ExprArray, visit_expr_assign: ExprAssign, visit_expr_async: ExprAsync,
        visit_expr_await: ExprAwait, visit_expr_binary: ExprBinary, visit_expr_block: ExprBlock,
        visit_expr_break: ExprBreak, visit_expr_call: ExprCall, visit_expr_cast: ExprCast,
        visit_expr_closure: ExprClosure, visit_expr_const: ExprConst, visit_expr_field: ExprField,
        visit_expr_for_loop: ExprForLoop, visit_expr_group: ExprGroup, visit_expr_if: ExprIf,
        visit_expr_index: ExprIndex, visit_expr_let: ExprLet, visit_expr_loop: ExprLoop,
        visit_expr_macro: ExprMacro, visit_expr_match: ExprMatch, visit_expr_method_call: ExprMethodCall,
        visit_expr_paren: ExprParen, visit_expr_path: ExprPath, visit_expr_range: ExprRange,
        visit_expr_raw_addr: ExprRawAddr, visit_expr_reference: ExprReference, visit_expr_repeat: ExprRepeat,
        visit_expr_return: ExprReturn, visit_expr_struct: ExprStruct, visit_expr_try: ExprTry,
        visit_expr_try_block: ExprTryBlock, visit_expr_tuple: ExprTuple, visit_expr_unary: ExprUnary,
        visit_expr_unsafe: ExprUnsafe, visit_expr_while: ExprWhile, visit_expr_yield: ExprYield,
    }
}
