use std::ffi::c_char;
use std::os::raw::c_void;
use std::ptr::null;
use std::{mem, ptr};

use crate::platform::macos::device::StereoChannels;
use anyhow::Result;
use anyhow::bail;
use core_foundation::array::{
    CFArrayAppendValue, CFArrayCreateMutable, CFMutableArrayRef, kCFTypeArrayCallBacks,
};
use core_foundation::base::{CFRelease, CFType, TCFType, ToVoid, UInt32, kCFAllocatorDefault};
use core_foundation::boolean::CFBoolean;
use core_foundation::dictionary::{CFDictionary, CFMutableDictionary, CFMutableDictionaryRef};
use core_foundation::number::CFNumber;
use core_foundation::string::{CFString, CFStringRef};
use coreaudio_sys::{
    AudioDeviceID, AudioObjectGetPropertyData, AudioObjectGetPropertyDataSize, AudioObjectID,
    AudioObjectPropertyAddress, AudioObjectSetPropertyData, AudioValueTranslation, KERN_SUCCESS,
    kAudioAggregateDevicePropertyFullSubDeviceList, kAudioDevicePropertyDeviceUID,
    kAudioDevicePropertyPreferredChannelsForStereo, kAudioDevicePropertyTransportType,
    kAudioDeviceTransportTypeUSB, kAudioHardwareNoError, kAudioHardwarePropertyDevices,
    kAudioHardwarePropertyPlugInForBundleID, kAudioObjectPropertyElementMaster,
    kAudioObjectPropertyManufacturer, kAudioObjectPropertyName, kAudioObjectPropertyScopeGlobal,
    kAudioObjectPropertyScopeInput, kAudioObjectPropertyScopeOutput, kAudioObjectSystemObject,
    kAudioObjectUnknown, kAudioPlugInCreateAggregateDevice, kAudioPlugInDestroyAggregateDevice,
};
use goxlr_usb::{PID_GOXLR_FULL, PID_GOXLR_MINI, VID_GOXLR};
use io_kit_sys::types::{io_iterator_t, io_object_t};
use io_kit_sys::{
    IOIteratorNext, IOObjectRelease, IORegistryEntryCreateCFProperties,
    IOServiceGetMatchingServices, IOServiceMatching, kIOMasterPortDefault,
};

struct IoObjectGuard(io_object_t);

impl Drop for IoObjectGuard {
    fn drop(&mut self) {
        if self.0 != 0 {
            unsafe {
                IOObjectRelease(self.0);
            }
        }
    }
}

const CORE_AUDIO_UID: &str = "com.apple.audio.CoreAudio";
const AGGREGATE_PREFIX: &str = "GoXLR-Utility::Aggregate";
const LEGACY_PREFIX: &str = "com.adecorp.goxlr";

pub struct CoreAudioDevice {
    display_name: String,
    pub(crate) uid: String,
}

pub fn get_id_for_uid(uid: &str) -> anyhow::Result<AudioObjectID> {
    let properties = AudioObjectPropertyAddress {
        mSelector: kAudioHardwarePropertyPlugInForBundleID,
        mScope: kAudioObjectPropertyScopeGlobal,
        mElement: kAudioObjectPropertyElementMaster,
    };

    let mut size = 0u32;
    let status = unsafe {
        AudioObjectGetPropertyDataSize(
            kAudioObjectSystemObject,
            &properties,
            0,
            ptr::null(),
            &mut size,
        )
    };
    if status != kAudioHardwareNoError as i32 {
        bail!("Error Lookup up Bundle ID: {}", status);
    }

    if size == 0 {
        bail!("CoreAudio returned zero property size for bundle lookup");
    }

    let mut plugin_id = kAudioObjectUnknown;
    let plugin_ref = CFString::new(uid);

    let mut translation_value = AudioValueTranslation {
        mInputData: &plugin_ref as *const CFString as *mut c_void,
        mInputDataSize: mem::size_of::<CFString>() as u32,
        mOutputData: &mut plugin_id as *mut AudioObjectID as *mut c_void,
        mOutputDataSize: mem::size_of::<AudioObjectID>() as u32,
    };

    let status = unsafe {
        AudioObjectGetPropertyData(
            kAudioObjectSystemObject,
            &properties,
            0,
            ptr::null(),
            &mut size,
            (&mut translation_value as *mut AudioValueTranslation).cast(),
        )
    };

    if status != kAudioHardwareNoError as i32 {
        bail!("Error Fetching CoreAudio Plugin: {}", status);
    }
    Ok(plugin_id)
}

pub fn get_uid_for_id(id: AudioObjectID) -> anyhow::Result<String> {
    read_core_audio_string(id, kAudioDevicePropertyDeviceUID)
}

pub fn create_aggregate_device(channel: String, device: &CoreAudioDevice) -> Result<AudioDeviceID> {
    let core_audio_id = get_id_for_uid(CORE_AUDIO_UID)?;

    let properties = AudioObjectPropertyAddress {
        mSelector: kAudioPlugInCreateAggregateDevice,
        mScope: kAudioObjectPropertyScopeGlobal,
        mElement: kAudioObjectPropertyElementMaster,
    };

    // I should probably have a method for this..
    let mut size = 0u32;
    let status = unsafe {
        AudioObjectGetPropertyDataSize(
            core_audio_id,
            &properties,
            0,
            ptr::null(),
            &size as *const _ as *mut _,
        )
    };
    if status != kAudioHardwareNoError as i32 {
        bail!("Create Aggregate Error Getting Size: {}", status);
    }

    // We'll use the UID of the physical device as part of the aggregate's UID
    let uid = format!(
        "{}::{}::{}",
        AGGREGATE_PREFIX,
        device.uid,
        channel.replace(' ', "")
    );

    // Create the Dictionary responsible for building the Aggregate Device..
    let name = format!("{} ({})", channel, device.display_name);
    let dictionary = CFDictionary::from_CFType_pairs(&[
        (
            CFString::new("name").as_CFType(),
            CFString::new(&name).as_CFType(),
        ),
        (
            CFString::new("uid").as_CFType(),
            CFString::new(&uid).as_CFType(),
        ),
        (
            CFString::new("private").as_CFType(),
            CFBoolean::false_value().as_CFType(),
        ),
        (
            CFString::new("stacked").as_CFType(),
            CFBoolean::false_value().as_CFType(),
        ),
    ]);

    let mut device_id = kAudioObjectUnknown;
    let status = unsafe {
        AudioObjectGetPropertyData(
            core_audio_id,
            &properties,
            mem::size_of_val(&dictionary) as UInt32,
            &dictionary as *const _ as *const c_void,
            &mut size as *mut UInt32,
            (&mut device_id as *mut AudioDeviceID).cast(),
        )
    };

    // Bad Property Size - 561211770
    // Illegal Operation - 1852797029

    if status != kAudioHardwareNoError as i32 {
        bail!("Create Aggregate - Unable to Create Device: {}", status);
    }

    if device_id == kAudioObjectUnknown {
        bail!("Create Aggregate - Device broke?")
    }

    Ok(device_id)
}

pub fn destroy_aggregate_device(mut aggregate: AudioDeviceID) -> Result<()> {
    let core_audio_id = get_id_for_uid(CORE_AUDIO_UID)?;

    let properties = AudioObjectPropertyAddress {
        mSelector: kAudioPlugInDestroyAggregateDevice,
        mScope: kAudioObjectPropertyScopeGlobal,
        mElement: kAudioObjectPropertyElementMaster,
    };

    let mut size = mem::size_of::<AudioDeviceID>() as u32;

    let status = unsafe {
        AudioObjectGetPropertyData(
            core_audio_id,
            &properties,
            0,
            null(),
            &mut size,
            (&mut aggregate as *mut AudioDeviceID).cast(),
        )
    };

    if status != kAudioHardwareNoError as i32 {
        bail!("CoreAudio Error: {}", status);
    }

    Ok(())
}

/// Adds a Sub-device to to an aggregate devices, normally the physical GoXLR Device
pub fn add_sub_device(aggregate: AudioDeviceID, uid: String) -> anyhow::Result<()> {
    // Ok, we need to add a sub-device to our aggregate (this is usually our GoXLR)..
    unsafe {
        let sub_device = CFArrayCreateMutable(kCFAllocatorDefault, 0, &kCFTypeArrayCallBacks);
        if sub_device.is_null() {
            bail!("Unable to allocate CoreFoundation sub-device array");
        }
        let cf_uid = CFString::new(&uid);
        CFArrayAppendValue(sub_device, cf_uid.to_void());

        let properties = AudioObjectPropertyAddress {
            mSelector: kAudioAggregateDevicePropertyFullSubDeviceList,
            mScope: kAudioObjectPropertyScopeGlobal,
            mElement: kAudioObjectPropertyElementMaster,
        };

        let size = mem::size_of::<CFMutableArrayRef>();
        let status = AudioObjectSetPropertyData(
            aggregate,
            &properties,
            0,
            ptr::null(),
            size as UInt32,
            &sub_device as *const _ as *const c_void,
        );
        CFRelease(sub_device.cast());

        if status != kAudioHardwareNoError as i32 {
            bail!("Error Executing Add: {}", status);
        }
    }
    Ok(())
}

/// Set's the Aggregates 'active' channels, this is normally the stereo channels for
/// the virtual outputs / inputs
pub fn set_active_channels(
    id: AudioDeviceID,
    input: bool,
    channels: StereoChannels,
) -> anyhow::Result<()> {
    let scope = if input {
        kAudioObjectPropertyScopeInput
    } else {
        kAudioObjectPropertyScopeOutput
    };

    let properties = AudioObjectPropertyAddress {
        mSelector: kAudioDevicePropertyPreferredChannelsForStereo,
        mScope: scope,
        mElement: kAudioObjectPropertyElementMaster,
    };

    let status = unsafe {
        let value: [UInt32; 2] = [channels.left, channels.right];

        let size = mem::size_of::<UInt32>() * 2;
        AudioObjectSetPropertyData(
            id,
            &properties,
            0,
            ptr::null(),
            size as UInt32,
            &value as *const _ as *const c_void,
        )
    };
    if status != kAudioHardwareNoError as i32 {
        bail!("Unable to set preferred stereo channels: {}", status);
    }

    Ok(())
}

pub fn find_all_existing_aggregates() -> Result<Vec<AudioDeviceID>> {
    let device_ids =
        read_core_audio_numbers(kAudioObjectSystemObject, kAudioHardwarePropertyDevices)?;

    let mut device_list = Vec::new();
    for device in device_ids {
        if let Ok(uid) = get_uid_for_id(device)
            && (uid.starts_with(AGGREGATE_PREFIX) || uid.starts_with(LEGACY_PREFIX))
        {
            device_list.push(device);
        }
    }

    Ok(device_list)
}

/*
    This function iterates over all the present CoreAudio devices, and attempts to match
    their VID/PID to a physical GoXLR device. If found, returns the device's UID and it's
    display name according to MacOS.
*/
pub fn get_goxlr_devices() -> Result<Vec<CoreAudioDevice>> {
    let mut devices: Vec<CoreAudioDevice> = Vec::new();

    let mut iterator = mem::MaybeUninit::<io_iterator_t>::uninit();
    let matcher = unsafe { IOServiceMatching(c"IOAudioEngine".as_ptr() as *const c_char) };
    let status = unsafe {
        IOServiceGetMatchingServices(kIOMasterPortDefault, matcher, iterator.as_mut_ptr())
    };

    if status != KERN_SUCCESS as i32 {
        bail!("Failed to Get Matching Service: {}", status);
    }
    let iterator = IoObjectGuard(unsafe { iterator.assume_init() });

    let vid_key = CFString::new("idVendor");
    let pid_key = CFString::new("idProduct");
    let uid_key = CFString::new("IOAudioEngineGlobalUniqueID");
    let dsc_key = CFString::new("IOAudioEngineDescription");

    loop {
        let service = unsafe { IOIteratorNext(iterator.0) };
        if service == 0 {
            break;
        }
        let _service_guard = IoObjectGuard(service);

        // Pull the properties for this device, checking return status to avoid uninit UB
        // when a USB device disappears mid-scan (e.g. KVM unplug).
        let mut dictionary = mem::MaybeUninit::<CFMutableDictionaryRef>::uninit();
        let prop_status = unsafe {
            IORegistryEntryCreateCFProperties(
                service,
                dictionary.as_mut_ptr(),
                kCFAllocatorDefault,
                0,
            )
        };
        if prop_status != KERN_SUCCESS as i32 {
            continue;
        }
        let dict_ptr = unsafe { dictionary.assume_init() };
        if dict_ptr.is_null() {
            continue;
        }
        // IORegistryEntryCreateCFProperties follows the Create Rule (caller owns the dictionary).
        let properties: CFDictionary<CFString, CFType> =
            unsafe { CFMutableDictionary::wrap_under_create_rule(dict_ptr).to_immutable() };

        let Some(vid_val) = properties
            .find(&vid_key)
            .and_then(|v| v.downcast::<CFNumber>())
            .and_then(|n| n.to_i32())
        else {
            continue;
        };
        if vid_val != VID_GOXLR as i32 {
            continue;
        }

        let Some(pid_val) = properties
            .find(&pid_key)
            .and_then(|v| v.downcast::<CFNumber>())
            .and_then(|n| n.to_i32())
        else {
            continue;
        };
        if pid_val != PID_GOXLR_FULL as i32 && pid_val != PID_GOXLR_MINI as i32 {
            continue;
        }

        let Some(uid_val) = properties
            .find(&uid_key)
            .and_then(|v| v.downcast::<CFString>())
        else {
            continue;
        };
        let Some(description) = properties
            .find(&dsc_key)
            .and_then(|v| v.downcast::<CFString>())
        else {
            continue;
        };

        devices.push(CoreAudioDevice {
            display_name: description.to_string(),
            uid: uid_val.to_string(),
        });
    }

    // macOS Tahoe's user-space USB audio driver does not publish IOAudioEngine
    // services. Keep the existing VID/PID discovery for older drivers.
    if devices.is_empty() {
        return get_goxlr_core_audio_devices();
    }
    Ok(devices)
}

fn is_physical_goxlr(transport: u32, name: &str, manufacturer: &str, uid: &str) -> bool {
    if transport != kAudioDeviceTransportTypeUSB
        || uid.starts_with(AGGREGATE_PREFIX)
        || uid.starts_with(LEGACY_PREFIX)
    {
        return false;
    }
    let model_matches = matches!(name, "GoXLR" | "GoXLR Mini");
    let usb_uid_matches = [
        "AppleUSBAudioEngine:TC-Helicon:GoXLR:",
        "AppleUSBAudioEngine:TC-Helicon:GoXLR Mini:",
    ]
    .iter()
    .any(|prefix| {
        uid.strip_prefix(prefix)
            .is_some_and(|suffix| !suffix.is_empty())
    });
    (model_matches && manufacturer == "TC-Helicon") || usb_uid_matches
}

fn core_audio_address(selector: u32) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress {
        mSelector: selector,
        mScope: kAudioObjectPropertyScopeGlobal,
        mElement: kAudioObjectPropertyElementMaster,
    }
}

fn read_core_audio_numbers(id: AudioObjectID, selector: u32) -> Result<Vec<u32>> {
    let address = core_audio_address(selector);
    let mut size = 0u32;
    let status = unsafe { AudioObjectGetPropertyDataSize(id, &address, 0, null(), &mut size) };
    if status != kAudioHardwareNoError as i32 || !size.is_multiple_of(4) {
        bail!("CoreAudio property size error: {status}, size {size}");
    }
    if size == 0 {
        return Ok(Vec::new());
    }
    let capacity_bytes = size;
    let mut values = vec![0u32; size as usize / mem::size_of::<u32>()];
    let status = unsafe {
        AudioObjectGetPropertyData(
            id,
            &address,
            0,
            null(),
            &mut size,
            values.as_mut_ptr().cast(),
        )
    };
    if status != kAudioHardwareNoError as i32 || size > capacity_bytes || !size.is_multiple_of(4) {
        bail!("CoreAudio property read error: {status}, size {size}");
    }
    // The device list can shrink between the size and data reads.
    values.truncate(size as usize / mem::size_of::<u32>());
    Ok(values)
}

fn read_core_audio_string(id: AudioObjectID, selector: u32) -> Result<String> {
    let address = core_audio_address(selector);
    let mut value: CFStringRef = null();
    let mut size = mem::size_of::<CFStringRef>() as u32;
    let status = unsafe {
        AudioObjectGetPropertyData(
            id,
            &address,
            0,
            null(),
            &mut size,
            (&mut value as *mut CFStringRef).cast(),
        )
    };
    if status != kAudioHardwareNoError as i32 || value.is_null() {
        bail!("CoreAudio string property read error: {status}");
    }
    // CoreAudio transfers ownership of UID/name/manufacturer CFStrings to the caller.
    let value = unsafe { CFString::wrap_under_create_rule(value) };
    if size as usize != mem::size_of::<CFStringRef>() {
        bail!("CoreAudio string property size error: {size}");
    }
    Ok(value.to_string())
}

fn get_goxlr_core_audio_devices() -> Result<Vec<CoreAudioDevice>> {
    let ids = read_core_audio_numbers(kAudioObjectSystemObject, kAudioHardwarePropertyDevices)?;
    let mut devices = Vec::new();
    for id in ids {
        let Ok(transport) = read_core_audio_numbers(id, kAudioDevicePropertyTransportType) else {
            continue; // Devices may disappear while the list is being read.
        };
        if transport.as_slice() != [kAudioDeviceTransportTypeUSB] {
            continue;
        }
        let Ok(uid) = read_core_audio_string(id, kAudioDevicePropertyDeviceUID) else {
            continue;
        };
        let Ok(name) = read_core_audio_string(id, kAudioObjectPropertyName) else {
            continue;
        };
        let manufacturer =
            read_core_audio_string(id, kAudioObjectPropertyManufacturer).unwrap_or_default();
        if is_physical_goxlr(transport[0], &name, &manufacturer, &uid) {
            devices.push(CoreAudioDevice {
                display_name: name,
                uid,
            });
        }
    }
    Ok(devices)
}

#[cfg(test)]
mod tahoe_tests {
    use super::*;

    #[test]
    fn accepts_only_full_and_mini_with_verified_usb_identity() {
        for model in ["GoXLR", "GoXLR Mini"] {
            assert!(is_physical_goxlr(
                kAudioDeviceTransportTypeUSB,
                model,
                "TC-Helicon",
                "opaque-uid"
            ));
            let uid = format!("AppleUSBAudioEngine:TC-Helicon:{model}:1234000:1,2");
            assert!(is_physical_goxlr(
                kAudioDeviceTransportTypeUSB,
                "renamed device",
                "",
                &uid
            ));
            assert!(!is_physical_goxlr(0, model, "TC-Helicon", &uid));
            assert!(!is_physical_goxlr(
                kAudioDeviceTransportTypeUSB,
                model,
                "Other vendor",
                "opaque-uid"
            ));
        }
    }

    #[test]
    fn rejects_aggregates_and_similar_names() {
        for uid in [
            "GoXLR-Utility::Aggregate::x::System",
            "com.adecorp.goxlr.system",
        ] {
            assert!(!is_physical_goxlr(
                kAudioDeviceTransportTypeUSB,
                "GoXLR",
                "TC-Helicon",
                uid
            ));
        }
        for model in ["GoXLR Virtual", "GoXLR Miniature", "Not GoXLR"] {
            let uid = format!("AppleUSBAudioEngine:TC-Helicon:{model}:1234000:1,2");
            assert!(!is_physical_goxlr(
                kAudioDeviceTransportTypeUSB,
                model,
                "TC-Helicon",
                &uid
            ));
        }
        assert!(!is_physical_goxlr(
            kAudioDeviceTransportTypeUSB,
            "Other",
            "",
            "AppleUSBAudioEngine:TC-Helicon:GoXLR:"
        ));
    }

    #[test]
    #[ignore = "requires a connected GoXLR; reads properties without changing audio or USB"]
    fn discovers_connected_goxlr_read_only() {
        let devices = get_goxlr_core_audio_devices().expect("CoreAudio enumeration");
        assert!(!devices.is_empty(), "No physical USB GoXLR detected");
        for device in devices {
            println!("Detected physical device: {}", device.display_name);
        }
    }
}
