//! Playing sound: connecting code for `c/src/sound_out.h`.

use crate::export::c_api::{buf_free, Buf};
use std::ffi::{c_char, c_void, CString};
use std::mem::zeroed;
use std::ptr::null;

#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct SoundOutOffer {
    pub rate: u32,
    pub rates: [u32; 6],
    pub rate_count: u32,
    pub channels: u32,
    pub buffer_least: u32,
    pub buffer_most: u32,
}

/// How a sound card was opened.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct SoundOutForm {
    pub rate: u32,
    pub channels: u32,
    pub buffer: u32,
    pub bits: u32,
}

#[repr(C)]
struct Raw {
    _private: [u8; 0],
}

extern "C" {
    fn sound_out_names(out: *mut Buf);
    fn sound_out_ask(name: *const c_char, offer: *mut SoundOutOffer, error: *mut Buf) -> bool;
    fn sound_out_open(name: *const c_char, rate: u32, buffer: u32, form: *mut SoundOutForm, offer: *mut SoundOutOffer, error: *mut Buf) -> *mut Raw;
    fn sound_out_start(o: *mut Raw, fill: unsafe extern "C" fn(*mut c_void, *mut f32, usize), context: *mut c_void) -> bool;
    fn sound_out_lost(o: *const Raw) -> bool;
    fn sound_out_close(o: *mut Raw);
}

/// What C adds to a buffer, with what it gives.
fn with_text<R>(f: impl FnOnce(*mut Buf) -> R) -> (R, String) {
    // SAFETY: a buffer of zeros is an empty one; its bytes are copied before it is freed.
    unsafe {
        let mut b: Buf = zeroed();
        let r = f(&mut b);
        let s = if b.len == 0 { String::new() } else { String::from_utf8_lossy(std::slice::from_raw_parts(b.data, b.len)).into_owned() };
        buf_free(&mut b);
        (r, s)
    }
}

/// None is the sound card that the system uses. (ALSA has no names with a NUL.)
fn c_name(name: Option<&str>) -> Option<CString> {
    name.map(|n| CString::new(n).unwrap_or_default())
}

/// The names of the sound cards that can play. This can take long, and with some sound cards forever.
pub fn names() -> Vec<String> {
    with_text(|b| unsafe { sound_out_names(b) }).1.split('\0').filter(|n| !n.is_empty()).map(str::to_string).collect()
}

/// What the sound card that was opened last can do: some cannot be asked while they are in use, also when that is by us.
static OPENED: parking_lot::Mutex<Option<(Option<String>, SoundOutOffer)>> = parking_lot::Mutex::new(None);

/// What a sound card can do. This can take long too.
pub fn ask(name: Option<&str>) -> Result<SoundOutOffer, String> {
    let wanted = c_name(name);
    let mut offer = SoundOutOffer::default();
    // SAFETY: the name is there during the call.
    let (done, error) = with_text(|b| unsafe { sound_out_ask(wanted.as_ref().map_or(null(), |n| n.as_ptr()), &mut offer, b) });
    if done {
        return Ok(offer);
    }
    OPENED.lock().as_ref().filter(|o| o.0.as_deref() == name).map(|o| o.1).ok_or(error)
}

type Fill = Box<dyn FnMut(&mut [f32]) + Send>;

/// A sound card that plays, until this is dropped.
pub struct SoundOut {
    raw: *mut Raw,
    /// What C calls with. It stays in its place.
    context: *mut (Fill, usize),
    pub form: SoundOutForm,
}

// SAFETY: C has a thread of its own for the sound; the other calls come from one thread at a time.
unsafe impl Send for SoundOut {}

unsafe extern "C" fn fill(context: *mut c_void, out: *mut f32, frames: usize) {
    let (fill, channels) = &mut *context.cast::<(Fill, usize)>();
    let out = std::slice::from_raw_parts_mut(out, frames * *channels);
    // (A panic may not go through C. The sound then goes on with silence.)
    if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| fill(&mut *out))).is_err() {
        out.fill(0.0);
    }
}

impl SoundOut {
    /// Opens a sound card. `rate` and `buffer` (in frames) are for when it has them; 0 is its usual one. `make` gets how it was
    /// opened, and gives what fills the frames, which have a number for each channel.
    pub fn open<F: FnMut(&mut [f32]) + Send + 'static>(name: Option<&str>, rate: u32, buffer: u32, make: impl FnOnce(SoundOutForm) -> F) -> Result<SoundOut, String> {
        let wanted = c_name(name);
        let mut form = SoundOutForm::default();
        let mut offer = SoundOutOffer::default();
        // SAFETY: the name is there during the call.
        let (raw, error) = with_text(|b| unsafe { sound_out_open(wanted.as_ref().map_or(null(), |n| n.as_ptr()), rate, buffer, &mut form, &mut offer, b) });
        if raw.is_null() {
            return Err(error);
        }
        *OPENED.lock() = Some((name.map(str::to_string), offer));
        let context = Box::into_raw(Box::new((Box::new(make(form)) as Fill, form.channels as usize)));
        let out = SoundOut { raw, context, form };
        // SAFETY: the context is there until C is done with it, see `drop`.
        if unsafe { sound_out_start(raw, fill, context.cast()) } { Ok(out) } else { Err("the sound cannot be started".to_string()) }
    }

    /// It stopped working, such as when it was unplugged.
    pub fn lost(&self) -> bool {
        // SAFETY: it is there until it is dropped.
        unsafe { sound_out_lost(self.raw) }
    }
}

impl Drop for SoundOut {
    fn drop(&mut self) {
        // SAFETY: after the first call nothing uses the context any more.
        unsafe {
            sound_out_close(self.raw);
            drop(Box::from_raw(self.context));
        }
    }
}

/// How cpal did it, to compare with: what it finds in the sound cards of this computer, if it has any.
#[cfg(test)]
mod tests {
    use super::*;

    const CARDS: &str = "defaults.namehint.extended on\n\
        pcm.null { type null hint { show on description \"nothing\" } }\n\
        pcm.default { type file slave.pcm null file \"FILE\" format raw hint { show on description \"a file\" } }\n\
        pcm.old { type linear slave { pcm null format S16_LE } hint { show on description \"no float\" } }\n\
        pcm.four { type multi slaves { a { pcm null channels 4 } } bindings { 0 { slave a channel 0 } 1 { slave a channel 1 } 2 { slave a channel 2 } 3 { slave a channel 3 } } hint { show on description \"four\" } }\n";

    /// In a process of its own, as ALSA reads its settings once.
    #[test]
    fn sound_cards_are_used_as_before() {
        let tmp = tempfile::tempdir().unwrap();
        let conf = tmp.path().join("asound.conf");
        std::fs::write(&conf, CARDS.replace("FILE", tmp.path().join("sound").to_str().unwrap())).unwrap();
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "c_sound_out::tests::child", "--ignored", "--nocapture"])
            .env("ALSA_CONFIG_PATH", &conf)
            .env("SOUND_OUT_CHILD", "1")
            .output()
            .unwrap();
        assert!(out.status.success() && String::from_utf8_lossy(&out.stdout).contains("1 passed"), "{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    }

    #[test]
    #[ignore = "run by sound_cards_are_used_as_before"]
    fn child() {
        use cpal::traits::{DeviceTrait, HostTrait};
        if std::env::var_os("SOUND_OUT_CHILD").is_none() {
            return;
        }
        let devices: Vec<cpal::Device> = cpal::default_host().output_devices().unwrap().collect();
        let mut old: Vec<String> = devices.iter().map(|d| d.name().unwrap()).collect();
        let mut new = names();
        old.sort();
        new.sort();
        assert!(old == new && new.len() == 3, "{old:?} {new:?}");
        for d in &devices {
            let name = d.name().unwrap();
            let c = d.default_output_config().unwrap();
            let offer = ask(Some(&name)).unwrap();
            assert_eq!((offer.rate, offer.channels), (c.sample_rate().0, c.channels() as u32), "{name}");
            // (Rates in between are not of use here.)
            assert_eq!(offer.rates[..offer.rate_count as usize], crate::prefs_ext::COMMON_RATES, "{name}");
            let cpal::SupportedBufferSize::Range { min, max } = *c.buffer_size() else { panic!() };
            assert!(offer.buffer_least <= 64.max(min) && offer.buffer_most >= 2048.min(max), "{name}: {offer:?}, {min} {max}");
        }
        // What is played arrives.
        let heard = std::sync::Arc::new(parking_lot::Mutex::new(0usize));
        let h = heard.clone();
        let o = SoundOut::open(None, 48000, 1024, move |form| {
            assert_eq!((form.rate, form.channels, form.buffer, form.bits), (48000, 2, 1024, 32));
            move |out: &mut [f32]| {
                let mut h = h.lock();
                out.iter_mut().enumerate().for_each(|(i, s)| *s = ((*h + i) % 1000) as f32 / 1000.0);
                *h += out.len();
            }
        })
        .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert!(!o.lost());
        drop(o);
        let conf = std::path::PathBuf::from(std::env::var_os("ALSA_CONFIG_PATH").unwrap());
        let bytes = std::fs::read(conf.with_file_name("sound")).unwrap();
        let wrong = bytes.chunks_exact(4).enumerate().take(20_000).filter(|(i, b)| f32::from_le_bytes((*b).try_into().unwrap()) != (i % 1000) as f32 / 1000.0).count();
        assert!(*heard.lock() > 20_000 && bytes.len() > 80_000 && wrong == 0, "{wrong}");
        // A panic does not end the program.
        drop(SoundOut::open(Some("four"), 0, 0, |_| |_: &mut [f32]| panic!("on purpose")).unwrap());
        assert!(SoundOut::open(Some("nobody"), 0, 0, |_| |_: &mut [f32]| ()).is_err());
    }
}
