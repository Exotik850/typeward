use syn::{
    DeriveInput, Expr, Field, GenericArgument, Path, PathArguments, Type, TypePath, parse_quote,
};

pub(crate) struct ContainerAttrs {
    pub(crate) crate_path: Path,
    pub(crate) recursive: bool,
    pub(crate) ws_all: bool,
    pub(crate) spanned: bool,
}

pub(crate) struct FieldAttrs {
    pub(crate) parser_ty: Option<Type>,
    pub(crate) mappers: Vec<FieldMapper>,
}

#[derive(Clone)]
pub(crate) enum FieldMapper {
    Infallible(Expr),
    Fallible(Expr),
}

impl ContainerAttrs {
    pub(crate) fn from_input(input: &DeriveInput) -> syn::Result<Self> {
        let mut crate_path: Option<Path> = None;
        let mut recursive = false;
        let mut ws_all = false;
        let mut spanned = false;

        for attr in &input.attrs {
            if !attr.path().is_ident("parse") {
                continue;
            }

            attr.parse_nested_meta(|meta| {
                if meta.path.is_ident("crate") {
                    if crate_path.is_some() {
                        return Err(meta.error("duplicate `crate` argument"));
                    }

                    let value = meta.value()?;
                    crate_path = Some(value.parse::<Path>()?);
                    Ok(())
                } else if meta.path.is_ident("recursive") {
                    if recursive {
                        return Err(meta.error("duplicate `recursive` argument"));
                    }

                    if !meta.input.is_empty() {
                        return Err(meta.error("`recursive` does not accept arguments"));
                    }

                    recursive = true;
                    Ok(())
                } else if meta.path.is_ident("ws_all") {
                    if ws_all {
                        return Err(meta.error("duplicate `ws_all` argument"));
                    }

                    if !meta.input.is_empty() {
                        return Err(meta.error("`ws_all` does not accept arguments"));
                    }

                    ws_all = true;
                    Ok(())
                } else if meta.path.is_ident("spanned") {
                    if spanned {
                        return Err(meta.error("duplicate `spanned` argument"));
                    }

                    if !meta.input.is_empty() {
                        return Err(meta.error("`spanned` does not accept arguments"));
                    }

                    spanned = true;
                    Ok(())
                } else {
                    Err(meta.error(
                        "unsupported parse attribute; expected `crate = path`, `recursive`, `spanned`, or `ws_all`",
                    ))
                }
            })?;
        }

        Ok(Self {
            crate_path: crate_path.unwrap_or_else(|| parse_quote!(::typeward)),
            recursive,
            ws_all,
            spanned,
        })
    }
}

impl FieldAttrs {
    pub(crate) fn from_field(field: &Field, crate_path: &Path, ws_all: bool) -> syn::Result<Self> {
        let mut parser_ty: Option<Type> = None;
        let mut mappers: Vec<FieldMapper> = Vec::new();
        let mut default = false;

        for attr in &field.attrs {
            if !attr.path().is_ident("parse") {
                continue;
            }

            attr.parse_nested_meta(|meta| {
                if meta.path.is_ident("from") {
                    ensure_no_parser(&parser_ty, &meta)?;

                    let content;
                    syn::parenthesized!(content in meta.input);

                    let from_parser_ty = content.parse::<Type>()?;

                    if !content.is_empty() {
                        content.parse::<syn::Token![,]>()?;
                        if content.is_empty() {
                            return Err(content.error("expected mapper expression after comma"));
                        }

                        let mapper = content.parse::<Expr>()?;
                        mappers.push(FieldMapper::Infallible(mapper));
                    }

                    if !content.is_empty() {
                        return Err(content.error("unexpected tokens in `from` argument"));
                    }

                    parser_ty = Some(from_parser_ty);
                    Ok(())
                } else if meta.path.is_ident("ws") {
                    ensure_no_parser(&parser_ty, &meta)?;

                    if !meta.input.is_empty() {
                        return Err(meta.error("`ws` does not accept arguments"));
                    }

                    let field_ty = &field.ty;
                    parser_ty = Some(parse_quote!(#crate_path::combinators::ws::Ws<#field_ty>));
                    mappers.push(FieldMapper::Infallible(
                        parse_quote!(|__typeward_ws| __typeward_ws.into_inner()),
                    ));
                    Ok(())
                } else if meta.path.is_ident("ignore") {
                    ensure_no_parser(&parser_ty, &meta)?;

                    let field_ty = &field.ty;

                    if meta.input.is_empty() {
                        // The field type is the parser, including any `Ignore<T>` wrapper,
                        // and its parsed value is already the field's value.
                        parser_ty = Some(field_ty.clone());
                    } else {
                        let content;
                        syn::parenthesized!(content in meta.input);
                        let parser = content.parse::<Type>()?;
                        if !content.is_empty() {
                            return Err(content.error("unexpected tokens in `ignore` argument"));
                        }

                        parser_ty = Some(parser);
                        mappers.push(FieldMapper::Infallible(parse_quote!(|_| ())));
                    }

                    Ok(())
                } else if meta.path.is_ident("punct") {
                    ensure_no_parser(&parser_ty, &meta)?;

                    let field_ty = &field.ty;

                    if meta.input.is_empty() {
                        // Wrap the field's token type in whitespace handling, then map the
                        // parsed `Ws<T>` back to the field's inner token type `T`.
                        parser_ty = Some(parse_quote!(#crate_path::combinators::ws::Ws<#field_ty>));
                        mappers.push(FieldMapper::Infallible(parse_quote!(
                            |__typeward_punct| __typeward_punct.into_inner()
                        )));
                    } else {
                        let content;
                        syn::parenthesized!(content in meta.input);
                        let token = content.parse::<Type>()?;
                        if !content.is_empty() {
                            return Err(content.error("unexpected tokens in `punct` argument"));
                        }

                        parser_ty = Some(parse_quote!(#crate_path::combinators::ws::Ws<#token>));
                        mappers.push(FieldMapper::Infallible(parse_quote!(|_| ())));
                    }

                    Ok(())
                } else if meta.path.is_ident("separated0") {
                    ensure_no_parser(&parser_ty, &meta)?;

                    let content;
                    syn::parenthesized!(content in meta.input);
                    let separator = content.parse::<Type>()?;
                    if !content.is_empty() {
                        return Err(content.error("unexpected tokens in `separated0` argument"));
                    }

                    let element = separated_element_type(&field.ty);
                    parser_ty = Some(parse_quote!(
                        #crate_path::combinators::Separated0<
                            #element,
                            #crate_path::combinators::ws::Ws<#separator>,
                        >
                    ));
                    mappers.push(FieldMapper::Infallible(parse_quote!(
                        |__typeward_items| __typeward_items.into_items().into()
                    )));
                    Ok(())
                } else if meta.path.is_ident("separated1") {
                    ensure_no_parser(&parser_ty, &meta)?;

                    let content;
                    syn::parenthesized!(content in meta.input);
                    let separator = content.parse::<Type>()?;
                    if !content.is_empty() {
                        return Err(content.error("unexpected tokens in `separated1` argument"));
                    }

                    let element = separated_element_type(&field.ty);
                    parser_ty = Some(parse_quote!(
                        #crate_path::combinators::Separated<
                            #element,
                            #crate_path::combinators::ws::Ws<#separator>,
                        >
                    ));
                    mappers.push(FieldMapper::Infallible(parse_quote!(
                        |__typeward_items| __typeward_items.into_items().into()
                    )));
                    Ok(())
                } else if meta.path.is_ident("flag") {
                    ensure_no_parser(&parser_ty, &meta)?;

                    let content;
                    syn::parenthesized!(content in meta.input);
                    let marker = content.parse::<Type>()?;
                    if !content.is_empty() {
                        return Err(content.error("unexpected tokens in `flag` argument"));
                    }

                    parser_ty = Some(parse_quote!(::core::option::Option<#marker>));
                    mappers.push(FieldMapper::Infallible(parse_quote!(
                        |__typeward_flag| __typeward_flag.is_some().into()
                    )));
                    Ok(())
                } else if meta.path.is_ident("default") {
                    if default {
                        return Err(meta.error("duplicate `default` argument"));
                    }

                    if !meta.input.is_empty() {
                        return Err(meta.error("`default` does not accept arguments"));
                    }

                    default = true;
                    Ok(())
                } else if meta.path.is_ident("map") {
                    let content;
                    syn::parenthesized!(content in meta.input);

                    let mapper = content.parse::<Expr>()?;

                    if !content.is_empty() {
                        return Err(content.error("unexpected tokens in `map` argument"));
                    }

                    mappers.push(FieldMapper::Infallible(mapper));
                    Ok(())
                } else if meta.path.is_ident("try_map") {
                    let content;
                    syn::parenthesized!(content in meta.input);

                    let mapper = content.parse::<Expr>()?;

                    if !content.is_empty() {
                        return Err(content.error("unexpected tokens in `try_map` argument"));
                    }

                    mappers.push(FieldMapper::Fallible(mapper));
                    Ok(())
                } else {
                    Err(meta.error(
                        "unsupported parse field attribute; expected `ws`, `from(Type[, mapper])`, `ignore`, `punct`, `separated0(Separator)`, `separated1(Separator)`, `flag(Marker)`, `default`, `map(expr)`, or `try_map(expr)`",
                    ))
                }
            })?;
        }

        if ws_all && parser_ty.is_none() {
            let field_ty = &field.ty;
            parser_ty = Some(parse_quote!(#crate_path::combinators::ws::Ws<#field_ty>));
            mappers.push(FieldMapper::Infallible(parse_quote!(|__typeward_ws| {
                __typeward_ws.into_inner()
            })));
        }

        if default {
            let base = parser_ty.take().unwrap_or_else(|| field.ty.clone());
            parser_ty = Some(parse_quote!(::core::option::Option<#base>));
            mappers.insert(
                0,
                FieldMapper::Infallible(parse_quote!(
                    |__typeward_optional| __typeward_optional.unwrap_or_default()
                )),
            );
        }

        Ok(Self { parser_ty, mappers })
    }

    pub(crate) fn parser_ty_or(&self, fallback: &Type) -> Type {
        self.parser_ty
            .as_ref()
            .cloned()
            .unwrap_or_else(|| fallback.clone())
    }

    pub(crate) fn mappers(&self) -> Vec<FieldMapper> {
        self.mappers.clone()
    }
}

fn ensure_no_parser(
    parser_ty: &Option<Type>,
    meta: &syn::meta::ParseNestedMeta<'_>,
) -> syn::Result<()> {
    if parser_ty.is_some() {
        Err(meta.error(
            "duplicate parser source; only one of `from`, `ws`, `ignore`, `punct`, `separated0`, `separated1`, or `flag` may be used",
        ))
    } else {
        Ok(())
    }
}

fn separated_element_type(ty: &Type) -> Type {
    // A parameterized collection usually exposes its item type as its single
    // generic argument, so use that directly. Otherwise leave the item type
    // to be inferred from the field's `From<Vec<T>>` implementation.
    if let Type::Path(TypePath { qself: None, path }) = ty
        && let Some(segment) = path.segments.last()
        && let PathArguments::AngleBracketed(arguments) = &segment.arguments
    {
        let mut types = arguments.args.iter().filter_map(|argument| match argument {
            GenericArgument::Type(ty) => Some(ty.clone()),
            _ => None,
        });

        if let Some(element) = types.next()
            && types.next().is_none()
        {
            return element;
        }
    }

    parse_quote!(_)
}
