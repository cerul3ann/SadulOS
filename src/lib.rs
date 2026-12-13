#![no_std]
#![cfg_attr(test, no_main)]
#![feature(custom_test_frameworks)]
#![feature(abi_x86_interrupt)]
#![test_runner(crate::test_runner)]
#![reexport_test_harness_main = "test_main"]

extern crate alloc;
use core::panic::PanicInfo;

pub mod allocator;
pub mod calculator;
pub(crate) mod cpu;

pub mod desktop;
pub mod editor;
pub(crate) mod file_manager;

pub mod gdt;
pub mod interrupts;
pub mod memory;
pub(crate) mod power;
pub(crate) mod ramfs;
pub(crate) mod rtc;
pub mod serial;
pub(crate) mod shell;
pub mod stats;
pub mod task;
pub(crate) mod uptime;
pub mod vga_buffer;

pub fn init() {
    gdt::init();
    interrupts::init_idt();
    serial::init_emergency_uart();
    vga_buffer::init_emergency_writer();
    unsafe { interrupts::PICS.lock().initialize() };
    x86_64::instructions::interrupts::enable();
}
pub trait Testable {
    fn run(&self) -> ();
}

impl<T> Testable for T
where
    T: Fn(),
{
    fn run(&self) {
        serial_print!("{}...\t", core::any::type_name::<T>());
        self();
        serial_println!("[ok]");
    }
}

pub fn test_runner(tests: &[&dyn Testable]) {
    serial_println!("Running {} tests", tests.len());
    for test in tests {
        test.run();
    }
    exit_qemu(QemuExitCode::Success);
}

pub fn test_panic_handler(info: &PanicInfo) -> ! {
    serial::report_emergency(format_args!("[failed]\nError: {}\n", info), true);
    exit_qemu(QemuExitCode::Failed);
    hlt_loop();
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum QemuExitCode {
    Success = 0x10,
    Failed = 0x11,
}

pub fn exit_qemu(exit_code: QemuExitCode) {
    use x86_64::instructions::port::Port;

    unsafe {
        let mut port = Port::new(0xf4);
        port.write(exit_code as u32);
    }
}

/// Terminal exception/panic path shared by the kernel and its IDT handlers.
#[doc(hidden)]
pub fn fatal_diagnostic(args: core::fmt::Arguments<'_>) -> ! {
    x86_64::instructions::interrupts::disable();
    serial::report_emergency(args, true);
    hlt_loop()
}

pub fn hlt_loop() -> ! {
    loop {
        x86_64::instructions::hlt();
    }
}

#[cfg(test)]
use bootloader::{BootInfo, entry_point};

#[cfg(test)]
entry_point!(test_kernel_main);

/// Entry point for `cargo xtest`
#[cfg(test)]
fn test_kernel_main(boot_info: &'static BootInfo) -> ! {
    init();
    // The test bootloader supplies the physical mapping and a valid map of
    // unused frames. This single bootstrap owns the mapper and frame allocator.
    let offset = x86_64::VirtAddr::new(boot_info.physical_memory_offset);
    let mut mapper = unsafe { memory::init(offset) };
    let mut frames = unsafe { memory::BootInfoFrameAllocator::init(&boot_info.memory_map) };
    allocator::init_heap(&mut mapper, &mut frames).expect("test heap initialization failed");
    test_main();
    hlt_loop();
}

#[cfg(test)]
#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    test_panic_handler(info)
}
