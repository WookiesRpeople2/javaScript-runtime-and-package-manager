use anyhow::Result;
use rquickjs::{Context, Function, Object};

pub fn add(left: u64, right: u64) -> u64 {
    left + right
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_works() {
        let result = add(2, 2);
        assert_eq!(result, 4);
    }
}

pub fn install_std(ctx: &Context) -> Result<()> {
    ctx.with(|ctx| {
        let global = ctx.globals();

        // console object
        let console: Object = Object::new(ctx.clone())?;
        let log = Function::new(ctx.clone(), |msg: String| {
            println!("{}", msg);
        })?;
        console.set("log", log)?;
        global.set("console", console)?;

        // setTimeout placeholder (schedules immediate call)
        let set_timeout = Function::new(ctx.clone(), |f: rquickjs::Function, _ms: i32| {
            let _ = f.call::<(), ()>(());
        })?;
        global.set("setTimeout", set_timeout)?;

        Ok(())
    })
}
