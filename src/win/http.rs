//! Model downloads with WinHTTP (system TLS and proxy settings; no extra DLLs).
use crate::store::{Ev, Fetcher};
use std::ffi::c_void;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Networking::WinHttp::*;

pub struct WinHttp;

struct H(*mut c_void);
impl Drop for H {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

fn last_err(what: &str) -> String {
    format!("{what}: {}", windows::core::Error::from_win32().message())
}

impl Fetcher for WinHttp {
    fn get(&self, url: &str, offset: u64, h: &mut dyn FnMut(Ev) -> bool) -> Result<(), String> {
        let (secure, rest) = if let Some(r) = url.strip_prefix("https://") {
            (true, r)
        } else if let Some(r) = url.strip_prefix("http://") {
            (false, r)
        } else {
            return Err("bad url".into());
        };
        let (hostport, path) = match rest.find('/') {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, "/"),
        };
        let (host, port) = match hostport.rsplit_once(':') {
            Some((hh, p)) => (hh, p.parse::<u16>().map_err(|_| "bad port")?),
            None => (hostport, if secure { 443 } else { 80 }),
        };
        unsafe {
            let ses = H(WinHttpOpen(
                &HSTRING::from(format!("Goya/{} (Windows)", env!("CARGO_PKG_VERSION"))),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                PCWSTR::null(),
                PCWSTR::null(),
                0,
            ));
            if ses.0.is_null() {
                return Err(last_err("WinHttpOpen"));
            }
            let _ = WinHttpSetTimeouts(ses.0, 15000, 15000, 30000, 30000);
            let con = H(WinHttpConnect(ses.0, &HSTRING::from(host), port, 0));
            if con.0.is_null() {
                return Err(last_err("connect"));
            }
            let req = H(WinHttpOpenRequest(
                con.0,
                &HSTRING::from("GET"),
                &HSTRING::from(path),
                PCWSTR::null(),
                PCWSTR::null(),
                std::ptr::null(),
                if secure { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) },
            ));
            if req.0.is_null() {
                return Err(last_err("request"));
            }
            if offset > 0 {
                let hdr: Vec<u16> = format!("Range: bytes={offset}-").encode_utf16().collect();
                WinHttpAddRequestHeaders(req.0, &hdr, WINHTTP_ADDREQ_FLAG_ADD).map_err(|e| e.message())?;
            }
            WinHttpSendRequest(req.0, None, None, 0, 0, 0).map_err(|e| format!("send: {}", e.message()))?;
            WinHttpReceiveResponse(req.0, std::ptr::null_mut()).map_err(|e| format!("receive: {}", e.message()))?;
            let mut status: u32 = 0;
            let mut len = 4u32;
            WinHttpQueryHeaders(
                req.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                PCWSTR::null(),
                Some(&mut status as *mut u32 as *mut c_void),
                &mut len,
                std::ptr::null_mut(),
            )
            .map_err(|e| e.message())?;
            if !h(Ev::Status(status as u16)) {
                return Ok(());
            }
            let mut buf = vec![0u8; 1 << 16];
            loop {
                let mut n = 0u32;
                WinHttpReadData(req.0, buf.as_mut_ptr() as *mut c_void, buf.len() as u32, &mut n).map_err(|e| format!("read: {}", e.message()))?;
                if n == 0 {
                    break;
                }
                if !h(Ev::Data(&buf[..n as usize])) {
                    break;
                }
            }
        }
        Ok(())
    }
}
