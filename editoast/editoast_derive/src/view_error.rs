use darling::FromDeriveInput;
use darling::FromField;
use darling::FromMeta;
use darling::FromVariant;
use darling::Result;
use darling::ast;
use proc_macro2::TokenStream;
use quote::ToTokens;
use syn::DeriveInput;

#[derive(Debug, FromDeriveInput)]
#[darling(
    attributes(view_error),
    forward_attrs(allow, doc, cfg, from, error),
    supports(
        struct_newtype,
        struct_named,
        struct_tuple,
        struct_unit,
        enum_named,
        enum_tuple,
        enum_unit,
    )
)]
struct Args {
    ident: syn::Ident,
    data: ast::Data<VariantArgs, FieldArgs>,

    /// Changes the base name of the error label
    #[darling(default)]
    name: Option<String>,

    /// Whether to include type data into the error `context` field
    ///
    /// Default: false
    /// Incompatible with `context_with`.
    #[darling(default)]
    context: bool,

    #[darling(flatten)]
    struct_error: StructArgs,
}

#[derive(Debug, FromVariant)]
#[darling(attributes(view_error), forward_attrs(allow, doc, cfg, from, error))]
struct VariantArgs {
    // TODO: use StatusCode instead
    status: u16,
}

#[derive(Debug, FromField)]
struct FieldArgs {
    ident: Option<syn::Ident>,
    ty: syn::Type,
}

#[derive(Debug, FromMeta)]
struct StructArgs {
    // TODO: use StatusCode instead
    status: Option<u16>,
}

// TODO: #[derive(Debug, FromMeta)] struct Context

pub fn view_error(input: &DeriveInput) -> Result<TokenStream> {
    let Args {
        ident,
        data,
        name,
        context,
        struct_error,
    } = Args::from_derive_input(input)?;

    let label = name.unwrap_or_else(|| ident.to_string());

    let match_shape_impl = match data {
        ast::Data::Enum(items) => todo!(),
        ast::Data::Struct(fields) => {
            let StructArgs {
                status: Some(status),
            } = struct_error
            else {
                return Err(
                    darling::Error::custom("missing struct-level `status` attribute")
                        .with_span(&ident),
                );
            };

            let context_values = if context {
                fields
                    .iter()
                    .enumerate()
                    .map(|(pos, FieldArgs { ident, .. })| {
                        if let Some(ident) = ident {
                            let key = ident.to_string();
                            quote::quote! { (#key.to_owned(), serde_json::to_value(self.#ident).expect("failed to serialize context value")) }
                        } else {
                            let key = format!("_{pos}");
                            let index = syn::Index::from(pos);
                            quote::quote! { (#key.to_owned(), serde_json::to_value(self.#index).expect("failed to serialize context value")) }
                        }
                    })
                    .collect()
            } else {
                vec![]
            };

            let response = Response::from_struct(context, status, fields);

            quote::quote! {
                fn status(&self) -> axum::http::StatusCode {
                    axum::http::StatusCode::from_u16(#status).unwrap()
                }

                fn context(&self) -> std::collections::HashMap<String, serde_json::Value> {
                    std::collections::HashMap::from([
                        #(#context_values),*
                    ])
                }

                fn responses() -> Vec<crate::views::error::OpenApiResponse> {
                    Vec::from([#response])
                }
            }
        }
    };

    Ok(quote::quote! {
        impl crate::views::error::ViewError for #ident {
            const LABEL: &'static str = #label;
            #match_shape_impl
        }

        impl utoipa::IntoResponses for #ident {
            fn responses() -> std::collections::BTreeMap<
                String,
                utoipa::openapi::RefOr<utoipa::openapi::response::Response>,
            > {
                <Self as crate::views::error::ViewError>::utoipa_responses().into()
            }
        }

        impl axum::response::IntoResponse for #ident {
            fn into_response(self) -> axum::response::Response {
                <Self as crate::views::error::ViewError>::into_response(self)
            }
        }
    })
}

struct Response {
    variant: Option<String>,
    message_template: Option<String>,
    status: u16,
    context: Vec<(String, syn::Type)>,
}

impl ToTokens for Response {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let Self {
            variant,
            message_template,
            status,
            context,
        } = self;

        let context = context.iter().map(|(key, ty)| {
            quote::quote! {
                crate::views::error::ContextEntry {
                    key: #key,
                    schema: <#ty as utoipa::PartialSchema>::schema()
                }
            }
        });

        let variant = variant
            .as_ref()
            .map(|v| quote::quote! { Some(#v) })
            .unwrap_or(quote::quote! { None });
        let message_template = message_template
            .as_ref()
            .map(|v| quote::quote! { Some(#v) })
            .unwrap_or(quote::quote! { None });

        tokens.extend(quote::quote! {
            crate::views::error::OpenApiResponse {
                variant: #variant,
                message_template: #message_template,
                status: axum::http::StatusCode::from_u16(#status).unwrap(),
                context: Vec::from([#(#context),*]),
            }
        });
    }
}

impl Response {
    fn from_struct(context: bool, status: u16, fields: darling::ast::Fields<FieldArgs>) -> Self {
        let context = if context {
            fields
                .into_iter()
                .enumerate()
                .map(|(pos, FieldArgs { ident, ty })| {
                    (
                        if let Some(ident) = ident {
                            ident.to_string()
                        } else {
                            format!("_{pos}")
                        },
                        ty,
                    )
                })
                .collect()
        } else {
            Vec::new()
        };
        Self {
            variant: None,
            message_template: None, // TODO
            status,
            context,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn struct_unit() {
        crate::assert_macro_expansion!(
            view_error,
            syn::parse_quote! {
                #[view_error(status = 404)]
                struct Unit;
            }
        );
    }

    #[test]
    fn struct_unit_with_context() {
        crate::assert_macro_expansion!(
            view_error,
            syn::parse_quote! {
                #[view_error(status = 404, context)]
                struct UnitWithContext;
            }
        );
    }

    #[test]
    fn struct_newtype() {
        crate::assert_macro_expansion!(
            view_error,
            syn::parse_quote! {
                #[view_error(status = 404)]
                struct NewType(String);
            }
        );
    }

    #[test]
    fn struct_tuple() {
        crate::assert_macro_expansion!(
            view_error,
            syn::parse_quote! {
                #[view_error(status = 404)]
                struct Tuple(String, u32);
            }
        );
    }

    #[test]
    fn struct_tuple_with_context() {
        crate::assert_macro_expansion!(
            view_error,
            syn::parse_quote! {
                #[view_error(status = 404, context)]
                struct TupleWithContext(String, u32);
            }
        );
    }

    #[test]
    fn struct_named() {
        crate::assert_macro_expansion!(
            view_error,
            syn::parse_quote! {
                #[view_error(status = 404)]
                struct Named {
                    field: String,
                }
            }
        );
    }

    #[test]
    fn struct_named_with_context() {
        crate::assert_macro_expansion!(
            view_error,
            syn::parse_quote! {
                #[view_error(status = 404, context)]
                struct NamedWithContext {
                    cause: String,
                    fix: String,
                    incident_id: u64,
                }
            }
        );
    }
}
