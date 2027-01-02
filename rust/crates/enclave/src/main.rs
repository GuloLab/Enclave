#![windows_subsystem = "windows"]

use enclave_shell::{MenuHost, Watchdog};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() >= 3 && args[1] == "--shell-host" {
        let parent: u32 = args[2].parse().unwrap_or(0);
        std::process::exit(MenuHost::run(parent));
    }
    if args.len() >= 4 && args[1] == "--watchdog" {
        let pid: u32 = args[2].parse().unwrap_or(0);
        std::process::exit(Watchdog::run(pid, &args[3]));
    }
    std::process::exit(enclave_ui::run_app(&args[1..]));
}
