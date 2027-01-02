pub mod anlz;
mod c_anlz;
pub(crate) mod beat_grid;
pub(crate) mod c_api;
mod c_drive;
mod c_export;
mod c_notes;
pub(crate) mod c_tags;
pub mod device_import;
pub mod device_library;
pub mod hotcue_bank;
pub mod files;
#[cfg(test)]
mod hash_test;
#[cfg(test)]
mod spell_test;
#[cfg(test)]
pub mod names; // as it was before the C library
pub mod settings;
pub mod settings_fields;
pub mod usb;
#[cfg(test)]
mod usb_test;
#[cfg(test)]
mod fixtures;
#[cfg(test)]
mod usb_grid_test;
#[cfg(test)]
mod usb_fix_test;
#[cfg(test)]
mod device_feature_test;
#[cfg(test)]
mod anlz_compare;
#[cfg(test)]
mod wave_fit;
#[cfg(test)]
mod xml_compare;

// How the app read and changed drives before it used the C library: the tests compare with it, and
// make drives with it that have something special on them.
#[cfg(test)]
#[allow(dead_code)]
#[path = "../../../c/tests/rustref/src/old_drive.rs"]
mod old_drive;
#[cfg(test)]
#[allow(dead_code)]
#[path = "../../../c/tests/rustref/src/old_library.rs"]
mod old_library;
#[cfg(test)]
#[allow(dead_code)]
#[path = "../../../c/tests/rustref/src/pdb.rs"]
mod pdb;
#[cfg(test)]
#[allow(dead_code)]
#[path = "../../../c/tests/rustref/src/old_anlz.rs"]
pub(crate) mod old_anlz;
