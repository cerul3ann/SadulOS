//! The default kernel contains no power I/O. The optional profile supports
//! only a QEMU TCG PC/i440fx VM with its PIIX4 ACPI PM block at 0x600.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Request { Reboot, Shutdown }

#[cfg(not(feature = "qemu-power"))]
pub(crate) fn perform(_: Request) -> &'static str {
    "Unavailable: rebuild with qemu-power for a QEMU PC guest."
}

#[cfg(feature = "qemu-power")]
pub(crate) fn perform(req: Request) -> &'static str {
    use core::arch::x86_64::__cpuid;
    use x86_64::instructions::{interrupts, port::{Port, PortReadOnly, PortWriteOnly}};

    // Never issue an OUT on bare metal, an unidentified hypervisor or KVM.
    if __cpuid(0).eax < 1 || (__cpuid(1).ecx & (1 << 31)) == 0 {
        return "Unavailable: QEMU TCG PC/i440fx with ACPI required.";
    }
    let h = __cpuid(0x4000_0000);
    if h.ebx.to_le_bytes() != *b"TCGT" || h.ecx.to_le_bytes() != *b"CGTC" || h.edx.to_le_bytes() != *b"GTCG" {
        return "Unavailable: QEMU TCG PC/i440fx with ACPI required.";
    }
    let supported = interrupts::without_interrupts(|| unsafe {
        // Fixed type-1 configuration selectors on the verified guest bus:
        // host bridge 00:00.0, PIIX4 PM 00:01.3 (ID, PMBASE, enable).
        // Only the address latch is written and restored; no PCI data writes.
        let mut select=Port::<u32>::new(0xcf8);
        let mut data=PortReadOnly::<u32>::new(0xcfc);
        let previous=select.read();
        select.write(0x8000_0000); let host=data.read();
        select.write(0x8000_0b00); let pm=data.read();
        select.write(0x8000_0b40); let base=data.read();
        select.write(0x8000_0b80); let enable=data.read();
        select.write(previous);
        host == 0x1237_8086 && pm == 0x7113_8086 && (base & 0xffc0) == 0x600 && enable & 1 != 0
    });
    if !supported { return "Unavailable: QEMU TCG PC/i440fx with ACPI required."; }
    // Both destinations and values are fixed, reachable only in this profile.
    // 8042 command FE pulses the guest reset line. ACPI PM1_CNT's SLP_EN
    // with the QEMU PIIX4 S5 type requests guest poweroff (not host power).
    unsafe { match req {
        Request::Reboot => {
            if PortReadOnly::<u8>::new(0x64).read() & 2 != 0 { return "Guest reset controller busy. Try again."; }
            PortWriteOnly::<u8>::new(0x64).write(0xfe);
        }
        Request::Shutdown => PortWriteOnly::<u16>::new(0x604).write(1 << 13),
    }}
    "Guest power request returned; still running."
}
