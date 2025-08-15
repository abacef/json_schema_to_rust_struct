use proc_macro::TokenStream;
use std::fs;
use std::path::PathBuf;

mod schema_builder;
use schema_builder::schema_to_struct;

/// Generates API models from the given input file relative to the current directory.
///
/// # Panics
///
/// This function will panic if the `CARGO_MANIFEST_DIR` environment variable is not set.
#[proc_macro]
pub fn generate_api_models(input: TokenStream) -> TokenStream {
    let input_str = &input.to_string();
    let trimmed = input_str.trim_matches('"');

    // Get the caller crate root directory from env var
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let mut path = PathBuf::from(manifest_dir);
    path.push(trimmed);

    let contents = fs::read_to_string(&path).unwrap_or_else(|_| panic!("Failed to read file: {path:?}"));

    let schema_path_lit = syn::parse_macro_input!(input as syn::LitStr);
    match schema_to_struct(&contents) {
        Err(e) => syn::Error::new(schema_path_lit.span(), e)
            .into_compile_error()
            .into(),
        Ok(x) => x.into(),
    }
}
