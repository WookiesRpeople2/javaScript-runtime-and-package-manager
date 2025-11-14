pub mod console;
pub mod filesystem;
pub mod fetch;
pub mod process;
pub mod https;
pub mod dns;
pub mod child_prcesses;
pub mod os;
pub mod path;
pub mod url;
pub mod stream;
pub mod util;
pub mod globals;

#[macro_export]
macro_rules! ext {
    (
        $name:ident,
        ops = [$($op:ident),* $(,)?],
        esm_entry_point = $entry:expr,
        esm_source = $source:expr
    ) => {
        extension!(
            $name,
            ops = [$($op),*],
            esm_entry_point = $entry,
            esm = [$entry = {
                source = $source
            }],
        );
    };
}

