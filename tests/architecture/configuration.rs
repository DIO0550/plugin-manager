//! test は偽とし、OS や feature の条件は未確定のまま評価する。

use syn::{punctuated::Punctuated, Attribute, Meta, Token};

pub(super) fn in_production(attrs: &[Attribute]) -> bool {
    attrs.iter().all(|attr| {
        if attr.path().is_ident("test") {
            return false;
        }
        if !attr.path().is_ident("cfg") {
            return true;
        }
        attr.parse_args::<Meta>()
            .ok()
            .and_then(|meta| production_value(&meta))
            != Some(false)
    })
}

fn production_value(meta: &Meta) -> Option<bool> {
    if meta.path().is_ident("test") {
        return Some(false);
    }
    let Meta::List(list) = meta else {
        return None;
    };
    let predicates = list
        .parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)
        .ok()?;
    if list.path.is_ident("not") {
        return production_value(predicates.first()?).map(|value| !value);
    }
    let all = list.path.is_ident("all");
    if !all && !list.path.is_ident("any") {
        return None;
    }
    let mut result = Some(all);
    for predicate in &predicates {
        match production_value(predicate) {
            Some(value) if value != all => return Some(value),
            None => result = None,
            Some(_) => {}
        }
    }
    result
}
