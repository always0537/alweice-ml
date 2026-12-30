#[cfg(test)]
mod tests;

use crate::{cargo, layers, licenses, modes, texts};

pub struct Step<'a> {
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

pub fn steps() -> Vec<Step<'static>> {
    vec![
        Step::new("fmt", || run_cargo(&["fmt", "--all", "--", "--check"])),
        Step::new("clippy", || {
            run_cargo(&[
                "clippy",
                "--workspace",
                "--all-targets",
                "--",
                "-D",
                "warnings",
            ])
        }),
        Step::new("check-layers", layers::check),
        Step::new("check-licenses", licenses::check),
        Step::new("check-modes", modes::check),
        Step::new("check-texts", texts::check),
        Step::new("nextest", || run_cargo(&["nextest", "run", "--workspace"])),
    ]
}

pub fn run(steps: &[Step]) -> Result<(), String> {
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
