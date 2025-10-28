use anyhow::{Context as AnyhowContext, Result};
use rquickjs::{Context, Runtime};
use typescript::transpile::transpile_ts;

pub mod typescript;

pub struct JsRuntime {
    runtime: Runtime,
}

impl JsRuntime {
    pub fn new() -> Result<Self> {
        let runtime = Runtime::new().context("create QuickJS runtime")?;
        Ok(Self { runtime })
    }

    pub fn eval(&self, source: &str) -> Result<()> {
        let context = Context::full(&self.runtime).context("create JS context")?;
        context.with(|ctx| {
            ctx.eval::<(), _>(source.as_bytes()).context("evaluate JS")?;
            Ok(())
        })
    }

    pub fn eval_bytes(&self, bytes: &[u8]) -> Result<()> {
        let context = Context::full(&self.runtime).context("create JS context")?;
        context.with(|ctx| {
            ctx.eval::<(), _>(bytes).context("evaluate JS")?;
            Ok(())
        })
    }

    pub fn eval_ts(&self, source: &str, filename: &str) -> Result<()> {
        let transpiled = transpile_ts(source, filename)?;
        self.eval(&transpiled)
    }

    pub fn with_context<F, R>(&self, f: F) -> Result<R>
    where
        F: FnOnce(&Context) -> Result<R>,
    {
        let context = Context::full(&self.runtime).context("create JS context")?;
        f(&context)
    }
}