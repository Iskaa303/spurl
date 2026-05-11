use proc_macro::TokenStream;
use quote::quote;
use syn::{parse_macro_input, ItemFn};

#[proc_macro_attribute]
pub fn main(_attr: TokenStream, item: TokenStream) -> TokenStream {
    let input_fn = parse_macro_input!(item as ItemFn);
    let fn_name = &input_fn.sig.ident;
    let fn_body = &input_fn.block;
    let vis = &input_fn.vis;

    let expanded = quote! {
        #[cfg(not(target_arch = "wasm32"))]
        #vis fn #fn_name() -> spurl::Result<()> {
            #fn_body
        }

        #[cfg(target_arch = "wasm32")]
        #vis fn main() {
            (|| -> spurl::Result<()> { #fn_body })().unwrap();
        }
    };

    TokenStream::from(expanded)
}
