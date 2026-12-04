//! Bounded HTTPS using Windows' TLS/certificate store. No shell, credentials or custom CA bypass.
use super::network::allowed;
use std::{ffi::c_void, ptr};

type Handle = *mut c_void;

#[link(name = "winhttp")]
unsafe extern "system" {
    fn WinHttpOpen(
        agent: *const u16,
        access: u32,
        proxy: *const u16,
        bypass: *const u16,
        flags: u32,
    ) -> Handle;
    fn WinHttpConnect(session: Handle, server: *const u16, port: u16, reserved: u32) -> Handle;
    fn WinHttpOpenRequest(
        connect: Handle,
        verb: *const u16,
        object: *const u16,
        version: *const u16,
        referer: *const u16,
        accept: *const *const u16,
        flags: u32,
    ) -> Handle;
    fn WinHttpSetTimeouts(
        session: Handle,
        resolve: i32,
        connect: i32,
        send: i32,
        receive: i32,
    ) -> i32;
    fn WinHttpSetOption(handle: Handle, option: u32, buffer: *const c_void, length: u32) -> i32;
    fn WinHttpSendRequest(
        request: Handle,
        headers: *const u16,
        headers_len: u32,
        optional: *const c_void,
        optional_len: u32,
        total_len: u32,
        context: usize,
    ) -> i32;
    fn WinHttpReceiveResponse(request: Handle, reserved: *mut c_void) -> i32;
    fn WinHttpQueryHeaders(
        request: Handle,
        info: u32,
        name: *const u16,
        buffer: *mut c_void,
        buffer_len: *mut u32,
        index: *mut u32,
    ) -> i32;
    fn WinHttpReadData(request: Handle, buffer: *mut c_void, length: u32, read: *mut u32) -> i32;
    fn WinHttpCloseHandle(handle: Handle) -> i32;
}

struct Http(Handle);
impl Http {
    fn new(handle: Handle) -> Result<Self, String> {
        if handle.is_null() {
            Err("Cannot open Windows HTTPS session.".into())
        } else {
            Ok(Self(handle))
        }
    }
}
impl Drop for Http {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}
fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}

pub(super) fn get(address: &str, limit: usize) -> Result<(u32, Vec<u8>), String> {
    let mut url = url::Url::parse(address).map_err(|_| "Invalid update URL.")?;
    for _ in 0..=5 {
        if !allowed(&url) {
            return Err("Update URL/redirect is outside the trusted GitHub HTTPS origins.".into());
        }
        // Every raw handle is owned by Http; buffers remain alive for each synchronous API call.
        let response = unsafe {
            let agent = wide(concat!("Kapsel/", env!("CARGO_PKG_VERSION")));
            let session = Http::new(WinHttpOpen(agent.as_ptr(), 4, ptr::null(), ptr::null(), 0))?;
            if WinHttpSetTimeouts(session.0, 10_000, 10_000, 10_000, 15_000) == 0 {
                return Err("Cannot set HTTPS timeouts.".into());
            }
            let host = wide(url.host_str().ok_or("Missing HTTPS host.")?);
            let connection = Http::new(WinHttpConnect(session.0, host.as_ptr(), 443, 0))?;
            let mut path = url.path().to_string();
            if let Some(query) = url.query() {
                path.push('?');
                path.push_str(query);
            }
            let path = wide(&path);
            let request = Http::new(WinHttpOpenRequest(
                connection.0,
                wide("GET").as_ptr(),
                path.as_ptr(),
                ptr::null(),
                ptr::null(),
                ptr::null(),
                0x0080_0000,
            ))?;
            // Disable automatic redirects AND implicit Windows authentication; validate each redirect ourselves.
            let disabled: u32 = 1 | 2 | 4;
            if WinHttpSetOption(request.0, 63, &disabled as *const _ as _, 4) == 0 {
                return Err("Cannot enforce HTTPS redirect/authentication policy.".into());
            }
            let headers =
                wide("Accept: application/vnd.github+json\r\nX-GitHub-Api-Version: 2022-11-28\r\n");
            if WinHttpSendRequest(request.0, headers.as_ptr(), u32::MAX, ptr::null(), 0, 0, 0) == 0
                || WinHttpReceiveResponse(request.0, ptr::null_mut()) == 0
            {
                return Err(
                    "HTTPS update request failed; check your connection or proxy policy.".into(),
                );
            }
            let mut status: u32 = 0;
            let mut size = 4;
            if WinHttpQueryHeaders(
                request.0,
                19 | 0x2000_0000,
                ptr::null(),
                &mut status as *mut _ as _,
                &mut size,
                ptr::null_mut(),
            ) == 0
            {
                return Err("Cannot read HTTPS status.".into());
            }
            if matches!(status, 301 | 302 | 303 | 307 | 308) {
                let mut header = [0u16; 8192];
                let mut size = std::mem::size_of_val(&header) as u32;
                if WinHttpQueryHeaders(
                    request.0,
                    33,
                    ptr::null(),
                    header.as_mut_ptr() as _,
                    &mut size,
                    ptr::null_mut(),
                ) == 0
                {
                    return Err("Cannot read HTTPS redirect.".into());
                }
                let location = String::from_utf16_lossy(&header[..(size as usize / 2)]);
                url = url
                    .join(location.trim_end_matches('\0'))
                    .map_err(|_| "Invalid redirect.")?;
                continue;
            }
            if status != 200 {
                return Ok((status, Vec::new()));
            }
            let mut output = Vec::new();
            let started = std::time::Instant::now();
            loop {
                let mut chunk = [0u8; 32 * 1024];
                let mut count = 0;
                if WinHttpReadData(
                    request.0,
                    chunk.as_mut_ptr() as _,
                    chunk.len() as _,
                    &mut count,
                ) == 0
                {
                    return Err("HTTPS download interrupted.".into());
                }
                if count == 0 {
                    break;
                }
                if output.len() + count as usize > limit || started.elapsed().as_secs() > 180 {
                    return Err("Update response exceeded its size/time limit.".into());
                }
                output.extend_from_slice(&chunk[..count as usize]);
            }
            (status, output)
        };
        return Ok(response);
    }
    Err("Too many update redirects.".into())
}
