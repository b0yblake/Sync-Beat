// Every direct call to Windows that the audio library does not cover.
use std::{sync::OnceLock, time::Instant};
use syncbeat::{share::Output, words::Lang};
use winapi_rs::{
    core::{w, Result, GUID, HRESULT, HSTRING, PCWSTR},
    Win32::{
        Devices::FunctionDiscovery::{
            PKEY_DeviceInterface_FriendlyName, PKEY_Device_ContainerId, PKEY_Device_DeviceDesc,
            PKEY_Device_EnumeratorName,
        },
        Foundation::{CloseHandle, HANDLE, PROPERTYKEY, WAIT_ABANDONED, WAIT_OBJECT_0},
        Globalization::GetUserDefaultUILanguage,
        Media::Audio::{
            eConsole, eMultimedia, ERole,
            Endpoints::{IAudioEndpointVolume, IAudioMeterInformation},
            IMMDevice, PKEY_AudioEndpoint_FormFactor,
        },
        System::{
            Com::{
                CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize,
                StructuredStorage::PropVariantToStringAlloc, CLSCTX_ALL, COINIT_MULTITHREADED,
                STGM_READ,
            },
            Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ},
            SystemInformation::GetLocalTime,
            Threading::{
                AvRevertMmThreadCharacteristics, AvSetMmThreadCharacteristicsW, CreateMutexW,
                WaitForMultipleObjects, WaitForSingleObject,
            },
        },
        UI::{
            Shell::PropertiesSystem::IPropertyStore,
            WindowsAndMessaging::{
                FindWindowW, IsIconic, MessageBoxW, SetForegroundWindow, ShowWindow, MB_ICONERROR,
                SW_RESTORE,
            },
        },
    },
};

pub fn now_ms() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

// Only one SyncBeat at a time. Starting it again brings its window to the front.
pub struct Instance(HANDLE);
impl Instance {
    pub fn claim() -> Option<Self> {
        // SAFETY: valid names that end with a zero, the handle belongs to the new value.
        let mutex = unsafe { CreateMutexW(None, false, w!("Local\\SyncBeat.Desk")) };
        let mutex = mutex.map(Self).ok();
        // The other one may be about to close. Then this one takes over.
        for _ in 0..30 {
            if let Some(m) = &mutex {
                // SAFETY: the handle is open.
                let got = unsafe { WaitForSingleObject(m.0, 100) };
                if got == WAIT_OBJECT_0 || got == WAIT_ABANDONED {
                    return mutex;
                }
            }
            if front() {
                break;
            }
        }
        None
    }
}
fn front() -> bool {
    // SAFETY: valid names that end with a zero. Windows checks the window itself.
    unsafe {
        let Ok(window) = FindWindowW(w!("Zed::Window"), w!("SyncBeat")) else {
            return false;
        };
        if IsIconic(window).as_bool() {
            let _ = ShowWindow(window, SW_RESTORE);
        }
        let _ = SetForegroundWindow(window);
    }
    true
}
impl Drop for Instance {
    fn drop(&mut self) {
        // SAFETY: the handle is ours and still open.
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

// COM on this thread, for as long as the value lives.
pub struct Apartment(std::marker::PhantomData<*mut ()>);
impl Apartment {
    pub fn enter() -> Result<Self> {
        // SAFETY: called on a thread of our own that has not used COM before.
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
        Ok(Self(std::marker::PhantomData))
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: balances the successful call above, on the same thread.
        unsafe { CoUninitialize() }
    }
}

// Asks Windows to run this thread in time for sound.
pub struct Priority(HANDLE);
impl Priority {
    pub fn audio() -> Option<Self> {
        let mut task = 0;
        // SAFETY: a constant name and a number that Windows fills in.
        unsafe { AvSetMmThreadCharacteristicsW(w!("Pro Audio"), &mut task) }
            .ok()
            .map(Self)
    }
}
impl Drop for Priority {
    fn drop(&mut self) {
        // SAFETY: the handle comes from the call above, on the same thread.
        unsafe {
            let _ = AvRevertMmThreadCharacteristics(self.0);
        }
    }
}
// True as soon as one of these events has happened, false after the time is over.
pub fn wait_any(events: &[HANDLE], ms: u32) -> bool {
    // SAFETY: the caller borrows the handles from their owners for this call.
    unsafe { WaitForMultipleObjects(events, false, ms) }.0 < events.len() as u32
}

// Windows has no documented way to choose the output for all programs. This one is used by
// most tools that do it and has been the same since Windows 7.
#[windows_core::interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: windows_core::IUnknown {
    unsafe fn unused0(&self) -> HRESULT;
    unsafe fn unused1(&self) -> HRESULT;
    unsafe fn unused2(&self) -> HRESULT;
    unsafe fn unused3(&self) -> HRESULT;
    unsafe fn unused4(&self) -> HRESULT;
    unsafe fn unused5(&self) -> HRESULT;
    unsafe fn unused6(&self) -> HRESULT;
    unsafe fn unused7(&self) -> HRESULT;
    unsafe fn unused8(&self) -> HRESULT;
    unsafe fn unused9(&self) -> HRESULT;
    unsafe fn set_default_endpoint(&self, id: PCWSTR, role: ERole) -> HRESULT;
}
const POLICY_CONFIG: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
// Music and videos. Phone calls keep their own output.
pub fn set_main(id: &str) -> Result<()> {
    let id = HSTRING::from(id);
    // SAFETY: COM is ready on this thread, the text lives until both calls have returned.
    unsafe {
        let policy: IPolicyConfig = CoCreateInstance(&POLICY_CONFIG, None, CLSCTX_ALL)?;
        policy
            .set_default_endpoint(PCWSTR(id.as_ptr()), eConsole)
            .ok()?;
        policy
            .set_default_endpoint(PCWSTR(id.as_ptr()), eMultimedia)
            .ok()
    }
}

// Name of the Bluetooth device behind an output for calls. Not in the headers of Windows.
const BLUETOOTH_NAME: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xb3f8fa53_0004_438e_9003_51a46e139bfc),
    pid: 26,
};
pub fn describe(id: String, dev: &IMMDevice) -> Output {
    // SAFETY: getters on an object that the caller owns. The text is copied before its
    // memory goes back to Windows.
    unsafe {
        let store: Option<IPropertyStore> = dev.OpenPropertyStore(STGM_READ).ok();
        let text = |key: &PROPERTYKEY| -> String {
            let read = || {
                let value = store.as_ref()?.GetValue(key).ok()?;
                let raw = PropVariantToStringAlloc(&value).ok()?;
                let text = raw.to_string().ok();
                CoTaskMemFree(Some(raw.0.cast()));
                text
            };
            read().unwrap_or_default()
        };
        Output {
            id,
            group: text(&PKEY_Device_ContainerId),
            name: text(&PKEY_DeviceInterface_FriendlyName),
            label: text(&PKEY_Device_DeviceDesc),
            alias: text(&BLUETOOTH_NAME),
            bus: text(&PKEY_Device_EnumeratorName),
            form: text(&PKEY_AudioEndpoint_FormFactor).parse().unwrap_or(10),
        }
    }
}

// The Windows volume of one output and what plays there now.
pub struct Knob {
    volume: IAudioEndpointVolume,
    meter: IAudioMeterInformation,
}
impl Knob {
    pub fn new(dev: &IMMDevice) -> Result<Self> {
        // SAFETY: the interfaces are owned by the returned value.
        unsafe {
            Ok(Self {
                volume: dev.Activate(CLSCTX_ALL, None)?,
                meter: dev.Activate(CLSCTX_ALL, None)?,
            })
        }
    }
    pub fn get(&self) -> Result<(u32, bool)> {
        // SAFETY: getters on owned interfaces.
        unsafe {
            let level = self.volume.GetMasterVolumeLevelScalar()?;
            Ok((
                (level * 100.).round() as u32,
                self.volume.GetMute()?.as_bool(),
            ))
        }
    }
    pub fn set(&self, percent: u32) -> Result<()> {
        // SAFETY: a level between 0 and 1, no event context.
        unsafe {
            self.volume
                .SetMasterVolumeLevelScalar(percent.min(100) as f32 / 100., std::ptr::null())
        }
    }
    pub fn unmute(&self) -> Result<()> {
        // SAFETY: no event context.
        unsafe { self.volume.SetMute(false, std::ptr::null()) }
    }
    pub fn peak(&self) -> Result<f32> {
        // SAFETY: getter on an owned interface.
        unsafe { self.meter.GetPeakValue() }
    }
}

// For the one case in which there is no window to say it in.
pub fn tell(text: &str) {
    let text = HSTRING::from(text);
    // SAFETY: both texts end with a zero and live until the user has closed the message.
    unsafe {
        MessageBoxW(None, &text, w!("SyncBeat"), MB_ICONERROR);
    }
}

// For the first start, until the user has chosen a language in the window.
pub fn language() -> Lang {
    // SAFETY: no arguments.
    Lang::of_windows(unsafe { GetUserDefaultUILanguage() })
}
pub fn clock() -> String {
    // SAFETY: no arguments.
    let t = unsafe { GetLocalTime() };
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    )
}
pub fn build() -> String {
    let mut text = [0u16; 32];
    let mut bytes = std::mem::size_of_val(&text) as u32;
    // SAFETY: the buffer and its size in bytes belong together, Windows ends it with a zero.
    let read = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"),
            w!("CurrentBuildNumber"),
            RRF_RT_REG_SZ,
            None,
            Some(text.as_mut_ptr().cast()),
            Some(&mut bytes),
        )
    };
    if read.is_err() {
        return "?".into();
    }
    let end = text.iter().position(|c| *c == 0).unwrap_or(text.len());
    String::from_utf16_lossy(&text[..end])
}
