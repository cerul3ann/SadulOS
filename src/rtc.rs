//! CMOS clock for the verified QEMU PC/SeaBIOS profile. Do not assume port
//! 0x70 is readable. Its final firmware selection is 0x00 (NMI enabled);
//! SadulOS has no other CMOS/NMI writer. Selectors below preserve bit 7 = 0.
use x86_64::instructions::{interrupts, port::{PortReadOnly, PortWriteOnly}};

const A: u8 = 0x0a;
const B: u8 = 0x0b;
const ATTEMPTS: usize = 16;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Raw { mode: u8, date: [u8; 3], time: [u8; 3] }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Clock {
    pub year: u16, pub month: u8, pub day: u8,
    pub hour: u8, pub minute: u8, pub second: u8,
}

fn sample(read: &mut impl FnMut(u8) -> u8) -> Option<Raw> {
    if read(A) & 0x80 != 0 { return None; }
    let raw = Raw { mode: read(B), date: [read(9), read(8), read(7)],
                    time: [read(4), read(2), read(0)] };
    if read(A) & 0x80 != 0 || raw.mode & 0x80 != 0 { None } else { Some(raw) }
}

fn read_from(mut read: impl FnMut(u8) -> u8) -> Option<Clock> {
    let mut previous = None;
    for _ in 0..ATTEMPTS {
        let current = sample(&mut read);
        if let Some(raw) = current {
            if current == previous { return decode(raw); }
        }
        previous = current;
    }
    None
}

pub(crate) fn read() -> Option<Clock> {
    read_from(|reg| interrupts::without_interrupts(|| {
        // Only fixed clock/status A/B indexes (never C); one port pair per
        // short critical section. No data writes, no NMI masking or querying.
        unsafe {
            PortWriteOnly::<u8>::new(0x70).write(reg);
            PortReadOnly::<u8>::new(0x71).read()
        }
    }))
}

fn decode(raw: Raw) -> Option<Clock> {
    let value = |n: u8| {
        if raw.mode & 4 != 0 { Some(n) }
        else if n >> 4 < 10 && n & 15 < 10 { Some((n >> 4) * 10 + (n & 15)) }
        else { None }
    };
    let year = value(raw.date[0])?;
    if year > 99 { return None; }
    let year = 2000 + u16::from(year); // Explicit demo epoch, not a century-register guess.
    let month = value(raw.date[1])?;
    let day = value(raw.date[2])?;
    let last = match month {
        2 if year % 4 == 0 => 29, // valid for the specified 2000..=2099 range
        2 => 28, 4 | 6 | 9 | 11 => 30, 1 | 3 | 5 | 7 | 8 | 10 | 12 => 31, _ => return None,
    };
    let hour = if raw.mode & 2 != 0 { value(raw.time[0])? } else {
        let h = value(raw.time[0] & 0x7f)?;
        if !(1..=12).contains(&h) { return None; }
        h % 12 + if raw.time[0] & 0x80 != 0 { 12 } else { 0 }
    };
    let minute = value(raw.time[1])?;
    let second = value(raw.time[2])?;
    if day == 0 || day > last || hour > 23 || minute > 59 || second > 59 { return None; }
    Some(Clock { year, month, day, hour, minute, second })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn raw(mode: u8, date: [u8;3], time: [u8;3]) -> Raw { Raw { mode, date, time } }
    fn reg(raw: Raw, n: u8) -> u8 {
        match n { A => 0, B => raw.mode, 9 => raw.date[0], 8 => raw.date[1], 7 => raw.date[2],
            4 => raw.time[0], 2 => raw.time[1], 0 => raw.time[2], _ => panic!("unexpected register") }
    }
    #[test_case]
    fn fake_source_decodes_binary_bcd_and_twelve_hour_boundaries() {
        for (r, y, h) in [
            (raw(0,[0x26,0x12,0x31],[0x12,0x59,0x58]),2026,0),
            (raw(0,[0x26,0x12,0x31],[0x92,0x59,0x58]),2026,12),
            (raw(4,[99,12,31],[0x81,59,58]),2099,13),
            (raw(2,[0x26,0x12,0x31],[0x23,0x59,0x58]),2026,23),
            (raw(6,[0,12,31],[23,59,58]),2000,23),
        ] { assert_eq!(read_from(|n| reg(r,n)), Some(Clock { year:y,month:12,day:31,hour:h,minute:59,second:58 })); }
    }
    #[test_case]
    fn invalid_bcd_clock_and_calendar_fields_do_not_escape() {
        for r in [raw(2,[0x26,0x1a,1],[0,0,0]),raw(2,[0x26,0x12,1],[0,0x6a,0]),
                  raw(6,[26,2,29],[0,0,0]),raw(6,[26,4,31],[0,0,0]),raw(6,[26,0,1],[0,0,0]),
                  raw(6,[100,1,1],[0,0,0]),raw(6,[26,1,0],[0,0,0]),raw(6,[26,1,1],[24,0,0]),
                  raw(6,[26,1,1],[0,60,0]),raw(6,[26,1,1],[0,0,60]),raw(0,[0,1,1],[0,0,0]),
                  raw(0,[0,1,1],[0x13,0,0])] {
            assert!(read_from(|n| reg(r,n)).is_none());
        }
        assert!(read_from(|n| reg(raw(6,[0,2,29],[0,0,0]),n)).is_some());
    }
    #[test_case]
    fn bounded_uip_mode_and_midnight_rollover_need_two_complete_samples() {
        let mut count=0;
        assert!(read_from(|n| {assert_eq!(n,A);count+=1;0x80}).is_none());
        assert_eq!(count,ATTEMPTS);
        let mut calls=0;
        let old=raw(2,[0x26,0x12,0x31],[0x23,0x59,0x59]);
        let new=raw(2,[0x27,1,1],[0,0,0]);
        let v=read_from(|n| {let current=if calls<9 {old} else {new};calls+=1;reg(current,n)});
        assert_eq!(calls,27); assert_eq!(v,Some(Clock {year:2027,month:1,day:1,hour:0,minute:0,second:0}));
        let mut flips=false;
        assert!(read_from(|n| {if n==B { flips=!flips; if flips {2} else {6} } else {reg(new,n)}}).is_none());
        let mut a_reads=0;
        assert!(read_from(|n| {if n==A {a_reads+=1;if a_reads%2==0 {0x80} else {0}} else {reg(new,n)}}).is_none());
        assert_eq!(a_reads,2*ATTEMPTS);
    }
}
