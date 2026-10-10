use bootloader::bootinfo::{MemoryRegion, MemoryRegionType};

const FRAME_SIZE: u64 = 4096;

/// Usable regions and bytes reported by the bootloader at startup.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MemoryStats {
    pub regions: usize,
    pub bytes: u64,
}

/// Summarizes the bootloader's usable frame ranges.
/// Returns `None` if a usable range or the total is not representable.
pub fn summarize(map: &[MemoryRegion]) -> Option<MemoryStats> {
    let mut stats = MemoryStats {
        regions: 0,
        bytes: 0,
    };
    for region in map {
        if region.region_type != MemoryRegionType::Usable {
            continue;
        }

        let start = region.range.start_frame_number.checked_mul(FRAME_SIZE)?;
        let end = region.range.end_frame_number.checked_mul(FRAME_SIZE)?;
        let bytes = end.checked_sub(start)?;
        if bytes == 0 {
            // An empty half-open range contributes neither bytes nor a region.
            continue;
        }

        stats.bytes = stats.bytes.checked_add(bytes)?;
        stats.regions = stats.regions.checked_add(1)?;
    }
    Some(stats)
}

#[cfg(test)]
mod tests {
    use super::{MemoryStats, summarize};
    use bootloader::bootinfo::{FrameRange, MemoryRegion, MemoryRegionType};

    fn region(start: u64, end: u64, region_type: MemoryRegionType) -> MemoryRegion {
        MemoryRegion {
            range: FrameRange {
                start_frame_number: start,
                end_frame_number: end,
            },
            region_type,
        }
    }

    #[test_case]
    fn summarize_adds_usable_ranges_and_skips_reserved_memory() {
        let map = [
            region(1, 2, MemoryRegionType::Usable),
            region(2, 4, MemoryRegionType::Reserved),
            region(4, 5, MemoryRegionType::Usable),
        ];
        assert_eq!(
            summarize(&map),
            Some(MemoryStats {
                regions: 2,
                bytes: 8192,
            }),
        );
    }

    #[test_case]
    fn summarize_handles_empty_map_and_empty_regions() {
        let empty = Some(MemoryStats {
            regions: 0,
            bytes: 0,
        });
        assert_eq!(summarize(&[]), empty);
        let map = [region(3, 3, MemoryRegionType::Usable)];
        assert_eq!(summarize(&map), empty);
    }

    #[test_case]
    fn summarize_keeps_addresses_and_lengths_above_four_gibibytes() {
        let map = [region(0x10_0001, 0x20_0002, MemoryRegionType::Usable)];
        assert_eq!(
            summarize(&map),
            Some(MemoryStats {
                regions: 1,
                bytes: 0x1_0000_1000,
            }),
        );
    }

    #[test_case]
    fn summarize_rejects_reversed_usable_ranges() {
        let map = [region(4, 3, MemoryRegionType::Usable)];
        assert_eq!(summarize(&map), None);
    }

    #[test_case]
    fn summarize_rejects_unrepresentable_usable_addresses_only() {
        let bad_end = u64::MAX / 4096 + 1;
        assert_eq!(
            summarize(&[region(bad_end - 1, bad_end, MemoryRegionType::Usable)]),
            None,
        );
        assert_eq!(
            summarize(&[region(bad_end, bad_end + 1, MemoryRegionType::Usable)]),
            None,
        );
        assert_eq!(
            summarize(&[region(bad_end, bad_end + 1, MemoryRegionType::Reserved)]),
            Some(MemoryStats {
                regions: 0,
                bytes: 0,
            }),
        );
    }

    #[test_case]
    fn summarize_rejects_an_overflowing_total() {
        let max_frame = u64::MAX / 4096;
        let map = [
            region(0, max_frame, MemoryRegionType::Usable),
            region(0, 1, MemoryRegionType::Usable),
        ];
        assert_eq!(
            summarize(&map[..1]),
            Some(MemoryStats {
                regions: 1,
                bytes: u64::MAX - 4095,
            }),
        );
        assert_eq!(summarize(&map), None);
    }
}
