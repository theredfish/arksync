// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use proc_macro::TokenStream;
use quote::quote;
use syn::{parse_macro_input, parse_quote, DeriveInput, LitStr};

pub fn expand(attr: TokenStream, item: TokenStream) -> TokenStream {
    let message = parse_macro_input!(attr as Option<LitStr>);
    let item = parse_macro_input!(item as DeriveInput);
    let name = &item.ident;
    let mut generics = item.generics.clone();
    generics
        .make_where_clause()
        .predicates
        .push(parse_quote!(Self: ::core::fmt::Debug));
    let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();
    let display = match message {
        Some(message) => quote!(formatter.write_str(#message)),
        None => quote!(::core::fmt::Debug::fmt(self, formatter)),
    };

    quote! {
        #[derive(::core::fmt::Debug, ::derive_more::From)]
        #item

        impl #impl_generics ::core::fmt::Display for #name #ty_generics #where_clause {
            fn fmt(&self, formatter: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                #display
            }
        }

        impl #impl_generics ::core::error::Error for #name #ty_generics #where_clause {}
    }
    .into()
}
