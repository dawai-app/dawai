//! The Mac's own sound devices. This is the only file that touches them, and no check outside a Mac looks inside it. So
//! it's kept thin: whatever can be decided elsewhere is.
use crate::callback::Callback;
use crate::counts::Counts;
use crate::keeper::{Device, Devices};
use coreaudio::Error;
use coreaudio::audio_unit::audio_format::LinearPcmFlags;
use coreaudio::audio_unit::macos_helpers::get_default_device_id;
use coreaudio::audio_unit::render_callback::{Args, data::Interleaved};
use coreaudio::audio_unit::{AudioUnit, Element, IOType, SampleFormat, Scope, StreamFormat};
use objc2_core_audio::*;
use std::ffi::c_void;
use std::ptr::{NonNull, null};
use std::sync::Arc;

/// How many samples the device is asked to ask for at a time. That's a wish: it may ask for any number.
const SAMPLES: u32 = 128;
/// Apple's kAudioOutputUnitProperty_CurrentDevice: which device a unit plays on. It's this program's own choice.
const CURRENT_DEVICE: u32 = 2000;

pub struct CoreAudio(());

impl CoreAudio {
    pub fn new() -> Result<CoreAudio, String> {
        // Core Audio learns of a new device or rate on the program's main loop, unless it's told to use a thread of its
        // own. A program without that loop would be told the old ones for ever.
        let own_thread: *const c_void = null();
        let address = whole(kAudioHardwarePropertyRunLoop);
        // SAFETY: the address and the value live until it returns, and the size is the value's.
        let said = unsafe {
            AudioObjectSetPropertyData(
                kAudioObjectSystemObject as AudioObjectID,
                NonNull::from(&address),
                0,
                null(),
                size_of::<*const c_void>() as u32,
                NonNull::from(&own_thread).cast(),
            )
        };
        Error::from_os_status(said).map_err(|e| format!("Core Audio didn't start: {e}"))?;
        Ok(CoreAudio(()))
    }
}

impl Devices for CoreAudio {
    type Playing = Playing;

    fn current(&mut self) -> Option<Device> {
        let id = get_default_device_id(false).filter(|id| *id != kAudioObjectUnknown)?;
        let rate = rate(id).filter(|rate| *rate >= 1.0)?;
        Some(Device {
            id,
            rate: rate.round() as u32,
        })
    }

    fn open(&mut self, device: Device, callback: Callback) -> Result<Playing, String> {
        let open = open(device, callback);
        open.map_err(|e| format!("The sound device couldn't be opened: {e}"))
    }
}

/// The device's samples a second.
fn rate(id: AudioDeviceID) -> Option<f64> {
    let address = whole(kAudioDevicePropertyNominalSampleRate);
    let mut rate = 0.0_f64;
    let mut size = size_of::<f64>() as u32;
    // SAFETY: all three live until it returns, and the size is the value's.
    let said = unsafe {
        AudioObjectGetPropertyData(
            id,
            NonNull::from(&address),
            0,
            null(),
            NonNull::from(&mut size),
            NonNull::from(&mut rate).cast(),
        )
    };
    (said == 0).then_some(rate)
}

fn open(device: Device, mut callback: Callback) -> Result<Playing, Error> {
    // This kind stays on the device it's given. The crate's own helper makes one that follows the Mac to another device
    // by itself, so a song played aloud would go on there without fading in.
    let mut unit = AudioUnit::new_uninitialized(IOType::HalOutput)?;
    unit.set_property(
        CURRENT_DEVICE,
        Scope::Global,
        Element::Output,
        Some(&device.id),
    )?;
    // What the device has. What we give is set on our side of the unit, which turns one into the other.
    let has = unit.stream_format(Scope::Output, Element::Output)?;
    let give = StreamFormat {
        sample_rate: device.rate as f64,
        sample_format: SampleFormat::F32,
        flags: LinearPcmFlags::IS_FLOAT | LinearPcmFlags::IS_PACKED,
        channels: has.channels.clamp(1, 2),
    };
    unit.set_stream_format(give, Scope::Input, Element::Output)?;
    // Each program has its own. If the device can't, what it does instead is fine.
    let size = kAudioDevicePropertyBufferFrameSize;
    let _ = unit.set_property(size, Scope::Global, Element::Output, Some(&SAMPLES));
    let overloads = Overloads::count(device.id, callback.counts());
    unit.set_render_callback(move |args: Args<Interleaved<f32>>| {
        const COUNTS_SAMPLES: u32 = 1; // kAudioTimeStampSampleTimeValid
        let at = args.time_stamp;
        let clock = (at.mFlags.0 & COUNTS_SAMPLES != 0).then_some(at.mSampleTime);
        callback.fill(args.data.buffer, args.data.channels, clock);
        Ok(())
    })?;
    unit.initialize()?;
    unit.start()?;
    Ok(Playing {
        _unit: unit,
        _overloads: overloads,
    })
}

/// Dropping the unit stops it, and then frees the callback.
pub struct Playing {
    _unit: AudioUnit,
    _overloads: Overloads,
}

/// Counts each time the Mac says that sound didn't come in time.
struct Overloads {
    device: AudioDeviceID,
    counts: *mut c_void,
}

impl Overloads {
    fn count(device: AudioDeviceID, counts: Arc<Counts>) -> Overloads {
        // This share of the counts is never given back: the Mac may still be calling as the listener is taken away.
        // That's about a hundred bytes for each song, however often a device is opened for it.
        let counts = Arc::into_raw(counts) as *mut c_void;
        let address = whole(kAudioDeviceProcessorOverload);
        // SAFETY: the address lives until it returns, and the counts for ever.
        let said = unsafe {
            AudioObjectAddPropertyListener(device, NonNull::from(&address), Some(overload), counts)
        };
        // SAFETY: the same.
        unsafe { &*counts.cast::<Counts>() }.tells_of_overloads(said == 0);
        Overloads { device, counts }
    }
}

impl Drop for Overloads {
    fn drop(&mut self) {
        let address = whole(kAudioDeviceProcessorOverload);
        // SAFETY: as when it was added. If the device has gone, so has the listener.
        unsafe {
            AudioObjectRemovePropertyListener(
                self.device,
                NonNull::from(&address),
                Some(overload),
                self.counts,
            );
        }
    }
}

/// May be called on the audio thread.
unsafe extern "C-unwind" fn overload(
    _: AudioObjectID,
    _: u32,
    _: NonNull<AudioObjectPropertyAddress>,
    counts: *mut c_void,
) -> i32 {
    // SAFETY: it's the share of the counts that `Overloads::count` keeps for ever.
    unsafe { &*counts.cast::<Counts>() }.overload();
    0
}

/// A property of the whole of something, not of one of its channels.
fn whole(property: AudioObjectPropertySelector) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress {
        mSelector: property,
        mScope: kAudioObjectPropertyScopeGlobal,
        mElement: kAudioObjectPropertyElementMain,
    }
}
