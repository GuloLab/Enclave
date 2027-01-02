#![windows_subsystem = "windows"]

mod dnd_test;
mod poc1_ui;
mod poc4_settings;
mod shell_ops;

use std::fs;
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() >= 4 && args[1] == "--watchdog" {
        let pid: u32 = args[2].parse().unwrap_or(0);
        shell_ops::run_watchdog(pid, &args[3]);
        return;
    }
    if args.len() >= 3 && args[1] == "--shell-host" {
        let parent: u32 = args[2].parse().unwrap_or(0);
        shell_ops::run_shell_host(parent);
        return;
    }
    if args.len() >= 3 && args[1] == "--poc1" {
        poc1_ui::run_poc1(&args[2]);
        return;
    }
    if args.len() >= 3 && args[1] == "--poc2" {
        let out = PathBuf::from(&args[2]);
        let res = shell_ops::run_poc2(&out);
        let _ = fs::write(&out, res);
        return;
    }
    if args.len() >= 3 && args[1] == "--poc2-menu" {
        let out = PathBuf::from(&args[2]);
        let target = args.get(3).map(String::as_str).unwrap_or("");
        let res = shell_ops::run_poc2_menu(target);
        let _ = fs::write(&out, res);
        return;
    }
    if args.len() >= 3 && args[1] == "--poc3" {
        let out = PathBuf::from(&args[2]);
        let res = dnd_test::run_poc3();
        let _ = fs::write(&out, res);
        return;
    }
    if args.len() >= 2 && args[1] == "--poc4" {
        poc4_settings::run_poc4();
    }
}
