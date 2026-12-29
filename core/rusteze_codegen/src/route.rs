use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use quote::{format_ident, quote};
use syn::{
    parse_macro_input, FnArg, ItemFn, LitStr, Pat, Type,
    TypeReference, Lifetime
};

pub fn generate_route_attribut(
    method: &str,
    metadata: TokenStream,
    input: TokenStream,
) -> TokenStream {
    let input_fn = parse_macro_input!(input as ItemFn);
    let path_lit = parse_macro_input!(metadata as LitStr);

    match expand_route(method, &path_lit, &input_fn) {
        Ok(tokens) => tokens.into(),
        Err(err) => err.to_compile_error().into(),
    }
}

fn expand_route(method: &str, path_lit: &LitStr, input_fn: &ItemFn) -> syn::Result<TokenStream2> {
    let path_str = path_lit.value();
    let url_params = extract_url_params(&path_str);
    let sig = &input_fn.sig;
    let original_name = &sig.ident;

    let mode = HandlerMode::detect(sig)?;

    let (arg_names, extractions) = build_param_extractions(sig, mode.offset(), &url_params, &path_str)?;
    let wrapper_body = mode.build_wrapper_body(original_name, &arg_names, &extractions);

    let wrapper_name = format_ident!("__route_wrapper_{}", original_name);
    let static_name = format_ident!(
        "STATIC_ROUTE_{}_{}",
        method,
        original_name.to_string().to_uppercase()
    );

    Ok(quote! {
        #input_fn

        const _: () = {
            const PATTERN: rusteze::Segments<'static, rusteze::Path> =
                rusteze::Segments::<rusteze::Path>::new(#path_lit);

            fn #wrapper_name(request: &mut rusteze::Request) -> rusteze::Response {
                #wrapper_body
            }

            #[rusteze::linkme::distributed_slice(rusteze::PLUGGED_ROUTES)]
            static #static_name: rusteze::RawRoute = rusteze::RawRoute {
                method: rusteze::Method::from_str_macro(#method),
                path: &PATTERN,
                handler: #wrapper_name,
            };
        };
    })
}

fn extract_url_params(path: &str) -> Vec<&str> {
    path.split('/')
        .filter_map(|seg| seg.strip_prefix(':').or_else(|| seg.strip_prefix('*')))
        .collect()
}

fn elide_lifetimes(ty: &Type) -> Type {
    let mut ty = ty.clone();
    if let Type::Reference(ref mut type_ref) = ty {
        if let Some(ref mut lt) = type_ref.lifetime {
            if lt.ident != "static" {
                *lt = Lifetime::new("'_", lt.span());
            }
        }
        *type_ref.elem = elide_lifetimes(&type_ref.elem);
    }
    ty
}

fn build_param_extractions<'a>(
    sig: &'a syn::Signature,
    skip: usize,
    url_params: &[&str],
    path_str: &str,
) -> syn::Result<(Vec<&'a syn::Ident>, Vec<TokenStream2>)> {
    // List of args to push into the call of the user handler
    let mut arg_names = Vec::new();
    // Generated code that assigns each value extracted from 'PathParams' to a variable, then converts it using 'FromParam'
    let mut extractions = Vec::new();

    for arg in sig.inputs.iter().skip(skip) {
        let (arg_ident, arg_type) = match arg {
            FnArg::Typed(pat_type) => match &*pat_type.pat {
                Pat::Ident(pat_ident) => (&pat_ident.ident, &pat_type.ty),
                other => {
                    return Err(syn::Error::new_spanned(
                        other,
                        "Le paramètre de route doit être un nom simple (ex: name: u32)",
                    ));
                }
            },
            FnArg::Receiver(recv) => {
                return Err(syn::Error::new_spanned(
                    recv,
                    "Un handler de route ne peut pas prendre `self` en argument",
                ));
            }
        };

        // Verify that function params well exist in the 'pattern'
        let arg_str = arg_ident.to_string();
        if !url_params.contains(&arg_str.as_str()) {
            return Err(syn::Error::new_spanned(
                arg_ident,
                format!("Le paramètre '{}' n'existe pas dans la route '{}'", arg_str, path_str),
            ));
        }

        let elided_type = elide_lifetimes(arg_type);
        
        arg_names.push(arg_ident);
        extractions.push(quote! {
            let #arg_ident: #elided_type = match rusteze::UriParams::get(&path_params, #arg_str) {
                Some(val) => match <#elided_type as rusteze::FromParam>::from_param(val) {
                    Ok(parsed) => parsed,
                    Err(e) => return rusteze::respond_error!(
                        rusteze::StatusCode::BadRequest,
                        msg: format!("Invalid type for parameter '{}': {}", #arg_str, e)
                    ),
                },
                None => return rusteze::respond_error!(
                    rusteze::StatusCode::NotImplemented,
                    msg: format!("Missing parameter '{}' in the URL definition", #arg_str)
                ),
            };
        });
    }

    Ok((arg_names, extractions))
}

enum HandlerMode {
    MutRequest,      // fn(req: &mut Request, ...)
    RefRequest,      // fn(req: &Request, ...)
    PartsAndBody,    // fn(parts: &RequestParts, body: &mut RequestBody, ...)
}

impl HandlerMode {
    fn is_ref_to(ty: &Type, expected_name: &str, expect_mut: bool) -> bool {
        if let Type::Reference(TypeReference { mutability, elem, .. }) = ty {
            if mutability.is_some() != expect_mut {
                return false;
            }
            if let Type::Path(tp) = &**elem {
                return tp.path.segments.last().is_some_and(|s| s.ident == expected_name);
            }
        }
        false
    }

    pub fn detect(sig: &syn::Signature) -> syn::Result<Self> {
        let mut iter = sig.inputs.iter().filter_map(|arg| match arg {
            FnArg::Typed(pt) => Some(pt),
            FnArg::Receiver(_) => None,
        });

        let Some(first) = iter.next() else {
            return Err(syn::Error::new_spanned(
                sig,
                "Le handler doit prendre au moins un argument (Request ou RequestParts)",
            ));
        };

        if Self::is_ref_to(&first.ty, "Request", true) {
            return Ok(Self::MutRequest);
        }
        if Self::is_ref_to(&first.ty, "Request", false) {
            return Ok(Self::RefRequest);
        }
        if Self::is_ref_to(&first.ty, "RequestParts", false) {
            if let Some(second) = iter.next() {
                if Self::is_ref_to(&second.ty, "RequestBody", true) {
                    return Ok(Self::PartsAndBody);
                }
            }
        }

        Err(syn::Error::new_spanned(
            sig,
            "Signature invalide. Attendu : (&mut Request, ...), (&Request, ...), ou (&RequestParts, &mut RequestBody, ...)",
        ))
    }

    pub fn offset(&self) -> usize {
        match self {
            HandlerMode::PartsAndBody => 2,
            _ => 1
        }
    }

    fn build_wrapper_body(
        self,
        original_name: &syn::Ident,
        arg_names: &[&syn::Ident],
        extractions: &[TokenStream2],
    ) -> TokenStream2 {
        match self {
            HandlerMode::MutRequest => quote! {
            let path_params = rusteze::PathParams::build(&PATTERN, request.path());
            #( #extractions )*
            rusteze::IntoResponse::into_response(
                #original_name(request, #( #arg_names ),*)
            )
        },
            HandlerMode::RefRequest => quote! {
            let req_ref: &rusteze::Request = &*request;
            let path_params = rusteze::PathParams::build(&PATTERN, req_ref.path());
            #( #extractions )*
            rusteze::IntoResponse::into_response(
                #original_name(req_ref, #( #arg_names ),*)
            )
        },
            HandlerMode::PartsAndBody => quote! {
            let (parts, body) = request.split_mut();
            let path_params = rusteze::PathParams::build(&PATTERN, parts.path());
            #( #extractions )*
            rusteze::IntoResponse::into_response(
                #original_name(parts, body, #( #arg_names ),*)
            )
        },
        }
    }
}