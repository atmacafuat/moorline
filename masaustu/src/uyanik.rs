//! İş sürerken PC boşta uykuya geçmesin. Ekranın kapanmasına ve elle uykuya karışmaz.
use std::os::windows::io::{FromRawHandle, OwnedHandle};
use windows::{
    Win32::System::{
        Power::{PowerCreateRequest, PowerRequestSystemRequired, PowerSetRequest},
        SystemServices::POWER_REQUEST_CONTEXT_VERSION,
        Threading::{POWER_REQUEST_CONTEXT_SIMPLE_STRING, REASON_CONTEXT, REASON_CONTEXT_0},
    },
    core::PWSTR,
};

/// Yaşadığı sürece uyku engellenir, düşünce kalkar (tutamaç kapanır). SetThreadExecutionState iş parçacığına bağlı;
/// güç isteği değil: Tut başka iş parçacığına taşınabilir. İstek kurulamazsa sessizce etkisizdir, işi durdurmaz.
pub struct Tut(#[allow(dead_code)] Option<OwnedHandle>);

impl Tut {
    pub fn yeni() -> Self {
        let mut neden: Vec<u16> = "Moorline\0".encode_utf16().collect();
        let c = REASON_CONTEXT {
            Version: POWER_REQUEST_CONTEXT_VERSION,
            Flags: POWER_REQUEST_CONTEXT_SIMPLE_STRING,
            Reason: REASON_CONTEXT_0 { SimpleReasonString: PWSTR(neden.as_mut_ptr()) },
        };
        Self(unsafe {
            PowerCreateRequest(&c).ok().and_then(|h| {
                let sahip = OwnedHandle::from_raw_handle(h.0);
                PowerSetRequest(h, PowerRequestSystemRequired).ok().map(|_| sahip)
            })
        })
    }
}

#[cfg(test)]
mod dene {
    use super::Tut;
    /// Sistem genelindeki ES_SYSTEM_REQUIRED (1) bayrağı: istek çekirdeğe gerçekten ulaştı mı.
    fn sistem_uyanik() -> bool {
        use windows::Win32::System::Power::{CallNtPowerInformation, SystemExecutionState};
        let mut v = 0u32;
        let r = unsafe { CallNtPowerInformation(SystemExecutionState, None, 0, Some((&mut v as *mut u32).cast()), 4) };
        assert!(r.is_ok(), "{r:?}");
        v & 1 != 0
    }
    #[test]
    fn tutarken_uyku_engelli_birakinca_kalkar() {
        let once = sistem_uyanik();
        let t = Tut::yeni();
        assert!(t.0.is_some());
        assert!(sistem_uyanik());
        std::thread::spawn(move || drop(t)).join().unwrap(); // başka iş parçacığında bırakmak da geçerli
        // Başka bir program ya da koşut test bayrağı kısa süre tutabilir: kalkması beklenir.
        assert!(once || (0..100).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(100));
            !sistem_uyanik()
        }));
        eprintln!("önceden uyanık: {once}");
    }
}
