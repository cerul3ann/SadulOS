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
