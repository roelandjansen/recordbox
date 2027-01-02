//! Controllers with the stand-in for the system's MIDI ports (c/tests/fake_seq.c), which most computers that build this
//! need: the tests here that are marked run with it, in a process of their own.

use crate::c_midi_ports;
use crate::midi::Hub;
use std::ffi::{c_char, c_int, CString};
use std::sync::Arc;
use std::time::Duration;

/// A function of the stand-in.
fn stand_in<F: Copy>(name: &str) -> F {
    let name = CString::new(name).unwrap();
    unsafe {
        let f = libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr());
        assert!(!f.is_null());
        std::mem::transmute_copy(&f)
    }
}

fn card(name: &str, ports: &str) -> c_int {
    let (name, ports) = (CString::new(name).unwrap(), CString::new(ports).unwrap());
    unsafe { stand_in::<unsafe extern "C" fn(*const c_char, *const c_char) -> c_int>("fake_seq_card")(name.as_ptr(), ports.as_ptr()) }
}

fn unplug(card: c_int) {
    unsafe { stand_in::<unsafe extern "C" fn(c_int)>("fake_seq_unplug")(card) }
}

#[test]
fn controllers_work_on_the_stand_in() {
    let c = concat!(env!("CARGO_MANIFEST_DIR"), "/../c");
    let dir = tempfile::tempdir().unwrap();
    let lib = dir.path().join("fake_seq.so");
    let made = std::process::Command::new("make").args(["-s", "-C", c, "build/fake_seq.so"]).arg(format!("B={}", dir.path().display())).arg(&lib).output().unwrap();
    assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
    for test in [
        "midi_ports_test::controllers_are_found",
        "midi::tests::a_virtual_controller_plays_a_deck_moves_the_mixer_and_gets_its_leds",
        "midi_universal::tests::two_devices_at_once_with_their_own_mappings",
    ] {
        let out = std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact", test, "--include-ignored", "--nocapture"]).env("LD_PRELOAD", &lib).output().unwrap();
        let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        assert!(out.status.success() && said.contains("1 passed") && !said.contains("skipped"), "{test}: {said}");
    }
}

#[test]
#[ignore = "run by controllers_work_on_the_stand_in"]
fn controllers_are_found() {
    let dir = tempfile::tempdir().unwrap();
    let user = dir.path().join("MidiMappings");
    std::fs::create_dir(&user).unwrap();
    // What the app made before, when the controller had other numbers
    let row = "PlayPause,PlayPause,Button,,900B,,,,,,,,,Fast;,\r\n";
    let old = user.join("DDJ-400:DDJ-400 MIDI 1 24:0.midi.csv");
    std::fs::write(&old, format!("@file,1,DDJ-400:DDJ-400 MIDI 1 24:0\r\n{row}")).unwrap();
    std::fs::write(user.join("DDJ-400:DDJ-400 MIDI 1 28:0.midi.csv"), "@file,1,DDJ-400:DDJ-400 MIDI 1 28:0\r\n").unwrap();

    let first = card("DDJ-400", "DDJ-400 MIDI 1");
    let (hub, _rx) = Hub::new(std::array::from_fn(|_| Arc::new(parking_lot::Mutex::new(Default::default()))), user.clone());
    let names = || {
        hub.scan();
        hub.devices.lock().iter().map(|d| (d.name.clone(), d.has_output)).collect::<Vec<_>>()
    };
    let one = vec![("DDJ-400".to_string(), true)];
    // Not our own ends, nor "Midi Through"; also not at the second look
    assert_eq!((names(), names()), (one.clone(), one.clone()));
    assert_eq!(std::fs::read_to_string(user.join("DDJ-400.midi.csv")).unwrap(), format!("@file,1,DDJ-400\r\n{row}"));
    assert!(old.exists());
    assert_eq!(hub.devices.lock()[0].map.lock().inputs.iter().flatten().count(), 1);

    // Pulled out and put back between two looks: the same number, but another connection
    let before = hub.devices.lock()[0].clone();
    unplug(first);
    assert_eq!(card("DDJ-400", "DDJ-400 MIDI 1"), first);
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(names(), one);
    assert!(!Arc::ptr_eq(&before, &hub.devices.lock()[0]));

    // Two of a kind; the second keeps its name when the first one goes.
    let second = card("DDJ-400", "DDJ-400 MIDI 1");
    let two = ("DDJ-400 2".to_string(), true);
    assert_eq!(names(), [one[0].clone(), two.clone()]);
    unplug(first);
    assert_eq!((names(), names()), (vec![two.clone()], vec![two]));
    unplug(second);
    assert_eq!(names(), []);
    assert!(c_midi_ports::sources().unwrap().is_empty());
}
