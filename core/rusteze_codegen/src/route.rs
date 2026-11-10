use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use syn::{parse_macro_input, FnArg, ItemFn, Pat};

pub fn generate_route_attribut(method: &str, metadata: TokenStream, input: TokenStream) -> TokenStream {
    let input_fn = parse_macro_input!(input as ItemFn);

    // On parse le chemin proprement (ex: "/home/:name/index")
    let path_lit = metadata.to_string();

    let vis = &input_fn.vis;
    let sig = &input_fn.sig;
    let original_name = &sig.ident;
    let return_type = &sig.output;

    // Nom unique pour la fonction wrapper générée
    let wrapper_name = quote::format_ident!("__route_wrapper_{}", original_name);
    let static_name = quote::format_ident!("STATIC_ROUTE_{}_{}", method, original_name.to_string().to_uppercase());

    let mut inputs_iter = sig.inputs.iter();

    // Le premier argument (ex: req: Request)
    let first_arg = inputs_iter.next();
    let req_ident = match first_arg {
        Some(FnArg::Typed(pat_type)) => &pat_type.pat,
        _ => panic!("Le premier argument du handler doit être la requête (ex: req: Request)"),
    };

    let mut extractions = Vec::new();
    let mut arg_names = Vec::new();

    // 2. On boucle sur tous les arguments SUPPLÉMENTAIRES (ex: name: String)
    for arg in inputs_iter {
        if let FnArg::Typed(pat_type) = arg {
            if let Pat::Ident(pat_ident) = &*pat_type.pat {
                let arg_ident = &pat_ident.ident;
                let arg_str = arg_ident.to_string();
                let arg_type = &pat_type.ty;

                arg_names.push(arg_ident);

                // Extraction et conversion depuis le Vec<(String, String)> passé par le routeur
                extractions.push(quote! {
                    let #arg_ident: #arg_type = match params.iter().find(|(k, _)| k == &#arg_str) {
                        Some((_, val)) => match #arg_type::from_param(val) {
                            Ok(parsed) => parsed,
                            Err(e) => return Response::html(StatusCode::BadRequest, format!("Invalid type for parameter '{}': {}", #arg_str, e)),
                        },
                        None => return Response::html(StatusCode::NotImplemented, format!("Missing parameter '{}' in the URL definition", #arg_str)),
                    };
                });
            }
        }
    }

    // 4. On génère le code final : la fonction d'origine + le wrapper + la static linkme
    let generate = quote! {
        // 1. On conserve la fonction originale intacte
        #input_fn

        // 2. On génère la fonction wrapper de type `fn(Request, Vec<(String, String)>) -> Response`
        #vis fn #wrapper_name(#first_arg, params: Vec<(String, String)>) #return_type {
            // Injection et conversion des variables extraites du chemin
            #( #extractions )*

            // Appel de la fonction originale avec ses arguments d'origine
            #original_name(#req_ident, #( #arg_names ),*)
        }

        // 3. On enregistre le wrapper dans le slice global (qui correspond au type attendu par le routeur)
        #[rusteze::linkme::distributed_slice(rusteze::PLUGGED_ROUTES)]
        static #static_name: rusteze::RawRoute = rusteze::RawRoute {
            method: #method,
            path: #path_lit,
            handler: #wrapper_name,
        };
    };

    TokenStream::from(generate)
}

/*pub fn generate_route_attribut(method: &str, metadata: TokenStream, input: TokenStream) -> TokenStream {
    let input_fn = parse_macro_input!(input as ItemFn);

    // On parse le chemin proprement (ex: "/users/:id")
    let path_lit = metadata.to_string();

    let vis = &input_fn.vis;
    let sig = &input_fn.sig;
    let instructions = &input_fn.block.stmts;
    let original_name = &sig.ident;

    // 1. On sépare le premier argument (Request) des arguments suivants
    let mut inputs_iter = sig.inputs.iter();

    // Le premier argument (req: Request) est conservé
    let first_arg = inputs_iter.next();

    let mut extractions = Vec::new();

    // 2. On boucle sur tous les arguments SUPPLÉMENTAIRES (à partir du 2ème)
    for arg in inputs_iter {
        if let FnArg::Typed(pat_type) = arg {
            if let Pat::Ident(pat_ident) = &*pat_type.pat {
                let arg_ident = &pat_ident.ident;
                let arg_str = arg_ident.to_string();
                let arg_type = &pat_type.ty;

                extractions.push(quote! {
                    let #arg_ident: #arg_type = match req.params.get(#arg_str) {
                        Some(val) => match #arg_type::from_param(val) {
                            Ok(parsed) => parsed,
                            Err(e) => return Response::html(StatusCode::BadRequest, format!("Invalid type for parameter '{}': {}", #arg_str, e)),
                        },
                        None => return Response::html(StatusCode::NotImplemented, format!("Missing parameter '{}' in the URL definition", #arg_str)),
                    };
                });
            }
        }
    }

    // 3. On reconstruit les arguments de la fonction : ELLE NE GARDE QUE LE 1ER ARGUMENT (req)
    let new_inputs = if let Some(req_arg) = first_arg {
        quote! { #req_arg }
    } else {
        quote! {}
    };

    let return_type = &sig.output; // Conserve le -> Response
    let static_name = quote::format_ident!("STATIC_ROUTE_{}_{}", method, original_name.to_string().to_uppercase());

    // 4. On génère le code final
    let generate = quote! {
        // La nouvelle fonction ne prend désormais plus que `req: Request`
        #vis fn #original_name(#new_inputs, todo: Vec<(String, String)>) #return_type {
            // Injection des variables extraites (ex: let id: String = ...)
            #( #extractions )*

            // Exécution du corps de la fonction originale
            #( #instructions )*
        }

        #[rusteze::linkme::distributed_slice(rusteze::PLUGGED_ROUTES)]
        static #static_name: rusteze::RawRoute = rusteze::RawRoute {
            method: #method,
            path: #path_lit,
            handler: #original_name,
        };
    };

    TokenStream::from(generate)
}*/