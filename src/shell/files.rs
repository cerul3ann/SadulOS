//! Bridges the RAM-only catalogue and terminal presentation.
use super::Output;
use crate::ramfs::RamFs;

pub(super) fn dir(fs: &RamFs, args: &str, emit: &mut impl for<'a> FnMut(Output<'a>)) {
    if !args.is_empty() {
        emit(Output::Error("Usage: dir"));
        return;
    }
    let (mut count, mut bytes) = (0, 0);
    for (name, len) in fs.entries() {
        emit(Output::Formatted(format_args!("{}  {} bytes", name, len)));
        count += 1;
        bytes += len;
    }
    emit(Output::Formatted(format_args!("Files: {}  Bytes: {}", count, bytes)));
}

pub(super) fn touch(fs: &mut RamFs, args: &str, emit: &mut impl for<'a> FnMut(Output<'a>)) {
    if args.is_empty() || args.contains(' ') {
        emit(Output::Error("Usage: touch NAME"));
        return;
    }
    match fs.touch(args) {
        Ok(()) => emit(Output::TextLine("Created")),
        Err(e) => emit(Output::Error(e.message())),
    }
}

pub(super) fn write(fs: &mut RamFs, args: &str, emit: &mut impl for<'a> FnMut(Output<'a>)) {
    let (name, text) = super::parse(args);
    if name.is_empty() {
        emit(Output::Error("Usage: write NAME [TEXT]"));
        return;
    }
    match fs.write(name, text) {
        Ok(()) => emit(Output::TextLine("Written")),
        Err(e) => emit(Output::Error(e.message())),
    }
}

pub(super) fn display(fs: &RamFs, args: &str, emit: &mut impl for<'a> FnMut(Output<'a>)) {
    if args.is_empty() || args.contains(' ') {
        emit(Output::Error("Usage: type NAME"));
        return;
    }
    match fs.read(args) {
        Ok(text) => emit(Output::TextLine(text)),
        Err(e) => emit(Output::Error(e.message())),
    }
}

pub(super) fn delete(fs: &mut RamFs, args: &str, emit: &mut impl for<'a> FnMut(Output<'a>)) {
    if args.is_empty() || args.contains(' ') {
        emit(Output::Error("Usage: del NAME"));
        return;
    }
    match fs.delete(args) {
        Ok(()) => emit(Output::TextLine("Deleted")),
        Err(e) => emit(Output::Error(e.message())),
    }
}

fn pair(args: &str) -> Option<(&str, &str)> {
    let (a, b) = super::parse(args);
    if a.is_empty() || b.is_empty() || b.contains(' ') { None } else { Some((a, b)) }
}

pub(super) fn rename(fs: &mut RamFs, args: &str, emit: &mut impl for<'a> FnMut(Output<'a>)) {
    let Some((old, new)) = pair(args) else {
        emit(Output::Error("Usage: rename OLD NEW"));
        return;
    };
    match fs.rename(old, new) {
        Ok(()) => emit(Output::TextLine("Renamed")),
        Err(e) => emit(Output::Error(e.message())),
    }
}

pub(super) fn copy(fs: &mut RamFs, args: &str, emit: &mut impl for<'a> FnMut(Output<'a>)) {
    let Some((src, dst)) = pair(args) else {
        emit(Output::Error("Usage: copy SRC DST"));
        return;
    };
    match fs.copy(src, dst) {
        Ok(()) => emit(Output::TextLine("Copied")),
        Err(e) => emit(Output::Error(e.message())),
    }
}
