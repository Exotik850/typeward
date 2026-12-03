use proc_macro2::TokenStream;
use quote::quote;
use syn::{DataStruct, Fields, FieldsNamed, Ident, Path};

use super::{
    ParseGenerics,
    fields::{self},
};

pub(crate) fn expand_struct_body(
    data_struct: &DataStruct,
    crate_path: &Path,
    parse_generics: &ParseGenerics,
    ws_all: bool,
    spanned: bool,
) -> syn::Result<TokenStream> {
    if !spanned {
        let plan = fields::build_fields_parse_plan(
            &data_struct.fields,
            crate_path,
            parse_generics,
            ws_all,
            "__typeward_struct_field",
        )?;

        let parse_tokens = plan.parse_tokens;
        let constructor = fields::struct_constructor(&plan.shape, &plan.bindings);

        return Ok(quote! {
            #parse_tokens
            let __typeward_value = #constructor;
            Ok((__typeward_value, __typeward_remaining))
        });
    }

    let Fields::Named(named) = &data_struct.fields else {
        return Err(syn::Error::new_spanned(
            &data_struct.fields,
            "`#[parse(spanned)]` requires a named struct with a `span` field",
        ));
    };

    let field_names: Vec<Ident> = named
        .named
        .iter()
        .filter_map(|field| field.ident.clone())
        .collect();

    if !field_names.iter().any(|name| name == "span") {
        return Err(syn::Error::new_spanned(
            named,
            "`#[parse(spanned)]` requires a field named `span` of type `SourceSpan`",
        ));
    }

    let parse_fields = Fields::Named(FieldsNamed {
        brace_token: named.brace_token,
        named: named
            .named
            .iter()
            .filter(|field| field.ident.as_ref().is_none_or(|name| name != "span"))
            .cloned()
            .collect(),
    });

    let plan = fields::build_fields_parse_plan(
        &parse_fields,
        crate_path,
        parse_generics,
        ws_all,
        "__typeward_struct_field",
    )?;

    let parse_tokens = plan.parse_tokens;
    let mut bindings = plan.bindings.iter();
    let assignments = field_names.iter().map(|name| {
        if name == "span" {
            quote!(#name: __typeward_span)
        } else {
            let binding = bindings
                .next()
                .expect("span field was excluded from parsing");
            quote!(#name: #binding)
        }
    });

    Ok(quote! {
        let __typeward_start = input;
        #parse_tokens
        let __typeward_span = #crate_path::error::SourceSpan::new(
            context.offset(__typeward_start),
            context.offset(__typeward_remaining),
        );
        let __typeward_value = Self { #(#assignments),* };
        Ok((__typeward_value, __typeward_remaining))
    })
}
