use lazy_static::lazy_static;
use spin::Mutex;
use uart_16550::{Config, Uart16550Tty, backend::PioBackend};

lazy_static! {
    pub static ref SERIAL1: Mutex<Uart16550Tty<PioBackend>> = Mutex::new(unsafe {
        Uart16550Tty::new_port(0x3F8, Config::default()).expect("failed to initialize UART")
    });
}

#[doc(hidden)]
pub fn _print(args: ::core::fmt::Arguments) {
    use core::fmt::Write;
    use x86_64::instructions::interrupts;

    interrupts::without_interrupts(|| {
        SERIAL1
            .lock()
            .write_fmt(args)
            .expect("Printing to serial failed");
    });
}

/// Prints to the host through the serial interface.
#[macro_export]
macro_rules! serial_print {
    ($($arg:tt)*) => {
        $crate::serial::_print(format_args!($($arg)*));
    };
}

/// Prints to the host through the serial interface, appending a newline.
#[macro_export]
macro_rules! serial_println {
    () => ($crate::serial_print!("\n"));
    ($fmt:expr) => ($crate::serial_print!(concat!($fmt, "\n")));
    ($fmt:expr, $($arg:tt)*) => ($crate::serial_print!(
        concat!($fmt, "\n"), $($arg)*));
}

use core::{
    fmt::{self, Write},
    sync::atomic::{AtomicBool, Ordering},
};
use x86_64::instructions::{interrupts, port::Port};

const COM1: u16 = 0x3f8;
const DIAGNOSTIC_BYTES: usize = 1024;
const UART_POLL_BUDGET: usize = 32_768;
static EMERGENCY_UART_READY: AtomicBool = AtomicBool::new(false);
static DIAGNOSTIC_ACTIVE: AtomicBool = AtomicBool::new(false);

/// Prepare the independent emergency channel before enabling interrupts.
/// Do not force the ordinary lazy UART (which runs a loopback self-test).
/// A missing UART is allowed: the normal desktop does not need a serial device.
pub(crate) fn init_emergency_uart() {
    // SAFETY: COM1 is the virtual 16550 at these fixed port addresses. This
    // runs before ordinary serial use, or in a terminal diagnostic with IF
    // disabled. It never waits for the device and never touches SERIAL1.
    unsafe {
        let mut line_status = Port::<u8>::new(COM1 + 5);
        if line_status.read() == 0xff {
            EMERGENCY_UART_READY.store(false, Ordering::Release);
            return;
        }
        let mut data = Port::<u8>::new(COM1);
        let mut interrupt_enable = Port::<u8>::new(COM1 + 1);
        let mut fifo = Port::<u8>::new(COM1 + 2);
        let mut line_control = Port::<u8>::new(COM1 + 3);
        let mut modem_control = Port::<u8>::new(COM1 + 4);
        line_control.write(0x03); // 8-N-1, DLAB clear
        interrupt_enable.write(0); // no serial interrupts
        line_control.write(0x83); // DLAB: divisor for 9600 baud
        data.write(12);
        interrupt_enable.write(0);
        line_control.write(0x03);
        fifo.write(0xc7); // enable FIFO, clear RX/TX
        modem_control.write(0x03); // DTR/RTS, no loopback
    }
    EMERGENCY_UART_READY.store(true, Ordering::Release);
}

struct DiagnosticText {
    bytes: [u8; DIAGNOSTIC_BYTES],
    len: usize,
}

impl DiagnosticText {
    const fn new() -> Self {
        Self { bytes: [0; DIAGNOSTIC_BYTES], len: 0 }
    }

    fn as_str(&self) -> &str {
        // write_str stores only a complete UTF-8 prefix. Never unwrap in an
        // emergency path, even if a future formatter violates our contract.
        match core::str::from_utf8(&self.bytes[..self.len]) {
            Ok(text) => text,
            Err(_) => "diagnostic formatting failed\n",
        }
    }
}

impl Write for DiagnosticText {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let mut take = text.len().min(DIAGNOSTIC_BYTES - self.len);
        while !text.is_char_boundary(take) { take -= 1; }
        self.bytes[self.len..self.len + take].copy_from_slice(&text.as_bytes()[..take]);
        self.len += take;
        if take == text.len() { Ok(()) } else { Err(fmt::Error) }
    }
}

// One shared read budget for the entire message, not a timeout per byte.
fn transmit_ready(polls_left: &mut usize, mut line_status: impl FnMut() -> u8) -> bool {
    while *polls_left != 0 {
        *polls_left -= 1;
        let status = line_status();
        if status == 0xff { return false; } // absent UART
        if status & 0x20 != 0 { return true; } // THRE
    }
    false
}

fn write_emergency_uart(text: &str, fatal: bool) {
    if !EMERGENCY_UART_READY.load(Ordering::Acquire) {
        init_emergency_uart();
    }
    if !EMERGENCY_UART_READY.load(Ordering::Acquire) { return; }

    // SAFETY: IF is disabled and the emergency recursion guard is held.
    // These are PIO addresses, not aliased Rust memory. The ordinary writer
    // remains locked if interrupted; never acquire or modify its Rust state.
    unsafe {
        let mut line_control = Port::<u8>::new(COM1 + 3);
        let mut modem_control = Port::<u8>::new(COM1 + 4);
        if line_control.read() & 0x80 != 0 || modem_control.read() & 0x10 != 0 {
            // A fault might interrupt the ordinary UART's initialization.
            // A resumable breakpoint must not disrupt that initialization;
            // fatal diagnostics may restore a usable configuration.
            if !fatal { return; }
            init_emergency_uart();
            if !EMERGENCY_UART_READY.load(Ordering::Acquire) { return; }
        }
        let mut line_status = Port::<u8>::new(COM1 + 5);
        let mut data = Port::<u8>::new(COM1);
        let mut polls_left = UART_POLL_BUDGET;
        for byte in text.bytes() {
            if byte == b'\n' {
                if !transmit_ready(&mut polls_left, || line_status.read()) { return; }
                data.write(b'\r');
            }
            if !transmit_ready(&mut polls_left, || line_status.read()) { return; }
            data.write(byte);
        }
    }
}

struct DiagnosticGuard;
impl Drop for DiagnosticGuard {
    fn drop(&mut self) {
        DIAGNOSTIC_ACTIVE.store(false, Ordering::Release);
    }
}

/// Best-effort synchronous exception/panic reporting. Unlike the normal
/// console helpers, this cannot wait for an interrupted writer. Formatting
/// happens once into bounded stack storage; nested diagnostics are suppressed.
pub(crate) fn report_emergency(args: fmt::Arguments<'_>, fatal: bool) {
    interrupts::without_interrupts(|| {
        if DIAGNOSTIC_ACTIVE.swap(true, Ordering::AcqRel) { return; }
        let _guard = DiagnosticGuard;
        let mut message = DiagnosticText::new();
        let _ = fmt::write(&mut message, args);
        let text = message.as_str();
        write_emergency_uart(text, fatal);
        crate::vga_buffer::try_emergency_write(text);
    });
}

#[cfg(test)]
mod emergency_tests {
    use super::*;

    #[test_case]
    fn diagnostic_format_preserves_utf8_prefix_and_bounds_bytes() {
        let mut text = DiagnosticText::new();
        let prefix = [b'a'; DIAGNOSTIC_BYTES - 1];
        let prefix = core::str::from_utf8(&prefix).unwrap();
        assert!(text.write_str(prefix).is_ok());
        assert!(text.write_str("é").is_err());
        assert_eq!(text.as_str(), prefix);
        assert!(text.write_str("x").is_ok());
        assert_eq!(text.as_str().len(), DIAGNOSTIC_BYTES);
        assert!(text.write_str("y").is_err());
        assert_eq!(text.as_str().as_bytes()[DIAGNOSTIC_BYTES - 1], b'x');
    }

    #[test_case]
    fn diagnostic_uart_poll_budget_has_no_unbounded_wait() {
        let mut left = 5;
        let mut reads = 0;
        assert!(!transmit_ready(&mut left, || { reads += 1; 0 }));
        assert_eq!((left, reads), (0, 5));
        assert!(!transmit_ready(&mut left, || { reads += 1; 0x20 }));
        assert_eq!(reads, 5);
        let mut left = 5;
        assert!(transmit_ready(&mut left, || 0x20));
        assert_eq!(left, 4);
        assert!(!transmit_ready(&mut left, || 0xff));
        assert_eq!(left, 3);
    }

    #[test_case]
    fn diagnostic_recursion_guard_and_interrupt_state_are_restored() {
        struct Nested;
        impl fmt::Display for Nested {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                assert!(DIAGNOSTIC_ACTIVE.load(Ordering::Acquire));
                assert!(!interrupts::are_enabled());
                report_emergency(format_args!("nested diagnostic must not execute"), false);
                assert!(DIAGNOSTIC_ACTIVE.load(Ordering::Acquire));
                f.write_str("bounded diagnostic test\n")
            }
        }
        assert!(interrupts::are_enabled());
        report_emergency(format_args!("{}", Nested), false);
        assert!(interrupts::are_enabled());
        assert!(!DIAGNOSTIC_ACTIVE.load(Ordering::Acquire));
        interrupts::without_interrupts(|| {
            report_emergency(format_args!("{}", Nested), false);
            assert!(!interrupts::are_enabled());
            assert!(!DIAGNOSTIC_ACTIVE.load(Ordering::Acquire));
        });
        assert!(interrupts::are_enabled());
    }
}
