use anyhow::Result;
use oxc_allocator::Allocator;
use oxc_codegen::Codegen;
use oxc_parser::Parser;
use oxc_span::SourceType;

pub fn transpile_ts(source: &str, filename: &str) -> Result<String> {
    let allocator = Allocator::default();
    
    let source_type = SourceType::from_path(filename).unwrap_or_default();
    
    let ret = Parser::new(&allocator, source, source_type).parse();
    
    if !ret.errors.is_empty() {
        anyhow::bail!("Parse errors: {:?}", ret.errors);
    }
    
    let code = Codegen::new().build(&ret.program).code;
    
    Ok(code)
}