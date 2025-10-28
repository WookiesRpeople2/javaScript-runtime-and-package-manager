pub mod console;
pub mod filesystem;
pub mod fetch;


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

