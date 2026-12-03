// SPDX-License-Identifier: GPL-3.0-or-later
//! sigmaos-mkinitcpio-archiso CLI — inspect and plan archiso initramfs
//! hook installs.

use std::path::PathBuf;
use std::process::ExitCode;

use mkinitcpio_archiso::{
    hook::{self, KNOWN_HOOKS},
    install::{plan_installs, InstallContext},
    parse_mkinitcpio_conf,
};

fn usage() -> ! {
    eprintln!("usage: sigmaos-mkinitcpio-archiso <command> [args]");
    eprintln!("commands:");
    eprintln!("  hooks                          list built-in hooks");
    eprintln!("  resolve <hook>...              resolve hook order with dependencies");
    eprintln!("  plan [--conf <file>] [--pxe] [--bootmode bios|uefi|both]");
    eprintln!("  conf <file>                    parse and print mkinitcpio.conf");
    std::process::exit(2);
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first().map(|s| s.as_str()) else {
        usage();
    };
    let rest = &args[1..];

    match cmd {
        "hooks" => {
            for name in KNOWN_HOOKS {
                match hook::hook(name) {
                    Some(h) => {
                        let kind = match h.kind {
                            hook::HookKind::Runtime => "runtime",
                            hook::HookKind::Install => "install",
                        };
                        println!("{:<24} {:<8} {}", h.name, kind, h.description);
                    }
                    None => println!("{:<24} {:<8} (passthrough)", name, "-"),
                }
            }
            ExitCode::SUCCESS
        }
        "resolve" => {
            if rest.is_empty() {
                usage();
            }
            match hook::resolve_order(rest) {
                Ok(order) => {
                    for h in order {
                        println!("{h}");
                    }
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("resolve: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        "plan" => {
            let mut ctx = InstallContext::default();
            let mut i = 0;
            while i < rest.len() {
                match rest[i].as_str() {
                    "--conf" => {
                        i += 1;
                        let Some(v) = rest.get(i) else { usage() };
                        ctx.conf_path = Some(PathBuf::from(v));
                    }
                    "--pxe" => ctx.pxe_enabled = true,
                    "--bootmode" => {
                        i += 1;
                        let Some(v) = rest.get(i) else { usage() };
                        ctx.boot_mode = v.clone();
                    }
                    other => {
                        eprintln!("plan: unknown arg {other}");
                        usage();
                    }
                }
                i += 1;
            }
            match plan_installs(&ctx) {
                Ok(plan) => {
                    println!("install plan ({} steps)", plan.steps.len());
                    for step in &plan.steps {
                        println!("  {}", step.hook);
                        for m in &step.modules {
                            println!("    module: {m}");
                        }
                        for b in &step.binaries {
                            println!("    binary: {b}");
                        }
                    }
                    if !plan.all_modules.is_empty() {
                        println!("all modules: {}", plan.all_modules.join(" "));
                    }
                    for w in &plan.warnings {
                        eprintln!("warning: {w}");
                    }
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("plan: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        "conf" => {
            if rest.len() != 1 {
                usage();
            }
            let text = match std::fs::read_to_string(&rest[0]) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("cannot read {}: {e}", rest[0]);
                    return ExitCode::FAILURE;
                }
            };
            match parse_mkinitcpio_conf(&text) {
                Ok(c) => {
                    println!("HOOKS={}", c.hooks.join(" "));
                    println!("MODULES={}", c.modules.join(" "));
                    println!("BINARIES={}", c.binaries.join(" "));
                    println!("FILES={}", c.files.join(" "));
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("conf: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        _ => usage(),
    }
}
