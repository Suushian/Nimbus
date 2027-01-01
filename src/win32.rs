//! Thin, dependency-free Win32 bindings.
//!
//! Nimbus needs three things the platform does not hand it directly: the local
//! calendar date, the Windows build number, and the ability to tell whether the
//! modern backdrop materials are available. Rather than pull in a whole Win32
//! crate for three calls, this module declares just those functions.
//!
//! Everything here is `#[cfg(target_os = "windows")]`; other platforms get the
//! no-op fallbacks they need to keep compiling.

/// The local calendar date as `(year, month, day)`.
///
/// Day boundaries follow the user's clock rather than UTC, so "Today" rolls
/// over at local midnight.
#[cfg(target_os = "windows")]
pub fn local_date() -> Option<(i64, u32, u32)> {
    #[repr(C)]
    struct SystemTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLocalTime(time: *mut SystemTime);
    }

    let mut time = SystemTime {
        year: 0,
        month: 0,
        day_of_week: 0,
        day: 0,
        hour: 0,
        minute: 0,
        second: 0,
        milliseconds: 0,
    };

    // SAFETY: `GetLocalTime` writes a fully initialised `SYSTEMTIME` into the
    // pointer it is given and reads nothing from it.
    unsafe { GetLocalTime(&mut time) };

    if time.year == 0 || time.month == 0 {
        return None;
    }
    Some((time.year as i64, time.month as u32, time.day as u32))
}

/// The Windows build number, e.g. `22631` for Windows 11 23H2.
///
/// `RtlGetVersion` is used rather than `GetVersion` because the latter has been
/// lying about the version since Windows 8.1 unless the executable carries a
/// compatibility manifest.
#[cfg(target_os = "windows")]
pub fn build_number() -> u32 {
    #[repr(C)]
    struct OsVersionInfoExW {
        os_version_info_size: u32,
        major_version: u32,
        minor_version: u32,
        build_number: u32,
        platform_id: u32,
        csd_version: [u16; 128],
        service_pack_major: u16,
        service_pack_minor: u16,
        suite_mask: u16,
        product_type: u8,
        reserved: u8,
    }

    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn RtlGetVersion(info: *mut OsVersionInfoExW) -> i32;
    }

    let mut info = OsVersionInfoExW {
        os_version_info_size: std::mem::size_of::<OsVersionInfoExW>() as u32,
        major_version: 0,
        minor_version: 0,
        build_number: 0,
        platform_id: 0,
        csd_version: [0; 128],
        service_pack_major: 0,
        service_pack_minor: 0,
        suite_mask: 0,
        product_type: 0,
        reserved: 0,
    };

    // SAFETY: `RtlGetVersion` fills the struct described by
    // `os_version_info_size` and returns `STATUS_SUCCESS` (0) on success.
    let status = unsafe { RtlGetVersion(&mut info) };
    if status == 0 {
        info.build_number
    } else {
        0
    }
}

/// `DWMWA_SYSTEMBACKDROP_TYPE` — the modern Windows 11 material API — arrived
/// in build 22621 (22H2). Below that the older composition attribute is the
/// only thing that works.
#[cfg(target_os = "windows")]
pub const SYSTEM_BACKDROP_MIN_BUILD: u32 = 22621;

/// Whether this Windows can do Mica / Mica Alt.
#[cfg(target_os = "windows")]
pub fn supports_mica() -> bool {
    build_number() >= SYSTEM_BACKDROP_MIN_BUILD
}

/// Non-Windows stubs so the rest of the crate stays portable.
#[cfg(not(target_os = "windows"))]
pub fn local_date() -> Option<(i64, u32, u32)> {
    None
}

#[cfg(not(target_os = "windows"))]
pub fn build_number() -> u32 {
    0
}

#[cfg(not(target_os = "windows"))]
pub fn supports_mica() -> bool {
    false
}
