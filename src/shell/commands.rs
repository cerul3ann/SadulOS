//! Command metadata shared by the help list and topic lookup.
use super::{Line, LINE_CAPACITY};

pub(super) struct Command {
    pub name: &'static str,
    pub syntax: &'static str,
    pub description: &'static str,
}

const fn command(name: &'static str, syntax: &'static str, description: &'static str) -> Command {
    Command { name, syntax, description }
}

pub(super) const GROUPS: &[&[Command]] = &[
    &[
        command("help", "help [name]", "List commands or show help for one command."),
        command("echo", "echo [text]", "Print text, preserving inner spaces."),
        command("clear", "clear", "Clear the terminal screen, keeping history."),
        command("about", "about", "Show the project and its educational base."),
        command("ticks", "ticks", "Show the timer interrupt count since boot."),
        command("mem", "mem", "Show usable memory at boot."),
        command("history", "history", "List up to eight submitted commands."),
    ],
    &[
        command("ver", "ver", "Show the OS name, package version and build architecture."),
        command("uptime", "uptime", "Show elapsed kernel time as HH:MM:SS."),
        command("cpu", "cpu", "Show the CPU vendor, model and feature flags."),
        command("sysinfo", "sysinfo", "Show version, CPU, uptime and usable memory at boot."),
        command("date", "date", "Show the guest RTC date (YYYY-MM-DD, years 2000-2099)."),
        command("time", "time", "Show the guest RTC time (HH:MM:SS)."),
        command("ps", "ps", "List live tasks and executor poll counts."),
    ],
    &[
        command("calc", "calc EXPR", "Evaluate a two-operand expression (up to 24 characters)."),
        command("menu", "menu", "Return to the desktop menu."),
        command("color", "color [BGFG]", "Set a terminal palette or restore the original colors."),
        command("neofetch", "neofetch", "Show the system summary and display mode."),
    ],
    &[
        command("reboot", "reboot", "Restart the guest (qemu-power profile only)."),
        command("shutdown", "shutdown", "Shut down the guest (qemu-power profile only)."),
    ],
    &[
        command("dir", "dir", "List RAM file names and sizes, then show totals."),
        command("touch", "touch NAME", "Create a new, empty RAM file."),
        command("write", "write NAME [TEXT]", "Replace the contents of an existing RAM file."),
        command("type", "type NAME", "Display the text in an existing RAM file."),
        command("del", "del NAME", "Delete one RAM file."),
        command("rename", "rename OLD NEW", "Rename one RAM file without replacing another."),
        command("copy", "copy SRC DST", "Copy a RAM file to a new, independent file."),
        command("edit", "edit NAME", "Open a RAM file in the text editor."),
    ],
];

pub(super) fn all() -> impl Iterator<Item = &'static Command> {
    GROUPS.iter().flat_map(|group| group.iter())
}

pub(super) fn help(topic: &str, mut emit: impl FnMut(&str)) -> Result<(), &'static str> {
    if topic.is_empty() {
        for group in GROUPS {
            let mut row = Line::new();
            for cmd in *group {
                if !row.as_str().is_empty() {
                    if row.as_str().len() + 1 + cmd.name.len() > LINE_CAPACITY {
                        emit(row.as_str());
                        row.clear();
                    } else {
                        row.push(b' ');
                    }
                }
                for b in cmd.name.bytes() { row.push(b); }
            }
            emit(row.as_str());
        }
    } else if topic.contains(' ') {
        return Err("Usage: help [name]");
    } else if let Some(cmd) = all().find(|c| c.name == topic) {
        emit(cmd.syntax);
        emit(cmd.description);
    } else {
        return Err("Unknown help topic. Type help.");
    }
    Ok(())
}

// This kernel has an x86_64 build target; do not infer host architecture.
#[cfg(target_arch = "x86_64")]
pub(super) const VERSION: &str = concat!("SadulOS | package ", env!("CARGO_PKG_VERSION"), " | x86_64");
