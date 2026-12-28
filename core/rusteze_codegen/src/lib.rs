mod route;
mod catch;

use proc_macro::TokenStream;
use quote::quote;
use syn::{parse_macro_input, ItemFn};
use route::generate_route_attribut;
use crate::catch::generate_catch_attribut;

macro_rules! creer_attribut_route {
    ($($nom:ident, $methode_str:expr);* $(;)?) => {
        $(
            #[proc_macro_attribute]
            pub fn $nom(metadata: TokenStream, input: TokenStream) -> TokenStream {
                generate_route_attribut($methode_str, metadata, input)
            }
        )*
    };
}

creer_attribut_route!(
    get, "GET";
    post, "POST";
    put, "PUT";
    delete, "DELETE";
);

#[proc_macro_attribute]
pub fn catch(metadata: TokenStream, input: TokenStream) -> TokenStream {
    generate_catch_attribut(metadata, input)
}