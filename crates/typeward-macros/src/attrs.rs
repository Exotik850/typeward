use darling::{FromDeriveInput, FromField, FromMeta, ast::NestedMeta, util::Flag};
use proc_macro2::Span;
use syn::{
    DeriveInput, Expr, Field, GenericArgument, Path, PathArguments, Token, Type, TypePath,
    parse::{Parse, ParseStream},
    parse_quote,
    spanned::Spanned,
};

#[derive(FromDeriveInput)]
#[darling(attributes(parse))]
pub(crate) struct ContainerAttrs {
    #[darling(rename = "crate", default = default_crate_path)]
    pub(crate) crate_path: Path,
    #[darling(default)]
    pub(crate) recursive: Flag,
    #[darling(default)]
    pub(crate) ws_all: Flag,
    #[darling(default)]
    pub(crate) spanned: Flag,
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

#[derive(FromField)]
#[darling(attributes(parse))]
struct RawFieldAttrs {
    #[darling(flatten)]
    directives: FieldDirectives,
}

#[derive(Default)]
struct FieldDirectives {
    directives: Vec<FieldDirective>,
}

struct FieldDirective {
    span: Span,
    kind: FieldDirectiveKind,
}

enum FieldDirectiveKind {
    From {
        parser_ty: Type,
        mapper: Option<Expr>,
    },
    Ws,
    Ignore {
        parser_ty: Option<Type>,
    },
    Punct {
        token_ty: Option<Type>,
    },
    Separated0 {
        separator: Type,
    },
    Separated1 {
        separator: Type,
    },
    Flag {
        marker: Type,
    },
    Default {
        value: Option<Expr>,
    },
    Map {
        mapper: Expr,
    },
    TryMap {
        mapper: Expr,
    },
}

struct FromArgs {
    parser_ty: Type,
    mapper: Option<Expr>,
}

impl Parse for FromArgs {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let parser_ty = input.parse()?;
        let mapper = if input.is_empty() {
            None
        } else {
            input.parse::<Token![,]>()?;
            if input.is_empty() {
                return Err(input.error("expected mapper expression after comma"));
            }
            Some(input.parse()?)
        };

        Ok(Self { parser_ty, mapper })
    }
}

impl FromMeta for FieldDirectives {
    fn from_list(items: &[NestedMeta]) -> darling::Result<Self> {
        let directives = items
            .iter()
            .map(parse_directive)
            .collect::<darling::Result<Vec<_>>>()?;

        Ok(Self { directives })
    }
}

fn parse_directive(item: &NestedMeta) -> darling::Result<FieldDirective> {
    let NestedMeta::Meta(meta) = item else {
        return Err(
            darling::Error::custom("expected a `name` or `name(...)` parse attribute")
                .with_span(item),
        );
    };

    let span = meta.span();
    let path = meta.path();
    let kind = if path.is_ident("from") {
        let args = parse_list::<FromArgs>(meta)?;
        FieldDirectiveKind::From {
            parser_ty: args.parser_ty,
            mapper: args.mapper,
        }
    } else if path.is_ident("ws") {
        ensure_word(meta, "ws")?;
        FieldDirectiveKind::Ws
    } else if path.is_ident("ignore") {
        FieldDirectiveKind::Ignore {
            parser_ty: parse_optional_type(meta)?,
        }
    } else if path.is_ident("punct") {
        FieldDirectiveKind::Punct {
            token_ty: parse_optional_type(meta)?,
        }
    } else if path.is_ident("separated0") {
        FieldDirectiveKind::Separated0 {
            separator: parse_list::<Type>(meta)?,
        }
    } else if path.is_ident("separated1") {
        FieldDirectiveKind::Separated1 {
            separator: parse_list::<Type>(meta)?,
        }
    } else if path.is_ident("flag") {
        FieldDirectiveKind::Flag {
            marker: parse_list::<Type>(meta)?,
        }
    } else if path.is_ident("default") {
        FieldDirectiveKind::Default {
            value: parse_optional_expr(meta)?,
        }
    } else if path.is_ident("map") {
        FieldDirectiveKind::Map {
            mapper: parse_list::<Expr>(meta)?,
        }
    } else if path.is_ident("try_map") {
        FieldDirectiveKind::TryMap {
            mapper: parse_list::<Expr>(meta)?,
        }
    } else {
        return Err(darling::Error::custom(
            "unsupported parse field attribute; expected `ws`, `from(Type[, mapper])`, `ignore`, `punct`, `separated0(Separator)`, `separated1(Separator)`, `flag(Marker)`, `default`, `map(expr)`, or `try_map(expr)`",
        )
        .with_span(meta));
    };

    Ok(FieldDirective { span, kind })
}

fn parse_list<T: Parse>(meta: &syn::Meta) -> darling::Result<T> {
    let syn::Meta::List(list) = meta else {
        return Err(darling::Error::custom("expected parenthesized arguments").with_span(meta));
    };

    list.parse_args::<T>()
        .map_err(|error| darling::Error::custom(error).with_span(list))
}

fn parse_optional_expr(meta: &syn::Meta) -> darling::Result<Option<Expr>> {
    match meta {
        syn::Meta::Path(_) => Ok(None),
        syn::Meta::List(_) => parse_list::<Expr>(meta).map(Some),
        syn::Meta::NameValue(name_value) => Ok(Some(name_value.value.clone())),
    }
}

fn parse_optional_type(meta: &syn::Meta) -> darling::Result<Option<Type>> {
    match meta {
        syn::Meta::Path(_) => Ok(None),
        syn::Meta::List(_) => parse_list::<Type>(meta).map(Some),
        syn::Meta::NameValue(_) => {
            Err(darling::Error::custom("expected parenthesized arguments").with_span(meta))
        }
    }
}

fn ensure_word(meta: &syn::Meta, name: &str) -> darling::Result<()> {
    if matches!(meta, syn::Meta::Path(_)) {
        Ok(())
    } else {
        Err(darling::Error::custom(format!("`{name}` does not accept arguments")).with_span(meta))
    }
}

fn default_crate_path() -> Path {
    parse_quote!(::typeward)
}

impl ContainerAttrs {
    pub(crate) fn from_input(input: &DeriveInput) -> syn::Result<Self> {
        <Self as FromDeriveInput>::from_derive_input(input).map_err(Into::into)
    }
}

impl FieldAttrs {
    pub(crate) fn from_field(field: &Field, crate_path: &Path, ws_all: bool) -> syn::Result<Self> {
        let attrs = <RawFieldAttrs as FromField>::from_field(field).map_err(syn::Error::from)?;
        Self::resolve(field, crate_path, ws_all, attrs.directives.directives).map_err(Into::into)
    }

    fn resolve(
        field: &Field,
        crate_path: &Path,
        ws_all: bool,
        directives: Vec<FieldDirective>,
    ) -> darling::Result<Self> {
        let mut parser_ty: Option<Type> = None;
        let mut mappers: Vec<FieldMapper> = Vec::new();
        let mut default: Option<(Span, Option<Expr>)> = None;

        for directive in directives {
            let span = directive.span;
            match directive.kind {
                FieldDirectiveKind::From {
                    parser_ty: from_parser_ty,
                    mapper,
                } => {
                    ensure_no_parser(&parser_ty, span)?;
                    parser_ty = Some(from_parser_ty);
                    if let Some(mapper) = mapper {
                        mappers.push(FieldMapper::Infallible(mapper));
                    }
                }
                FieldDirectiveKind::Ws => {
                    ensure_no_parser(&parser_ty, span)?;
                    let field_ty = &field.ty;
                    parser_ty = Some(parse_quote!(#crate_path::combinators::ws::Ws<#field_ty>));
                    mappers.push(FieldMapper::Infallible(parse_quote!(|__typeward_ws| {
                        __typeward_ws.into_inner()
                    })));
                }
                FieldDirectiveKind::Ignore { parser_ty: parser } => {
                    ensure_no_parser(&parser_ty, span)?;
                    if let Some(parser) = parser {
                        parser_ty = Some(parser);
                        mappers.push(FieldMapper::Infallible(parse_quote!(|_| ())));
                    } else {
                        // The field type is the parser, including any `Ignore<T>` wrapper,
                        // and its parsed value is already the field's value.
                        parser_ty = Some(field.ty.clone());
                    }
                }
                FieldDirectiveKind::Punct { token_ty } => {
                    ensure_no_parser(&parser_ty, span)?;
                    if let Some(token_ty) = token_ty {
                        parser_ty = Some(parse_quote!(#crate_path::combinators::ws::Ws<#token_ty>));
                        mappers.push(FieldMapper::Infallible(parse_quote!(|_| ())));
                    } else {
                        // Wrap the field's token type in whitespace handling, then map the
                        // parsed `Ws<T>` back to the field's inner token type `T`.
                        let field_ty = &field.ty;
                        parser_ty = Some(parse_quote!(#crate_path::combinators::ws::Ws<#field_ty>));
                        mappers.push(FieldMapper::Infallible(parse_quote!(|__typeward_punct| {
                            __typeward_punct.into_inner()
                        })));
                    }
                }
                FieldDirectiveKind::Separated0 { separator } => {
                    ensure_no_parser(&parser_ty, span)?;
                    let element = separated_element_type(&field.ty);
                    parser_ty = Some(parse_quote!(
                        #crate_path::combinators::Separated0<
                            #element,
                            #crate_path::combinators::ws::Ws<#separator>,
                        >
                    ));
                    mappers.push(FieldMapper::Infallible(parse_quote!(|__typeward_items| {
                        __typeward_items.into_items().into()
                    })));
                }
                FieldDirectiveKind::Separated1 { separator } => {
                    ensure_no_parser(&parser_ty, span)?;
                    let element = separated_element_type(&field.ty);
                    parser_ty = Some(parse_quote!(
                        #crate_path::combinators::Separated<
                            #element,
                            #crate_path::combinators::ws::Ws<#separator>,
                        >
                    ));
                    mappers.push(FieldMapper::Infallible(parse_quote!(|__typeward_items| {
                        __typeward_items.into_items().into()
                    })));
                }
                FieldDirectiveKind::Flag { marker } => {
                    ensure_no_parser(&parser_ty, span)?;
                    parser_ty = Some(parse_quote!(::core::option::Option<#marker>));
                    mappers.push(FieldMapper::Infallible(parse_quote!(|__typeward_flag| {
                        __typeward_flag.is_some().into()
                    })));
                }
                FieldDirectiveKind::Default { value } => {
                    if default.replace((span, value)).is_some() {
                        return Err(
                            darling::Error::custom("duplicate `default` argument").with_span(&span)
                        );
                    }
                }
                FieldDirectiveKind::Map { mapper } => {
                    mappers.push(FieldMapper::Infallible(mapper));
                }
                FieldDirectiveKind::TryMap { mapper } => {
                    mappers.push(FieldMapper::Fallible(mapper));
                }
            }
        }

        if ws_all && parser_ty.is_none() {
            let field_ty = &field.ty;
            parser_ty = Some(parse_quote!(#crate_path::combinators::ws::Ws<#field_ty>));
            mappers.push(FieldMapper::Infallible(parse_quote!(|__typeward_ws| {
                __typeward_ws.into_inner()
            })));
        }

        if let Some((_, default_value)) = default {
            let base = parser_ty.take().unwrap_or_else(|| field.ty.clone());
            parser_ty = Some(parse_quote!(::core::option::Option<#base>));
            let mapper = match default_value {
                Some(default_value) => parse_quote!(
                    |__typeward_optional| __typeward_optional.unwrap_or_else(|| #default_value)
                ),
                None => parse_quote!(|__typeward_optional| __typeward_optional.unwrap_or_default()),
            };
            mappers.insert(0, FieldMapper::Infallible(mapper));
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

fn ensure_no_parser(parser_ty: &Option<Type>, span: Span) -> darling::Result<()> {
    if parser_ty.is_some() {
        Err(darling::Error::custom(
            "duplicate parser source; only one of `from`, `ws`, `ignore`, `punct`, `separated0`, `separated1`, or `flag` may be used",
        )
        .with_span(&span))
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
