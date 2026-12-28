use proc_macro::TokenStream;
use quote::{format_ident, quote};
use syn::{parse_macro_input, ItemFn};

pub fn generate_catch_attribut(metadata: TokenStream, input: TokenStream) -> TokenStream {
    let input_fn = parse_macro_input!(input as ItemFn);
    let status_lit = parse_macro_input!(metadata as syn::LitInt);

    let status_code: u16 = match status_lit.base10_parse() {
        Ok(code) => code,
        Err(e) => return e.to_compile_error().into(),
    };

    let original_name = &input_fn.sig.ident;
    let static_name = format_ident!(
        "STATIC_CATCHER_{}_{}",
        status_code,
        original_name.to_string().to_uppercase()
    );

    let generate = quote! {
        #input_fn

        const _: () = {
            #[rusteze::linkme::distributed_slice(rusteze::PLUGGED_CATCHERS)]
            static #static_name: rusteze::Catcher = rusteze::Catcher {
                status: match rusteze::StatusCode::from_u16(#status_code) {
                    Some(s) => s,
                    None => panic!("Code de statut HTTP invalide dans #[catch(...)]"),
                },
                handler: #original_name,
            };
        };
    };

    TokenStream::from(generate)
}