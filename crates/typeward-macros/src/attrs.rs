use darling::{FromDeriveInput, FromField, FromMeta, ast::NestedMeta, util::Flag};
use syn::{
    DeriveInput, Expr, Field, GenericArgument, Path, PathArguments, Token, Type, TypePath,
    parse::{Parse, ParseStream},
    parse_quote,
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

/// Staging struct which lets darling handle dispatch and duplicate detection for
/// every field attribute.
#[derive(FromField)]
#[darling(attributes(parse))]
struct FieldAttrsInput {
    #[darling(default)]
    ws: Flag,
    #[darling(default)]
    ignore: Option<MaybeParenthesized<Type>>,
    #[darling(default)]
    punct: Option<MaybeParenthesized<Type>>,
    #[darling(default)]
    separated0: Option<Parenthesized<Type>>,
    #[darling(default)]
    separated1: Option<Parenthesized<Type>>,
    #[darling(default)]
    flag: Option<Parenthesized<Type>>,
    #[darling(default)]
    default: Option<DefaultValue>,
    #[darling(flatten)]
    mappers: MapperPipeline,
}

/// Keeps `from`, `map`, and `try_map` in declaration order so mapper pipelines
/// behave exactly as they are written.
#[derive(Default)]
struct MapperPipeline {
    parser_ty: Option<Type>,
    steps: Vec<FieldMapper>,
}

struct FromArgs {
    parser_ty: Type,
    mapper: Option<Expr>,
}

struct Parenthesized<T>(T);

enum MaybeParenthesized<T> {
    Whole,
    Value(T),
}

enum DefaultValue {
    Default,
    Expr(Expr),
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

impl FromMeta for MapperPipeline {
    fn from_list(items: &[NestedMeta]) -> darling::Result<Self> {
        let mut pipeline = Self::default();

        for item in items {
            let NestedMeta::Meta(meta) = item else {
                return Err(darling::Error::custom(
                    "expected a `name` or `name(...)` parse attribute",
                )
                .with_span(item));
            };

            let path = meta.path();
            if path.is_ident("from") {
                if pipeline.parser_ty.is_some() {
                    return Err(darling::Error::duplicate_field("from").with_span(meta));
                }

                let FromArgs { parser_ty, mapper } = parse_parenthesized(meta)?;
                pipeline.parser_ty = Some(parser_ty);
                if let Some(mapper) = mapper {
                    pipeline.steps.push(FieldMapper::Infallible(mapper));
                }
            } else if path.is_ident("map") {
                pipeline
                    .steps
                    .push(FieldMapper::Infallible(parse_parenthesized(meta)?));
            } else if path.is_ident("try_map") {
                pipeline
                    .steps
                    .push(FieldMapper::Fallible(parse_parenthesized(meta)?));
            } else {
                return Err(darling::Error::unknown_field_path(path).with_span(meta));
            }
        }

        Ok(pipeline)
    }
}

impl<T: Parse> FromMeta for Parenthesized<T> {
    fn from_meta(meta: &syn::Meta) -> darling::Result<Self> {
        parse_parenthesized(meta).map(Self)
    }
}

impl<T: Parse> FromMeta for MaybeParenthesized<T> {
    fn from_word() -> darling::Result<Self> {
        Ok(Self::Whole)
    }

    fn from_meta(meta: &syn::Meta) -> darling::Result<Self> {
        match meta {
            syn::Meta::Path(_) => Ok(Self::Whole),
            syn::Meta::List(_) => parse_parenthesized(meta).map(Self::Value),
            syn::Meta::NameValue(_) => {
                Err(darling::Error::custom("expected parenthesized arguments").with_span(meta))
            }
        }
    }
}

impl FromMeta for DefaultValue {
    fn from_word() -> darling::Result<Self> {
        Ok(Self::Default)
    }

    fn from_meta(meta: &syn::Meta) -> darling::Result<Self> {
        match meta {
            syn::Meta::Path(_) => Ok(Self::Default),
            syn::Meta::List(_) => parse_parenthesized(meta).map(Self::Expr),
            syn::Meta::NameValue(name_value) => Ok(Self::Expr(name_value.value.clone())),
        }
    }
}

fn parse_parenthesized<T: Parse>(meta: &syn::Meta) -> darling::Result<T> {
    let syn::Meta::List(list) = meta else {
        return Err(darling::Error::custom("expected parenthesized arguments").with_span(meta));
    };

    list.parse_args::<T>()
        .map_err(|error| darling::Error::custom(error).with_span(list))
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
        let input = <FieldAttrsInput as FromField>::from_field(field).map_err(syn::Error::from)?;
        Self::resolve(input, field, crate_path, ws_all).map_err(Into::into)
    }

    fn resolve(
        input: FieldAttrsInput,
        field: &Field,
        crate_path: &Path,
        ws_all: bool,
    ) -> darling::Result<Self> {
        let field_ty = &field.ty;
        let mut parser_ty = input.mappers.parser_ty;
        let mut mappers = input.mappers.steps;

        if input.ws.is_present() {
            ensure_no_parser(&parser_ty, field)?;
            parser_ty = Some(parse_quote!(#crate_path::combinators::ws::Ws<#field_ty>));
            mappers.insert(
                0,
                FieldMapper::Infallible(parse_quote!(|__typeward_ws| {
                    __typeward_ws.into_inner()
                })),
            );
        }

        if let Some(ignore) = input.ignore {
            ensure_no_parser(&parser_ty, field)?;
            match ignore {
                MaybeParenthesized::Whole => {
                    // The field type is the parser, including any `Ignore<T>` wrapper,
                    // and its parsed value is already the field's value.
                    parser_ty = Some(field_ty.clone());
                }
                MaybeParenthesized::Value(parser) => {
                    parser_ty = Some(parser);
                    mappers.insert(0, FieldMapper::Infallible(parse_quote!(|_| ())));
                }
            }
        }

        if let Some(punct) = input.punct {
            ensure_no_parser(&parser_ty, field)?;
            match punct {
                MaybeParenthesized::Whole => {
                    // Wrap the field's token type in whitespace handling, then map the
                    // parsed `Ws<T>` back to the field's inner token type `T`.
                    parser_ty = Some(parse_quote!(#crate_path::combinators::ws::Ws<#field_ty>));
                    mappers.insert(
                        0,
                        FieldMapper::Infallible(parse_quote!(
                            |__typeward_punct| __typeward_punct.into_inner()
                        )),
                    );
                }
                MaybeParenthesized::Value(token_ty) => {
                    parser_ty = Some(parse_quote!(#crate_path::combinators::ws::Ws<#token_ty>));
                    mappers.insert(0, FieldMapper::Infallible(parse_quote!(|_| ())));
                }
            }
        }

        if let Some(Parenthesized(separator)) = input.separated0 {
            ensure_no_parser(&parser_ty, field)?;
            let element = separated_element_type(field_ty);
            parser_ty = Some(parse_quote!(
                #crate_path::combinators::Separated0<
                    #element,
                    #crate_path::combinators::ws::Ws<#separator>,
                >
            ));
            mappers.insert(
                0,
                FieldMapper::Infallible(parse_quote!(|__typeward_items| __typeward_items
                    .into_items()
                    .into())),
            );
        }

        if let Some(Parenthesized(separator)) = input.separated1 {
            ensure_no_parser(&parser_ty, field)?;
            let element = separated_element_type(field_ty);
            parser_ty = Some(parse_quote!(
                #crate_path::combinators::Separated<
                    #element,
                    #crate_path::combinators::ws::Ws<#separator>,
                >
            ));
            mappers.insert(
                0,
                FieldMapper::Infallible(parse_quote!(|__typeward_items| __typeward_items
                    .into_items()
                    .into())),
            );
        }

        if let Some(Parenthesized(marker)) = input.flag {
            ensure_no_parser(&parser_ty, field)?;
            parser_ty = Some(parse_quote!(::core::option::Option<#marker>));
            mappers.insert(
                0,
                FieldMapper::Infallible(parse_quote!(|__typeward_flag| __typeward_flag
                    .is_some()
                    .into())),
            );
        }

        if ws_all && parser_ty.is_none() {
            parser_ty = Some(parse_quote!(#crate_path::combinators::ws::Ws<#field_ty>));
            mappers.push(FieldMapper::Infallible(parse_quote!(|__typeward_ws| {
                __typeward_ws.into_inner()
            })));
        }

        if let Some(default) = input.default {
            let base = parser_ty.take().unwrap_or_else(|| field_ty.clone());
            parser_ty = Some(parse_quote!(::core::option::Option<#base>));
            let mapper = match default {
                DefaultValue::Default => {
                    parse_quote!(|__typeward_optional| __typeward_optional.unwrap_or_default())
                }
                DefaultValue::Expr(default_value) => parse_quote!(
                    |__typeward_optional| __typeward_optional.unwrap_or_else(|| #default_value)
                ),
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

fn ensure_no_parser(parser_ty: &Option<Type>, field: &Field) -> darling::Result<()> {
    if parser_ty.is_some() {
        Err(darling::Error::custom(
            "duplicate parser source; only one of `from`, `ws`, `ignore`, `punct`, `separated0`, `separated1`, or `flag` may be used",
        )
        .with_span(field))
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
