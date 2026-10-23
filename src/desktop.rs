//! Desktop navigation and its VGA menu. Input decoding stays outside this module.
use crate::vga_buffer::{with_frame, Color, ColorCode};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Menu,
    Terminal,
    Calculator,
    SystemInfo,
}

#[derive(Clone, Copy)]
pub enum MenuKey {
    Up,
    Down,
    Enter,
    Escape,
}

const APPS: [(Screen, &str); 3] = [
    (Screen::Terminal, "Terminal"),
    (Screen::Calculator, "Calculator"),
    (Screen::SystemInfo, "System Info"),
];

pub struct Desktop {
    screen: Screen,
    choice: usize,
}

impl Desktop {
    pub fn new() -> Self {
        Self { screen: Screen::Menu, choice: 0 }
    }

    pub fn screen(&self) -> Screen {
        self.screen
    }

    pub fn selected(&self) -> Screen {
        APPS[self.choice].0
    }

    /// Return true only if the active screen or selection changed.
    pub fn navigate(&mut self, key: MenuKey) -> bool {
        match (self.screen, key) {
            (Screen::Menu, MenuKey::Up) => {
                self.choice = (self.choice + APPS.len() - 1) % APPS.len();
            }
            (Screen::Menu, MenuKey::Down) => self.choice = (self.choice + 1) % APPS.len(),
            (Screen::Menu, MenuKey::Enter) => self.screen = self.selected(),
            (Screen::Menu, MenuKey::Escape) => return false,
            (_, MenuKey::Escape) => self.screen = Screen::Menu,
            _ => return false,
        }
        true
    }

    pub fn render_menu(&self) {
        let ground = ColorCode::new(Color::LightGray, Color::Blue);
        let face = ColorCode::new(Color::Black, Color::LightGray);
        let cyan = ColorCode::new(Color::Black, Color::Cyan);
        let shadow = ColorCode::new(Color::Black, Color::Black);
        with_frame(|f| {
            f.fill(0, 0, 80, 25, b' ', ground);
            f.fill(0, 0, 80, 1, b' ', face);
            f.text(1, 0, "SadulOS", face);
            f.text(70, 0, "VGA 80x25", face);
            f.fill(0, 24, 80, 1, b' ', cyan);
            f.text(1, 24, "Up/Down  Select", cyan);
            f.text(28, 24, "Enter  Open", cyan);
            f.text(59, 24, "Esc  Menu", cyan);

            f.window(22, 8, 36, 9, face, shadow);
            f.text(33, 8, " Applications ", face);
            for (index, &(_, label)) in APPS.iter().enumerate() {
                let y = 11 + index;
                let color = if index == self.choice {
                    f.fill(24, y, 32, 1, b' ', cyan);
                    f.cell(26, y, b'>', cyan);
                    cyan
                } else {
                    face
                };
                f.text(29, y, label, color);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test_case]
    fn menu_cycles_and_keeps_selection_after_every_app() {
        let mut d = Desktop::new();
        assert_eq!(d.screen(), Screen::Menu);
        assert_eq!(d.selected(), Screen::Terminal);
        assert!(!d.navigate(MenuKey::Escape));
        assert!(d.navigate(MenuKey::Up));
        assert_eq!(d.selected(), Screen::SystemInfo);
        assert!(d.navigate(MenuKey::Down));
        for app in [Screen::Terminal, Screen::Calculator, Screen::SystemInfo].iter() {
            assert_eq!(d.selected(), *app);
            assert!(d.navigate(MenuKey::Enter));
            assert_eq!(d.screen(), *app);
            for ignored in [MenuKey::Up, MenuKey::Down, MenuKey::Enter].iter() {
                assert!(!d.navigate(*ignored));
                assert_eq!(d.screen(), *app);
            }
            assert!(d.navigate(MenuKey::Escape));
            assert_eq!(d.screen(), Screen::Menu);
            assert_eq!(d.selected(), *app);
            assert!(!d.navigate(MenuKey::Escape));
            d.navigate(MenuKey::Down);
        }
        assert_eq!(d.selected(), Screen::Terminal);
    }

    fn overlay(row: &mut [u8; 80], x: usize, s: &[u8]) {
        row[x..x + s.len()].copy_from_slice(s);
    }

    #[test_case]
    fn menu_draws_all_three_choices_in_guest_vga() {
        let mut d = Desktop::new();
        for selected in 0..3 {
            x86_64::instructions::interrupts::without_interrupts(|| {
                d.render_menu();
                // The test runner is sequential. Exclude a writer while reading
                // the mapped, aligned VGA character/attribute words as device I/O.
                let guard = crate::vga_buffer::WRITER.lock();
                for y in 0..25 {
                    let mut row = [b' '; 80];
                    let mut attrs = [0x17; 80];
                    if y == 0 {
                        attrs = [0x70; 80];
                        overlay(&mut row, 1, b"SadulOS");
                        overlay(&mut row, 70, b"VGA 80x25");
                    } else if y == 24 {
                        attrs = [0x30; 80];
                        overlay(&mut row, 1, b"Up/Down  Select");
                        overlay(&mut row, 28, b"Enter  Open");
                        overlay(&mut row, 59, b"Esc  Menu");
                    }
                    if (9..=17).contains(&y) {
                        for a in &mut attrs[23..59] { *a = 0x00; }
                    }
                    if (8..=16).contains(&y) {
                        for a in &mut attrs[22..58] { *a = 0x70; }
                        if y == 8 || y == 16 {
                            row[22] = b'+';
                            row[57] = b'+';
                            for ch in &mut row[23..57] { *ch = b'-'; }
                            if y == 8 { overlay(&mut row, 33, b" Applications "); }
                        } else {
                            row[22] = b'|';
                            row[57] = b'|';
                        }
                    }
                    if (11..=13).contains(&y) {
                        let labels: [&[u8]; 3] = [b"Terminal", b"Calculator", b"System Info"];
                        overlay(&mut row, 29, labels[y - 11]);
                        if y == 11 + selected {
                            row[26] = b'>';
                            for a in &mut attrs[24..56] { *a = 0x30; }
                        }
                    }
                    for x in 0..80 {
                        let address = (0xb8000 + 2 * (80 * y + x)) as *const u16;
                        let actual = unsafe { core::ptr::read_volatile(address) };
                        let expected = u16::from_le_bytes([row[x], attrs[x]]);
                        assert_eq!(actual, expected, "selection {}, cell ({},{})", selected, x, y);
                    }
                }
                drop(guard);
            });
            d.navigate(MenuKey::Down);
        }
    }
}
