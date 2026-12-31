#[cfg(test)]
mod tests;

use crate::select::Selection;
use crate::{cargo, layers, licenses, modes, texts};

struct Step<'a> {
    name: &'static str,
    run: Box<dyn Fn() -> Result<(), String> + 'a>,
}

impl<'a> Step<'a> {
    fn new(name: &'static str, run: impl Fn() -> Result<(), String> + 'a) -> Self {
        Self {
            name,
            run: Box::new(run),
        }
    }
}

pub fn check(selection: &Selection) -> Result<(), String> {
    println!("{}", selection.describe());
    run(&steps(selection))
}

fn steps(selection: &Selection) -> Vec<Step<'_>> {
    vec![
        Step::new("fmt", || run_cargo(&["fmt", "--all", "--", "--check"])),
        Step::new("clippy", || {
            let mut args = vec!["clippy", "--all-targets"];
            args.extend(selection.cargo_args());
            args.extend(["--", "-D", "warnings"]);
            run_cargo(&args)
        }),
        Step::new("check-layers", layers::check),
        Step::new("check-licenses", licenses::check),
        Step::new("check-modes", modes::check),
        Step::new("check-texts", texts::check),
        Step::new("nextest", || {
            let mut args = vec!["nextest", "run"];
            args.extend(selection.cargo_args());
            run_cargo(&args)
        }),
    ]
}

fn run(steps: &[Step]) -> Result<(), String> {
    for step in steps {
        println!("==> {}", step.name);
        (step.run)().map_err(|error| format!("{} failed: {error}", step.name))?;
    }
    Ok(())
}

fn run_cargo(args: &[&str]) -> Result<(), String> {
    let status = cargo()?
        .args(args)
        .status()
        .map_err(|error| format!("cannot start cargo: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("cargo {} ended with {status}", args.join(" ")))
    }
}
