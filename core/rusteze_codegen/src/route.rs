use proc_macro::TokenStream;
use quote::{format_ident, quote};
use syn::{parse_macro_input, FnArg, ItemFn, LitStr, Pat};

pub fn generate_route_attribut(
    method: &str,
    metadata: TokenStream,
    input: TokenStream,
) -> TokenStream {
    let input_fn = parse_macro_input!(input as ItemFn);
    let path_lit = parse_macro_input!(metadata as LitStr);

    let path_str = path_lit.value();

    let url_params: Vec<&str> = path_str
        .split('/')
        .filter_map(|segment| {
            segment
                .strip_prefix(':')
                .or_else(|| segment.strip_prefix('*'))
        })
        .collect();

    let vis = &input_fn.vis;
    let sig = &input_fn.sig;
    let original_name = &sig.ident;

    let wrapper_name = format_ident!("__route_wrapper_{}", original_name);
    let static_name = format_ident!(
        "STATIC_ROUTE_{}_{}",
        method,
        original_name.to_string().to_uppercase()
    );

    let mut inputs_iter = sig.inputs.iter();

    // 1er argument : la requête
    match inputs_iter.next() {
        Some(FnArg::Typed(_)) => {}
        _ => {
            return syn::Error::new_spanned(
                sig,
                "Le premier argument du handler doit être la requête (ex: request: &mut Request)",
            )
                .to_compile_error()
                .into();
        }
    }

    let mut extractions = Vec::new();
    let mut arg_names = Vec::new();

    for arg in inputs_iter {
        let (arg_ident, arg_type) = match arg {
            FnArg::Typed(pat_type) => match &*pat_type.pat {
                Pat::Ident(pat_ident) => (&pat_ident.ident, &pat_type.ty),
                other => {
                    return syn::Error::new_spanned(
                        other,
                        "Le paramètre de route doit être un nom simple (ex: name: u32)",
                    )
                        .to_compile_error()
                        .into();
                }
            },
            FnArg::Receiver(recv) => {
                return syn::Error::new_spanned(
                    recv,
                    "Un handler de route ne peut pas prendre `self` en argument",
                )
                    .to_compile_error()
                    .into();
            }
        };

        let arg_str = arg_ident.to_string();

        if !url_params.contains(&arg_str.as_str()) {
            return syn::Error::new_spanned(
                arg_ident,
                format!(
                    "Le paramètre '{}' n'existe pas dans la route '{}'",
                    arg_str, path_str
                ),
            )
                .to_compile_error()
                .into();
        }

        arg_names.push(arg_ident);

        extractions.push(quote! {
            let #arg_ident: #arg_type = match rusteze::UriParams::get(&path_params, #arg_str) {
                Some(val) => match <#arg_type as rusteze::FromParam>::from_param(val) {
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

    let generate = quote! {
        #input_fn

        const _: () = {
            const PATTERN: rusteze::Segments<'static, rusteze::Path> =
                rusteze::Segments::<rusteze::Path>::new(#path_lit);

            fn #wrapper_name(request: &mut rusteze::Request) -> rusteze::Response {
                let path_params = rusteze::PathParams::build(&PATTERN, request.path());
                #( #extractions )*
                rusteze::IntoResponse::into_response(
                    #original_name(request, #( #arg_names ),*)
                )
            }

            #[rusteze::linkme::distributed_slice(rusteze::PLUGGED_ROUTES)]
            static #static_name: rusteze::RawRoute = rusteze::RawRoute {
                method: rusteze::Method::from_str_macro(#method),
                path: &PATTERN,
                handler: #wrapper_name,
            };
        };
    };

    TokenStream::from(generate)
}