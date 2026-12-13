//! use 宣言と式・型のパスから、クレート直下まで遡る参照を取り出す。

use super::configuration::in_production;
use proc_macro2::Ident;
use std::collections::BTreeMap;
use syn::ext::IdentExt;
use syn::visit::{self, Visit};
use syn::{Block, Item, ItemMod, ItemUse, Path, Stmt, UseTree};

pub(super) struct References<'ast> {
    pub modules: Vec<&'ast ItemMod>,
    pub targets: Vec<&'ast Ident>,
    pub root_imports: BTreeMap<String, String>,
    crate_aliases: Vec<&'ast Ident>,
    in_block: bool,
    depth: usize,
}

impl<'ast> References<'ast> {
    pub fn new(items: &'ast [Item], depth: usize) -> Self {
        let mut refs = Self {
            modules: Vec::new(),
            targets: Vec::new(),
            root_imports: BTreeMap::new(),
            crate_aliases: Vec::new(),
            in_block: false,
            depth,
        };
        refs.register_aliases(items.iter());
        for item in items {
            refs.visit_item(item);
        }
        refs
    }

    // use は宣言より前のパスにも有効なため、ブロックに入る時点で別名を把握する。
    fn register_aliases(&mut self, items: impl Iterator<Item = &'ast Item>) {
        for item in items {
            let Item::Use(import) = item else { continue };
            if !in_production(&import.attrs) {
                continue;
            }
            let UseTree::Rename(rename) = &import.tree else {
                continue;
            };
            if rename.ident == "crate" {
                self.crate_aliases.push(&rename.rename);
            }
        }
    }

    // 同名の外部クレートや子モジュールを内部のトップレベルモジュールと区別する。
    fn target(&self, parts: impl Iterator<Item = &'ast Ident>) -> Option<&'ast Ident> {
        let mut depth = self.depth;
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

    fn import(&mut self, tree: &'ast UseTree, mut prefix: Vec<&'ast Ident>) {
        let binding = match tree {
            UseTree::Path(path) => {
                prefix.push(&path.ident);
                return self.import(&path.tree, prefix);
            }
            UseTree::Group(group) => {
                for item in &group.items {
                    self.import(item, prefix.clone());
                }
                return;
            }
            UseTree::Name(name) => {
                prefix.push(&name.ident);
                Some(&name.ident)
            }
            UseTree::Rename(rename) => {
                prefix.push(&rename.ident);
                Some(&rename.rename)
            }
            UseTree::Glob(_) => None,
        };
        let Some(target) = self.target(prefix.into_iter()) else {
            return;
        };
        self.targets.push(target);
        let at_crate_root = self.depth == 0 && !self.in_block;
        if at_crate_root {
            if let Some(name) = binding {
                self.root_imports
                    .insert(name.unraw().to_string(), target.unraw().to_string());
            }
        }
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
        let outer = self.crate_aliases.len();
        let was_in_block = std::mem::replace(&mut self.in_block, true);
        self.register_aliases(block.stmts.iter().filter_map(|stmt| match stmt {
            Stmt::Item(item) => Some(item),
            _ => None,
        }));
        visit::visit_block(self, block);
        self.crate_aliases.truncate(outer);
        self.in_block = was_in_block;
    }

    fn visit_item_use(&mut self, item: &'ast ItemUse) {
        let is_internal = in_production(&item.attrs) && item.leading_colon.is_none();
        if is_internal {
            self.import(&item.tree, Vec::new());
        }
    }

    fn visit_path(&mut self, path: &'ast Path) {
        if path.leading_colon.is_none() {
            let parts = path.segments.iter().map(|part| &part.ident);
            self.targets.extend(self.target(parts));
        }
        visit::visit_path(self, path);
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
