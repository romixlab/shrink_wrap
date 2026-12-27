//! `impl WireHash` of a derived type (DER-27): one number for what the item says, then the hash of every type inside.

use crate::ast::generics::Generics;
use crate::ast::item_enum::ItemEnum;
use crate::ast::item_struct::ItemStruct;
use crate::ast::ty::{ArrayLen, Type};
use crate::codegen::util::CratePath;
use proc_macro2::{Ident, TokenStream};
use quote::{ToTokens, quote, quote_spanned};
use std::collections::HashSet;
use syn::{Attribute, Fields, GenericArgument, GenericParam, Item, PathArguments};

/// Attributes of a field or variant that the bytes depend on.
const WIRE_ATTRS: &[&str] = &["default", "flag", "future_version", "id", "slot", "wire"];

/// The item as its author wrote it, taken before the borrowed and the owned type are made from it.
pub(crate) struct WireHashItem {
    /// The item's own name, the text of its directives, fields and the variants every build has.
    ident: Ident,
    text: String,
    /// The hashes to mix in, in order.
    parts: Vec<TokenStream>,
    generics: Generics,
}

impl WireHashItem {
    /// `directives` are the arguments of the attribute as written.
    pub(crate) fn new(item: &Item, name: &str, directives: &TokenStream) -> Self {
        let mut text = format!("{name}({directives})");
        let (ident, fields) = match item {
            Item::Struct(item) => (item.ident.clone(), Some(&item.fields)),
            Item::Enum(item) => (item.ident.clone(), None),
            _ => (Ident::new(name, proc_macro2::Span::call_site()), None),
        };
        if let Some(fields) = fields {
            fields_text(fields, &mut text);
        }
        WireHashItem {
            ident,
            text,
            parts: vec![],
            generics: Generics::default(),
        }
    }

    pub(crate) fn with_struct(mut self, item: &ItemStruct, cp: &CratePath) -> Self {
        self.generics = item.generics.clone();
        let mut seen = HashSet::new();
        for field in &item.fields {
            self.type_parts(&field.ty, &quote! {}, &mut seen, cp);
        }
        self
    }

    pub(crate) fn with_enum(
        mut self,
        item: &ItemEnum,
        syn: &syn::ItemEnum,
        cp: &CratePath,
    ) -> Self {
        self.generics = item.generics.clone();
        let mut seen = HashSet::new();
        for written in &syn.variants {
            let mut text = format!("{}{}", written.ident, attrs_text(&written.attrs));
            fields_text(&written.fields, &mut text);
            // absent for the `#[future_version]` variant, which every build has
            let variant = item.variants.iter().find(|v| v.ident == written.ident);
            if let Some(variant) = variant {
                text += &format!("={}", variant.discriminant);
            }
            let Some(variant) = variant.filter(|v| !v.cfg.is_empty()) else {
                self.text += &text;
                for ty in variant.iter().flat_map(|v| v.fields.types()) {
                    self.type_parts(ty, &quote! {}, &mut seen, cp);
                }
                continue;
            };
            let cfg = variant.cfg_attrs();
            let hash = fnv(&text);
            self.parts.push(quote! { #cfg Some(#hash) });
            let mut seen = HashSet::new();
            for ty in variant.fields.types() {
                self.type_parts(ty, &cfg, &mut seen, cp);
            }
        }
        self
    }

    /// Mixes in the hash of `ty`, or of the types it is made of. What the derive writes itself (integers, options,
    /// lists) is in the item's text already.
    fn type_parts(
        &mut self,
        ty: &Type,
        cfg: &TokenStream,
        seen: &mut HashSet<String>,
        cp: &CratePath,
    ) {
        match ty {
            Type::Option(_, ty)
            | Type::Vec(ty)
            | Type::RefBox(ty)
            | Type::Range(ty)
            | Type::RangeInclusive(ty)
            | Type::Array(ArrayLen::Lit(_), ty) => self.type_parts(ty, cfg, seen, cp),
            Type::Tuple(types) => {
                for ty in types {
                    self.type_parts(ty, cfg, seen, cp);
                }
            }
            Type::Result(_, ok_err) => {
                self.type_parts(&ok_err.0, cfg, seen, cp);
                self.type_parts(&ok_err.1, cfg, seen, cp);
            }
            Type::Wire { wire, .. } => self.type_parts(wire, cfg, seen, cp),
            // a length that is an expression is known to the compiler only
            Type::Array(ArrayLen::Expr(_), _)
            | Type::MaxLen(..)
            | Type::TailSize(Some(_))
            | Type::External { .. } => {
                let ty = self.without_itself(ty.def(true, cp), cp);
                if !seen.insert(ty.to_string()) {
                    return;
                }
                let probe = cp.item(quote! { wire_hash::Probe });
                self.parts.push(quote! { #cfg #probe::<#ty, __L>::HASH });
            }
            _ => {}
        }
    }

    /// `ty` with `wire_hash::Itself` wherever it names the item: `RefVec<'i, Tree<'i>>` in `Tree`.
    fn without_itself(&self, ty: TokenStream, cp: &CratePath) -> TokenStream {
        match syn::parse2::<syn::Type>(ty.clone()) {
            Ok(mut parsed) => {
                let itself = cp.item(quote! { wire_hash::Itself });
                replace_type(&mut parsed, &self.ident, &itself);
                parsed.to_token_stream()
            }
            Err(_) => ty,
        }
    }

    /// The impl for `ident`, the borrowed type; `lifetime`: it has a `<'i>` of its own.
    pub(crate) fn impl_rust(
        &self,
        ident: &Ident,
        cfg: Option<&TokenStream>,
        lifetime: bool,
        cp: &CratePath,
    ) -> TokenStream {
        let cfg = cfg.map(|cond| quote! { #[cfg(#cond)] });
        let wire_hash = cp.item(quote! { wire_hash::WireHash });
        let no_hash = cp.item(quote! { wire_hash::NoHash });
        let mix_all = cp.item(quote! { wire_hash::mix_all });
        // a parameter used in `PhantomData` only is part of the type too: the unit of a quantity
        let mut generics = self.generics.clone();
        generics.phantom_only.clear();
        let params = generics.impl_params(Some(quote! { #wire_hash<__L> }));
        let where_clause = generics.where_clause(&[]);
        let ty = generics.ty(lifetime);
        let own_lifetime = lifetime.then(|| quote! { 'i, });
        let consts = generics.params.iter().filter_map(|p| match p {
            GenericParam::Const(c) => Some(&c.ident),
            _ => None,
        });
        let types = self.generics.type_params().map(|p| &p.ident);
        let hash = fnv(&self.text);
        let parts = &self.parts;
        let value = if self.parts.is_empty() && self.generics.params.is_empty() {
            quote! { Some(#hash) }
        } else {
            quote! {{
                use #no_hash as _;
                #mix_all(#hash, &[
                    #(<#types as #wire_hash<__L>>::WIRE_HASH,)*
                    #(Some(#consts as u64),)*
                    #(#parts,)*
                ])
            }}
        };
        // `__L`: the compiler evaluates a const of an impl without type parameters, used or not, and two types that
        // contain each other would not build. The span is the item's name, so that a cycle's error points at the types in it
        quote_spanned! { self.ident.span() =>
            #cfg
            #[allow(unused_imports, clippy::unnecessary_cast)]
            impl<#own_lifetime #params __L> #wire_hash<__L> for #ident #ty #where_clause {
                const WIRE_HASH: Option<u64> = #value;
            }
        }
    }
}

/// Names, types and attributes of `fields`.
fn fields_text(fields: &Fields, text: &mut String) {
    for field in fields {
        let ident = field.ident.as_ref().map(ToString::to_string);
        let ty = field.ty.to_token_stream();
        *text += &format!(
            "{{{}{}:{ty}}}",
            ident.unwrap_or_default(),
            attrs_text(&field.attrs)
        );
    }
}

/// The attributes the bytes depend on, one in a `cfg_attr` as if it was on (the derive refuses it off).
fn attrs_text(attrs: &[Attribute]) -> String {
    let on_wire = |attr: &&Attribute| WIRE_ATTRS.iter().any(|name| attr.path().is_ident(name));
    attrs
        .iter()
        .filter(on_wire)
        .map(|attr| format!("#{}", attr.meta.to_token_stream()))
        .collect()
}

fn replace_type(ty: &mut syn::Type, own: &Ident, itself: &TokenStream) {
    match ty {
        syn::Type::Path(path) if path.qself.is_none() => {
            let named = path.path.segments.len() == 1
                && (path.path.segments[0].ident == *own || path.path.segments[0].ident == "Self");
            if named {
                *ty = syn::Type::Verbatim(itself.clone());
                return;
            }
            for segment in &mut path.path.segments {
                if let PathArguments::AngleBracketed(args) = &mut segment.arguments {
                    for arg in &mut args.args {
                        if let GenericArgument::Type(ty) = arg {
                            replace_type(ty, own, itself);
                        }
                    }
                }
            }
        }
        syn::Type::Array(array) => replace_type(&mut array.elem, own, itself),
        syn::Type::Slice(slice) => replace_type(&mut slice.elem, own, itself),
        syn::Type::Reference(reference) => replace_type(&mut reference.elem, own, itself),
        syn::Type::Paren(paren) => replace_type(&mut paren.elem, own, itself),
        syn::Type::Group(group) => replace_type(&mut group.elem, own, itself),
        syn::Type::Tuple(tuple) => {
            for ty in &mut tuple.elems {
                replace_type(ty, own, itself);
            }
        }
        _ => {}
    }
}

/// FNV-1a, as `shrink_wrap::wire_hash::named`.
fn fnv(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}
