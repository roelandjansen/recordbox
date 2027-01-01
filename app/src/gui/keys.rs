//! The keys, and the ones that are held with another.

macro_rules! keys {
    ($($key:ident $name:literal $(= $sign:literal)? $(| $other:literal)*,)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum Key { $($key,)* }

        impl Key {
            #[cfg(test)]
            pub const ALL: &'static [Key] = &[$(Key::$key,)*];

            /// By its name, its sign, or what SDL and older shortcuts call it.
            pub fn from_name(name: &str) -> Option<Key> {
                Some(match name {
                    $($name $(| $sign)? $(| $other)* => Key::$key,)*
                    _ => return None,
                })
            }

            pub fn name(self) -> &'static str {
                match self { $(Key::$key => $name,)* }
            }

            /// The sign on it, if it has one.
            fn sign(self) -> Option<&'static str> {
                match self { $($(Key::$key => Some($sign),)?)* _ => None }
            }
        }
    };
}

keys! {
    ArrowDown "Down" = "⏷" | "ArrowDown",
    ArrowLeft "Left" = "⏴" | "ArrowLeft",
    ArrowRight "Right" = "⏵" | "ArrowRight",
    ArrowUp "Up" = "⏶" | "ArrowUp",
    Escape "Escape" | "Esc",
    Tab "Tab",
    Backspace "Backspace",
    Enter "Enter" | "Return",
    Space "Space" | " ",
    Insert "Insert" | "Help",
    Delete "Delete",
    Home "Home",
    End "End",
    PageUp "PageUp",
    PageDown "PageDown",
    Copy "Copy",
    Cut "Cut",
    Paste "Paste",
    Colon "Colon" = ":",
    Comma "Comma" = ",",
    Backslash "Backslash" = "\\",
    Slash "Slash" = "/",
    Pipe "Pipe" = "|",
    Questionmark "Questionmark" = "?",
    Exclamationmark "Exclamationmark" = "!",
    OpenBracket "OpenBracket" = "[",
    CloseBracket "CloseBracket" = "]",
    OpenCurlyBracket "OpenCurlyBracket" = "{",
    CloseCurlyBracket "CloseCurlyBracket" = "}",
    Backtick "Backtick" = "`" | "Backquote" | "Grave",
    Minus "Minus" = "−" | "-",
    Period "Period" = ".",
    Plus "Plus" = "+",
    Equals "Equals" = "=" | "Equal" | "NumpadEqual",
    Semicolon "Semicolon" = ";",
    Quote "Quote" | "'",
    Num0 "0" | "Digit0" | "Numpad0",
    Num1 "1" | "Digit1" | "Numpad1",
    Num2 "2" | "Digit2" | "Numpad2",
    Num3 "3" | "Digit3" | "Numpad3",
    Num4 "4" | "Digit4" | "Numpad4",
    Num5 "5" | "Digit5" | "Numpad5",
    Num6 "6" | "Digit6" | "Numpad6",
    Num7 "7" | "Digit7" | "Numpad7",
    Num8 "8" | "Digit8" | "Numpad8",
    Num9 "9" | "Digit9" | "Numpad9",
    A "A" | "a",
    B "B" | "b",
    C "C" | "c",
    D "D" | "d",
    E "E" | "e",
    F "F" | "f",
    G "G" | "g",
    H "H" | "h",
    I "I" | "i",
    J "J" | "j",
    K "K" | "k",
    L "L" | "l",
    M "M" | "m",
    N "N" | "n",
    O "O" | "o",
    P "P" | "p",
    Q "Q" | "q",
    R "R" | "r",
    S "S" | "s",
    T "T" | "t",
    U "U" | "u",
    V "V" | "v",
    W "W" | "w",
    X "X" | "x",
    Y "Y" | "y",
    Z "Z" | "z",
    F1 "F1",
    F2 "F2",
    F3 "F3",
    F4 "F4",
    F5 "F5",
    F6 "F6",
    F7 "F7",
    F8 "F8",
    F9 "F9",
    F10 "F10",
    F11 "F11",
    F12 "F12",
    F13 "F13",
    F14 "F14",
    F15 "F15",
    F16 "F16",
    F17 "F17",
    F18 "F18",
    F19 "F19",
    F20 "F20",
    F21 "F21",
    F22 "F22",
    F23 "F23",
    F24 "F24",
    F25 "F25",
    F26 "F26",
    F27 "F27",
    F28 "F28",
    F29 "F29",
    F30 "F30",
    F31 "F31",
    F32 "F32",
    F33 "F33",
    F34 "F34",
    F35 "F35",
}

impl Key {
    pub fn symbol_or_name(self) -> &'static str {
        self.sign().unwrap_or(self.name())
    }
}

/// What is held with a key or a button. `command` is the one for commands, which is Ctrl here.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Modifiers {
    pub alt: bool,
    pub ctrl: bool,
    pub shift: bool,
    pub command: bool,
}

impl Modifiers {
    pub const NONE: Modifiers = Modifiers { alt: false, ctrl: false, shift: false, command: false };
    #[cfg(test)]
    pub const ALT: Modifiers = Modifiers { alt: true, ..Modifiers::NONE };
    #[cfg(test)]
    pub const CTRL: Modifiers = Modifiers { ctrl: true, ..Modifiers::NONE };
    pub const SHIFT: Modifiers = Modifiers { shift: true, ..Modifiers::NONE };
    pub const COMMAND: Modifiers = Modifiers { command: true, ..Modifiers::NONE };

    pub fn is_none(&self) -> bool {
        *self == Modifiers::NONE
    }

    pub fn any(&self) -> bool {
        !self.is_none()
    }

    pub fn shift_only(&self) -> bool {
        self.shift && !(self.alt || self.command)
    }
}

impl std::ops::BitOr for Modifiers {
    type Output = Modifiers;

    fn bitor(self, o: Modifiers) -> Modifiers {
        Modifiers { alt: self.alt | o.alt, ctrl: self.ctrl | o.ctrl, shift: self.shift | o.shift, command: self.command | o.command }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Shortcuts are kept by these names, and the C library gets the numbers.
    #[test]
    fn named_as_in_egui() {
        assert_eq!(Key::ALL.len(), egui::Key::ALL.len());
        for &k in egui::Key::ALL {
            let own = Key::from_name(k.name()).unwrap();
            assert_eq!((own.name(), own.symbol_or_name(), own as u32, format!("{own:?}")), (k.name(), k.symbol_or_name(), k as u32, format!("{k:?}")));
            assert_eq!(Key::from_name(k.symbol_or_name()), Some(own));
        }
        for name in ["⏷", "ArrowDown", "Return", "Esc", " ", "Help", "-", "−", "Equal", "NumpadEqual", "Backquote", "Grave", "'", "Digit7", "Numpad3", "a", "Z", "F35", "F36", "", "left", "é"] {
            assert_eq!(Key::from_name(name).map(|k| k.name()), egui::Key::from_name(name).map(|k| k.name()), "{name}");
        }
    }
}
