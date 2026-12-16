// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use proc_macro::TokenStream;

mod error_macro;
mod test_macro;
mod uuid_v4_macro;

/// Derives `Debug` and `From` for an error type. `Display` uses the debug format by default.
/// Pass a string literal to use a fixed message for `Display` while keeping the derived `Debug`.
///
/// The consuming crate must enable the `from` feature of `derive_more`.
/// Use `#[from(skip)]` on a variant with a custom conversion.
#[proc_macro_attribute]
pub fn error(attr: TokenStream, item: TokenStream) -> TokenStream {
    error_macro::expand(attr, item)
}

#[proc_macro_derive(UuidV4)]
pub fn derive_uuid_v4(input: TokenStream) -> TokenStream {
    uuid_v4_macro::derive(input)
}

#[proc_macro_attribute]
pub fn test(attr: TokenStream, item: TokenStream) -> TokenStream {
    test_macro::expand(attr, item)
}
