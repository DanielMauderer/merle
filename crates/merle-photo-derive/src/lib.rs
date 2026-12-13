// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use syn::{
    Attribute, Data, DeriveInput, Fields, GenericArgument, Ident, LitStr, PathArguments, Type,
    parse_macro_input, spanned::Spanned,
};

#[proc_macro_derive(MetaFields, attributes(meta))]
pub fn derive_meta_fields(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    expand(&input).unwrap_or_else(syn::Error::into_compile_error).into()
}

struct Field<'a> {
    ident: &'a Ident,
    variant: Ident,
    inner_ty: &'a Type,
    key: LitStr,
    docs: Vec<&'a Attribute>,
}

fn expand(input: &DeriveInput) -> syn::Result<TokenStream2> {
    let Data::Struct(data) = &input.data else {
        return Err(syn::Error::new(input.span(), "MetaFields only supports structs"));
    };
    let Fields::Named(named) = &data.fields else {
        return Err(syn::Error::new(input.span(), "MetaFields needs named fields"));
    };
    if !input.generics.params.is_empty() {
        return Err(syn::Error::new(input.generics.span(), "MetaFields doesn't support generics"));
    }

    let fields = named.named.iter().map(parse_field).collect::<syn::Result<Vec<_>>>()?;
    check_unique_keys(&fields)?;

    let vis = &input.vis;
    let name = &input.ident;
    let idents: Vec<_> = fields.iter().map(|f| f.ident).collect();
    let variants: Vec<_> = fields.iter().map(|f| &f.variant).collect();
    let inner_tys: Vec<_> = fields.iter().map(|f| f.inner_ty).collect();
    let keys: Vec<_> = fields.iter().map(|f| &f.key).collect();
    let docs: Vec<_> = fields.iter().map(|f| &f.docs).collect();

    Ok(quote! {
        /// Identifies one metadata field, independent of its value.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        #vis enum MetaField {
            #( #(#docs)* #variants, )*
        }

        impl MetaField {
            /// Every field, in declaration order.
            pub const ALL: &'static [MetaField] = &[ #( MetaField::#variants, )* ];

            /// Stable name for config files.
            #[must_use]
            pub fn key(self) -> &'static str {
                match self {
                    #( MetaField::#variants => #keys, )*
                }
            }

            /// Inverse of [`MetaField::key`]; `None` for unknown keys.
            #[must_use]
            pub fn from_key(key: &str) -> ::core::option::Option<Self> {
                match key {
                    #( #keys => ::core::option::Option::Some(MetaField::#variants), )*
                    _ => ::core::option::Option::None,
                }
            }
        }

        /// A present field value, tagged with which field it is.
        #[derive(Debug, Clone, Copy)]
        #vis enum MetaValue<'a> {
            #( #(#docs)* #variants(&'a #inner_tys), )*
        }

        impl #name {
            /// The value of `field`, or `None` if the file didn't have it.
            #[must_use]
            pub fn get(&self, field: MetaField) -> ::core::option::Option<MetaValue<'_>> {
                match field {
                    #( MetaField::#variants => self.#idents.as_ref().map(MetaValue::#variants), )*
                }
            }
        }
    })
}

fn parse_field(field: &syn::Field) -> syn::Result<Field<'_>> {
    let ident = field.ident.as_ref().expect("named fields have idents");
    let inner_ty = option_inner(&field.ty)
        .ok_or_else(|| syn::Error::new(field.ty.span(), "MetaFields fields must be Option<T>"))?;

    let mut key = None;
    for attr in field.attrs.iter().filter(|a| a.path().is_ident("meta")) {
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("key") {
                key = Some(meta.value()?.parse::<LitStr>()?);
                Ok(())
            } else {
                Err(meta.error("unknown meta attribute, expected `key`"))
            }
        })?;
    }
    let name = ident.to_string();
    let name = name.strip_prefix("r#").unwrap_or(&name);
    let key = key.unwrap_or_else(|| LitStr::new(name, ident.span()));

    Ok(Field {
        ident,
        variant: Ident::new(&to_camel_case(name), ident.span()),
        inner_ty,
        key,
        docs: field.attrs.iter().filter(|a| a.path().is_ident("doc")).collect(),
    })
}

/// `T` for a type spelled `Option<T>` (optionally path-qualified).
fn option_inner(ty: &Type) -> Option<&Type> {
    let Type::Path(path) = ty else { return None };
    let last = path.path.segments.last()?;
    if last.ident != "Option" {
        return None;
    }
    let PathArguments::AngleBracketed(args) = &last.arguments else { return None };
    match args.args.first()? {
        GenericArgument::Type(inner) if args.args.len() == 1 => Some(inner),
        _ => None,
    }
}

fn check_unique_keys(fields: &[Field<'_>]) -> syn::Result<()> {
    for (i, a) in fields.iter().enumerate() {
        if let Some(b) = fields[..i].iter().find(|b| b.key.value() == a.key.value()) {
            let mut err =
                syn::Error::new(a.key.span(), format!("duplicate key {:?}", a.key.value()));
            err.combine(syn::Error::new(b.key.span(), "first used here"));
            return Err(err);
        }
    }
    Ok(())
}

fn to_camel_case(snake: &str) -> String {
    snake
        .split('_')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            chars
                .next()
                .map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::to_camel_case;

    #[test]
    fn camel_case() {
        assert_eq!(to_camel_case("exposure_time"), "ExposureTime");
        assert_eq!(to_camel_case("fnumber"), "Fnumber");
        assert_eq!(to_camel_case("iso_speed_ratings"), "IsoSpeedRatings");
        assert_eq!(to_camel_case("_leading__double"), "LeadingDouble");
    }
}
