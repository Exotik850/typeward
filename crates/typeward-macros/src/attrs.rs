use darling::{FromDeriveInput, FromField, FromMeta, ast::NestedMeta, util::Flag};
use quote::{ToTokens, quote};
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
    pub(crate) unpack: bool,
}

#[derive(Clone)]
pub(crate) enum FieldMapper {
    Infallible(Expr),
    Fallible(Expr),
}

#[derive(FromField)]
#[darling(attributes(parse))]
struct FieldAttrsInput {
    #[darling(flatten)]
    directives: FieldDirectives,
}

/// One attribute from `#[parse(...)]`.
///
/// Deriving `FromMeta` on an enum makes darling dispatch on the attribute name
/// for us, so adding a field attribute is just a new variant and a match arm.
#[derive(FromMeta)]
enum FieldDirective {
    From(FromArgs),
    #[darling(rename = "ws")]
    Ws,
    Ignore(MaybeParenthesized<Type>),
    Punct(MaybeParenthesized<Type>),
    #[darling(rename = "separated0")]
    Separated0(Parenthesized<Type>),
    #[darling(rename = "separated1")]
    Separated1(Parenthesized<Type>),
    Flag(Parenthesized<Type>),
    Default(DefaultValue),
    Map(Parenthesized<Expr>),
    TryMap(Parenthesized<Expr>),
}

#[derive(Default)]
struct FieldDirectives(Vec<FieldDirective>);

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

impl FromMeta for FieldDirectives {
    fn from_list(items: &[NestedMeta]) -> darling::Result<Self> {
        items
            .iter()
            .map(|item| <FieldDirective as FromMeta>::from_list(std::slice::from_ref(item)))
            .collect::<darling::Result<Vec<_>>>()
            .map(Self)
    }
}

impl FromMeta for FromArgs {
    fn from_meta(meta: &syn::Meta) -> darling::Result<Self> {
        match meta {
            syn::Meta::List(_) => parse_argument(meta),
            syn::Meta::NameValue(name_value) => Ok(Self {
                parser_ty: parse_tokens(&name_value.value)?,
                mapper: None,
            }),
            syn::Meta::Path(_) => Err(expected_arguments(meta)),
        }
    }
}

impl<T: Parse> FromMeta for Parenthesized<T> {
    fn from_meta(meta: &syn::Meta) -> darling::Result<Self> {
        parse_argument(meta).map(Self)
    }
}

impl<T: Parse> FromMeta for MaybeParenthesized<T> {
    fn from_word() -> darling::Result<Self> {
        Ok(Self::Whole)
    }

    fn from_meta(meta: &syn::Meta) -> darling::Result<Self> {
        match meta {
            syn::Meta::Path(_) => Ok(Self::Whole),
            _ => parse_argument(meta).map(Self::Value),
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
            syn::Meta::List(_) => parse_argument(meta).map(Self::Expr),
            syn::Meta::NameValue(name_value) => parse_tokens(&name_value.value).map(Self::Expr),
        }
    }
}

impl FieldDirective {
    fn apply(self, plan: &mut FieldPlanBuilder<'_>) -> darling::Result<()> {
        match self {
            Self::From(FromArgs { parser_ty, mapper }) => {
                plan.set_parser(parser_ty)?;
                match mapper {
                    Some(mapper) => plan.infallible(mapper),
                    None => plan.unpack_from = true,
                }
            }
            Self::Ws => plan.whitespace_field()?,
            Self::Ignore(ignore) => match ignore {
                MaybeParenthesized::Whole => {
                    // The field type is the parser, including any `Ignore<T>` wrapper,
                    // and its parsed value is already the field's value.
                    plan.set_field_type_parser()?;
                }
                MaybeParenthesized::Value(parser) => {
                    plan.set_parser(parser)?;
                    plan.infallible(parse_quote!(|_| ()));
                }
            },
            Self::Punct(punct) => match punct {
                MaybeParenthesized::Whole => plan.whitespace_field()?,
                MaybeParenthesized::Value(token_ty) => {
                    plan.whitespace(&token_ty)?;
                    plan.infallible(parse_quote!(|_| ()));
                }
            },
            Self::Separated0(Parenthesized(separator)) => plan.separated(false, separator)?,
            Self::Separated1(Parenthesized(separator)) => plan.separated(true, separator)?,
            Self::Flag(Parenthesized(marker)) => {
                plan.set_parser(parse_quote!(::core::option::Option<#marker>))?;
                plan.infallible(parse_quote!(|__typeward_flag| __typeward_flag
                    .is_some()
                    .into()));
            }
            Self::Default(value) => plan.set_default(value)?,
            Self::Map(Parenthesized(mapper)) => plan.infallible(mapper),
            Self::TryMap(Parenthesized(mapper)) => plan.fallible(mapper),
        }

        Ok(())
    }
}

struct FieldPlanBuilder<'a> {
    field: &'a Field,
    crate_path: &'a Path,
    parser_ty: Option<Type>,
    mappers: Vec<FieldMapper>,
    default: Option<DefaultValue>,
    unpack_from: bool,
}

impl<'a> FieldPlanBuilder<'a> {
    fn new(field: &'a Field, crate_path: &'a Path) -> Self {
        Self {
            field,
            crate_path,
            parser_ty: None,
            mappers: Vec::new(),
            default: None,
            unpack_from: false,
        }
    }

    fn set_parser(&mut self, parser_ty: Type) -> darling::Result<()> {
        if self.parser_ty.is_some() {
            return Err(darling::Error::custom(
                "duplicate parser source; only one of `from`, `ws`, `ignore`, `punct`, `separated0`, `separated1`, or `flag` may be used",
            )
            .with_span(self.field));
        }

        self.parser_ty = Some(parser_ty);
        Ok(())
    }

    fn set_field_type_parser(&mut self) -> darling::Result<()> {
        self.set_parser(self.field.ty.clone())
    }

    fn whitespace_field(&mut self) -> darling::Result<()> {
        let field_ty = self.field.ty.clone();
        self.whitespace(&field_ty)
    }

    fn whitespace(&mut self, token_ty: &Type) -> darling::Result<()> {
        let crate_path = self.crate_path;
        self.set_parser(parse_quote!(#crate_path::combinators::ws::Ws<#token_ty>))?;
        self.infallible(parse_quote!(|__typeward_ws| __typeward_ws.into_inner()));
        Ok(())
    }

    fn separated(&mut self, one_or_more: bool, separator: Type) -> darling::Result<()> {
        let crate_path = self.crate_path;
        let element = separated_element_type(&self.field.ty);
        let combinator = if one_or_more {
            quote!(#crate_path::combinators::Separated)
        } else {
            quote!(#crate_path::combinators::Separated0)
        };
        self.set_parser(parse_quote!(
            #combinator<
                #element,
                #crate_path::combinators::ws::Ws<#separator>,
            >
        ))?;
        self.infallible(parse_quote!(|__typeward_items| __typeward_items
            .into_items()
            .into()));
        Ok(())
    }

    fn infallible(&mut self, mapper: Expr) {
        self.mappers.push(FieldMapper::Infallible(mapper));
    }

    fn fallible(&mut self, mapper: Expr) {
        self.mappers.push(FieldMapper::Fallible(mapper));
    }

    fn set_default(&mut self, value: DefaultValue) -> darling::Result<()> {
        if self.default.replace(value).is_some() {
            return Err(
                darling::Error::custom("duplicate `default` argument").with_span(self.field)
            );
        }

        Ok(())
    }

    fn finish(mut self, ws_all: bool) -> darling::Result<FieldAttrs> {
        if ws_all && self.parser_ty.is_none() {
            self.whitespace_field()?;
        }

        if let Some(default) = self.default {
            let base = self
                .parser_ty
                .take()
                .unwrap_or_else(|| self.field.ty.clone());
            self.parser_ty = Some(parse_quote!(::core::option::Option<#base>));
            let crate_path = self.crate_path;
            let unpack_from = self.unpack_from;
            let mapper = match default {
                DefaultValue::Default if unpack_from => parse_quote!(
                    |__typeward_optional| ::core::option::Option::map(
                        __typeward_optional,
                        |__typeward_value| #crate_path::parse::Unpack::unpack(__typeward_value),
                    )
                    .unwrap_or_default()
                ),
                DefaultValue::Expr(default_value) if unpack_from => parse_quote!(
                    |__typeward_optional| ::core::option::Option::map(
                        __typeward_optional,
                        |__typeward_value| #crate_path::parse::Unpack::unpack(__typeward_value),
                    )
                    .unwrap_or_else(|| #default_value)
                ),
                DefaultValue::Default => {
                    parse_quote!(|__typeward_optional| __typeward_optional.unwrap_or_default())
                }
                DefaultValue::Expr(default_value) => parse_quote!(
                    |__typeward_optional| __typeward_optional.unwrap_or_else(|| #default_value)
                ),
            };
            self.mappers.insert(0, FieldMapper::Infallible(mapper));
        }

        Ok(FieldAttrs {
            parser_ty: self.parser_ty,
            unpack: self.unpack_from && self.mappers.is_empty(),
            mappers: self.mappers,
        })
    }
}

fn parse_argument<T: Parse>(meta: &syn::Meta) -> darling::Result<T> {
    match meta {
        syn::Meta::List(list) => list
            .parse_args::<T>()
            .map_err(|error| darling::Error::custom(error).with_span(list)),
        syn::Meta::NameValue(name_value) => parse_tokens(&name_value.value),
        syn::Meta::Path(_) => Err(expected_arguments(meta)),
    }
}

fn parse_tokens<T: Parse>(tokens: &impl ToTokens) -> darling::Result<T> {
    syn::parse2(tokens.to_token_stream()).map_err(darling::Error::custom)
}

fn expected_arguments(meta: &syn::Meta) -> darling::Error {
    darling::Error::custom("expected arguments in parentheses or after `=`").with_span(meta)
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
        let FieldAttrsInput { directives } =
            <FieldAttrsInput as FromField>::from_field(field).map_err(syn::Error::from)?;
        let mut plan = FieldPlanBuilder::new(field, crate_path);

        for directive in directives.0 {
            directive.apply(&mut plan)?;
        }

        plan.finish(ws_all).map_err(Into::into)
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

fn separated_element_type(ty: &Type) -> Type {
    // A parameterized collection usually exposes its item type as its single
    // generic argument, so use that directly. Otherwise leave the item type
    // to be inferred from the field's `From<Vec<T>>` implementation.
    if let Type::Path(TypePath {
        qself: None,
        path,
        attrs: _,
    }) = ty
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
