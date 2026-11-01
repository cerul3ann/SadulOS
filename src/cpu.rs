//! Bounded CPUID reads for the x86_64 guest; flags describe CPU support,
//! not whether this OS saves or enables the corresponding register state.
use core::arch::x86_64::{__cpuid, CpuidResult};
use core::fmt;

pub(crate) struct CpuInfo {
    vendor: [u8; 12],
    model: [u8; 48],
    features: Option<(bool, bool)>,
}

fn ascii(bytes: &mut [u8]) {
    for b in bytes {
        if *b == 0 { break; }
        if !(b' '..=b'~').contains(b) { *b = b'?'; }
    }
}

fn label(bytes: &[u8]) -> &str {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    let text = core::str::from_utf8(&bytes[..end]).expect("sanitized CPUID").trim_matches(' ');
    if text.is_empty() { "unavailable" } else { text }
}

impl CpuInfo {
    pub(crate) fn read() -> Self {
        Self::with(__cpuid)
    }

    fn with(mut leaf: impl FnMut(u32) -> CpuidResult) -> Self {
        let id = leaf(0);
        let mut vendor = [0; 12];
        for (dst, word) in vendor.chunks_exact_mut(4).zip([id.ebx, id.edx, id.ecx]) {
            dst.copy_from_slice(&word.to_le_bytes());
        }
        let features = if id.eax >= 1 {
            let f = leaf(1);
            Some((f.edx & (1 << 26) != 0, f.ecx & (1 << 28) != 0))
        } else { None };
        let mut model = [0; 48];
        if leaf(0x8000_0000).eax >= 0x8000_0004 {
            for (dst, page) in model.chunks_exact_mut(16).zip(0x8000_0002..=0x8000_0004) {
                let r = leaf(page);
                for (out, word) in dst.chunks_exact_mut(4).zip([r.eax, r.ebx, r.ecx, r.edx]) {
                    out.copy_from_slice(&word.to_le_bytes());
                }
            }
        }
        ascii(&mut vendor);
        ascii(&mut model);
        Self { vendor, model, features }
    }

    pub(crate) fn report(&self, mut row: impl FnMut(fmt::Arguments<'_>)) {
        row(format_args!("Vendor: {}", label(&self.vendor)));
        row(format_args!("Model: {}", label(&self.model)));
        let flag = |x| if x { "yes" } else { "no" };
        if let Some((sse2, avx)) = self.features {
            row(format_args!("CPU features: SSE2={} AVX={}", flag(sse2), flag(avx)));
        } else {
            row(format_args!("CPU features: SSE2=unavailable AVX=unavailable"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn regs(eax: u32, ebx: u32, ecx: u32, edx: u32) -> CpuidResult {
        CpuidResult { eax, ebx, ecx, edx }
    }
    fn word(bytes: &[u8]) -> u32 {
        u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
    }
    #[test_case]
    fn unavailable_leaves_are_not_queried() {
        for max in [0, 0x8000_0000, 0x8000_0003] {
            let cpu = CpuInfo::with(|n| match n {
                0 => regs(0, word(b"Genu"), word(b"ntel"), word(b"ineI")),
                0x8000_0000 => regs(max, 0, 0, 0),
                _ => panic!("unsupported leaf {n}"),
            });
            assert_eq!(label(&cpu.vendor), "GenuineIntel");
            assert_eq!(label(&cpu.model), "unavailable");
            assert!(cpu.features.is_none());
        }
    }
    #[test_case]
    fn model_order_flags_and_display_boundaries() {
        let bytes = b"1234567890abcdefABCDEFGHIJKLMNOPqrstuvwxyz123456";
        assert_eq!(bytes.len(), 48);
        for (ecx, edx, flags) in [(0, 0, (false, false)), (1<<28, 0, (false, true)),
                                  (0, 1<<26, (true, false)), (1<<28, 1<<26, (true, true))] {
            let cpu = CpuInfo::with(|n| match n {
                0 => regs(1, 0, 0, 0),
                1 => regs(0, 0, ecx, edx),
                0x8000_0000 => regs(0x8000_0004, 0, 0, 0),
                0x8000_0002..=0x8000_0004 => {
                    let i = (n-0x8000_0002) as usize * 16;
                    regs(word(&bytes[i..]), word(&bytes[i+4..]), word(&bytes[i+8..]), word(&bytes[i+12..]))
                }
                _ => panic!("unexpected leaf {n}"),
            });
            assert_eq!(label(&cpu.model).as_bytes(), bytes);
            assert_eq!(cpu.features, Some(flags));
        }
        let mut dirty = *b"  Model\xff\n X  \0hidden";
        ascii(&mut dirty);
        assert_eq!(label(&dirty), "Model?? X");
        assert_eq!(label(b"  \0junk"), "unavailable");
    }
}
