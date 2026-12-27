// Only the COM worker calls these getters. No endpoint volume or mute setters.
use syncbeat::safety::VolumePolicy;
use winapi_rs::{
    core::{Result, HSTRING},
    Win32::{
        Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE},
        Media::Audio::{
            eConsole, eRender, Endpoints::IAudioEndpointVolume, IMMDevice, IMMDeviceEnumerator,
            MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
        },
        System::{
            Com::{
                CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
                COINIT_MULTITHREADED,
            },
            Threading::CreateMutexW,
        },
    },
};

pub struct Instance(HANDLE);
impl Instance {
    pub fn claim() -> Result<Option<Self>> {
        // SAFETY: unnamed security attributes, valid nul-terminated name; owns the returned handle.
        unsafe {
            let h = CreateMutexW(None, false, &HSTRING::from("Local\\SyncBeat.Playback"))?;
            let occupied = GetLastError() == ERROR_ALREADY_EXISTS;
            let hold = Self(h);
            Ok((!occupied).then_some(hold))
        }
    }
}
impl Drop for Instance {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

pub struct Apartment(std::marker::PhantomData<*mut ()>);
impl Apartment {
    pub fn enter() -> Result<Self> {
        // SAFETY: invoked once on a freshly spawned audio supervisor thread.
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        }
        Ok(Self(std::marker::PhantomData))
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe {
            CoUninitialize();
        }
    }
}

pub struct Watch {
    dev: IMMDevice,
    volume: IAudioEndpointVolume,
    sessions: IAudioSessionManager2,
    policy: Arc<VolumePolicy>,
}
impl Watch {
    pub fn open(id: &str) -> std::result::Result<Self, String> {
        let (_, raw) = id.split_once(':').ok_or("Không xác định được mã đầu ra.")?;
        // SAFETY: apartment is active on this thread, owned COM handles, no raw pointer retained.
        let build = || -> Result<_> {
            unsafe {
                let devices: IMMDeviceEnumerator =
                    CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
                let dev = devices.GetDevice(&HSTRING::from(raw))?;
                let volume: IAudioEndpointVolume = dev.Activate(CLSCTX_ALL, None)?;
                let sessions: IAudioSessionManager2 = dev.Activate(CLSCTX_ALL, None)?;
                Ok(Self {
                    sessions,
                    dev,
                    volume,
                    policy: Arc::default(),
                })
            }
        };
        build().map_err(|e| format!("Không thể giám sát âm lượng Windows. {e}"))
    }
    pub fn check(&self) -> std::result::Result<f32, String> {
        // SAFETY: getters on owned interfaces, still on the creating thread.
        let read = || -> Result<_> {
            unsafe {
                Ok((
                    self.dev.GetState()? == DEVICE_STATE_ACTIVE,
                    self.volume.GetMute()?.as_bool(),
                    self.volume.GetMasterVolumeLevelScalar()?,
                ))
            }
        };
        let (active, muted, level) = read().map_err(|e| format!("Mất thông tin âm lượng. {e}"))?;
        self.policy
            .check(active, muted, level)
            .map_err(str::to_owned)?;
        Ok(level)
    }
    // Muted state and level without the headphone policy. None once the output is gone.
    pub fn peek(&self) -> Option<(bool, f32)> {
        // SAFETY: getters on owned interfaces, still on the creating thread.
        unsafe {
            if self.dev.GetState().ok()? != DEVICE_STATE_ACTIVE {
                return None;
            }
            Some((
                self.volume.GetMute().ok()?.as_bool(),
                self.volume.GetMasterVolumeLevelScalar().ok()?,
            ))
        }
    }
}
// The output that Windows plays to and all active outputs. Far cheaper than a full scan.
pub fn glance() -> Result<(Option<String>, Vec<String>)> {
    // SAFETY: apartment is active on this thread. Each identifier is copied, then its
    // buffer goes back to the allocator that WASAPI used for it.
    unsafe {
        let id = |dev: &IMMDevice| -> Result<String> {
            let raw = dev.GetId()?;
            let text = raw.to_string();
            CoTaskMemFree(Some(raw.0.cast()));
            Ok(format!("wasapi:{}", text?))
        };
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let main = devices
            .GetDefaultAudioEndpoint(eRender, eConsole)
            .and_then(|d| id(&d))
            .ok();
        let list = devices.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        let mut all = Vec::new();
        for i in 0..list.GetCount()? {
            all.push(id(&list.Item(i)?)?);
        }
        Ok((main, all))
    }
}

use syncbeat::ingress::{allowed_sessions, source_matches, Identity};
use winapi_rs::{
    core::{Interface, PWSTR},
    Win32::{
        Foundation::FILETIME,
        Media::Audio::{AudioSessionStateActive, IAudioSessionControl2, IAudioSessionManager2},
        System::Threading::{
            GetProcessTimes, OpenProcess, QueryFullProcessImageNameW, WaitForSingleObject,
            PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
        },
    },
};

// A process handle is held until capture terminates; a PID or display name alone is insufficient.
pub struct Pin {
    handle: HANDLE,
    pub identity: Identity,
}
impl Drop for Pin {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.handle);
        }
    }
}
impl Pin {
    fn open(pid: u32) -> Result<Self> {
        // SAFETY: information-only handle, initially placed in RAII owner; uses initialized
        // FILETIME out parameters and a bounded wide buffer. No remote memory access.
        unsafe {
            let handle = OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
                false,
                pid,
            )?;
            let mut pin = Self {
                handle,
                identity: Identity {
                    pid,
                    birth: 0,
                    name: String::new(),
                },
            };
            let (mut born, mut exited, mut kernel, mut user) = (
                FILETIME::default(),
                FILETIME::default(),
                FILETIME::default(),
                FILETIME::default(),
            );
            GetProcessTimes(handle, &mut born, &mut exited, &mut kernel, &mut user)?;
            pin.identity.birth = ((born.dwHighDateTime as u64) << 32) | born.dwLowDateTime as u64;
            let mut path = vec![0u16; 32768];
            let mut n = path.len() as u32;
            QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_WIN32,
                PWSTR(path.as_mut_ptr()),
                &mut n,
            )?;
            let text = String::from_utf16_lossy(&path[..n as usize]);
            pin.identity.name = text.rsplit('\\').next().unwrap_or("").to_string();
            Ok(pin)
        }
    }
    pub fn bind(expected: &Identity) -> std::result::Result<Self, String> {
        let found =
            Self::open(expected.pid).map_err(|_| "Không thể mở ứng dụng nhạc. Bấm Làm mới.")?;
        if !source_matches(expected, &found.identity, std::process::id()) {
            return Err("Ứng dụng nguồn đã thay đổi. Bấm Làm mới.".into());
        }
        Ok(found)
    }
    pub fn alive(&self) -> bool {
        // SAFETY: the owned handle is held, wait is non-blocking. All errors deny.
        unsafe { WaitForSingleObject(self.handle, 0) == winapi_rs::Win32::Foundation::WAIT_TIMEOUT }
    }
}
impl Watch {
    fn active(&self) -> Result<Vec<u32>> {
        // SAFETY: supervisor thread owns the COM apartment and uses only session getters.
        unsafe {
            let list = self.sessions.GetSessionEnumerator()?;
            let count = list.GetCount()?;
            if !(0..=512).contains(&count) {
                return Err(winapi_rs::core::Error::from_hresult(
                    winapi_rs::Win32::Foundation::E_FAIL,
                ));
            }
            let mut ids = Vec::new();
            for i in 0..count {
                let session = list.GetSession(i)?;
                if session.GetState()? == AudioSessionStateActive {
                    ids.push(session.cast::<IAudioSessionControl2>()?.GetProcessId()?);
                }
            }
            Ok(ids)
        }
    }
    pub fn eligible(&self) -> Option<Identity> {
        let mut ids = self.active().ok()?;
        ids.retain(|p| *p != std::process::id());
        ids.sort_unstable();
        ids.dedup();
        if ids.len() != 1 || ids[0] == 0 {
            return None;
        }
        let p = Pin::open(ids[0]).ok()?;
        p.alive().then(|| p.identity.clone())
    }
    pub fn check_sessions(&self, source: Option<u32>) -> bool {
        self.active()
            .is_ok_and(|ids| allowed_sessions(source, std::process::id(), &ids))
    }
}

use std::sync::Arc;
use syncbeat::safety::{Gate, ROUTE, VOLUME};
use winapi_rs::Win32::Media::Audio::{
    Endpoints::{IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Impl},
    IAudioSessionControl, IAudioSessionNotification, IAudioSessionNotification_Impl,
    AUDIO_VOLUME_NOTIFICATION_DATA,
};

// Callbacks never block or touch GUI objects. The session callback makes one COM call,
// to read the process id of the session it is given.
#[windows_core::implement(IAudioSessionNotification)]
struct SessionChange(Arc<Gate>);
impl IAudioSessionNotification_Impl for SessionChange_Impl {
    fn OnSessionCreated(&self, session: windows_core::Ref<'_, IAudioSessionControl>) -> Result<()> {
        // SAFETY: getter on a session that WASAPI keeps alive for the duration of this call.
        let pid = session
            .ok()
            .and_then(|s| s.cast::<IAudioSessionControl2>())
            .and_then(|s| unsafe { s.GetProcessId() });
        // Windows also announces our own render sessions, often after registration.
        // Any other new session, even inactive or unreadable, invalidates the authorization.
        if pid.ok() != Some(std::process::id()) {
            self.0.trip(ROUTE);
        }
        Ok(())
    }
}
#[windows_core::implement(IAudioEndpointVolumeCallback)]
struct LevelChange {
    gate: Arc<Gate>,
    policy: Arc<VolumePolicy>,
}
impl IAudioEndpointVolumeCallback_Impl for LevelChange_Impl {
    fn OnNotify(&self, data: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        // SAFETY: WASAPI supplies this structure for the duration of OnNotify.
        // Read only the fixed header. Never retain the pointer or read the channel tail.
        if data.is_null()
            || unsafe {
                self.policy
                    .check(true, (*data).bMuted.as_bool(), (*data).fMasterVolume)
            }
            .is_err()
        {
            self.gate.trip(VOLUME);
        }
        Ok(())
    }
}
pub struct Subscriptions {
    sessions: IAudioSessionManager2,
    volume: IAudioEndpointVolume,
    session_cb: IAudioSessionNotification,
    volume_cb: IAudioEndpointVolumeCallback,
}
impl Watch {
    pub fn subscribe(&self, gate: &Arc<Gate>) -> Result<Subscriptions> {
        let session_cb: IAudioSessionNotification = SessionChange(gate.clone()).into();
        let volume_cb: IAudioEndpointVolumeCallback = LevelChange {
            gate: gate.clone(),
            policy: self.policy.clone(),
        }
        .into();
        // SAFETY: the supervisor owns these COM references until unregistration.
        unsafe {
            self.sessions.RegisterSessionNotification(&session_cb)?;
            if let Err(e) = self.volume.RegisterControlChangeNotify(&volume_cb) {
                let _ = self.sessions.UnregisterSessionNotification(&session_cb);
                return Err(e);
            }
        }
        Ok(Subscriptions {
            sessions: self.sessions.clone(),
            volume: self.volume.clone(),
            session_cb,
            volume_cb,
        })
    }
}
impl Drop for Subscriptions {
    fn drop(&mut self) {
        // SAFETY: called on the original MTA worker, never in a callback.
        unsafe {
            let _ = self.volume.UnregisterControlChangeNotify(&self.volume_cb);
            let _ = self
                .sessions
                .UnregisterSessionNotification(&self.session_cb);
        }
    }
}
