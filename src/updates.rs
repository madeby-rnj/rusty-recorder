use super::*;
pub const VERSION: &str = "0.7.15";
pub const OFFICIAL: Option<&str> = None;
const SOURCE_REPOSITORY: &str = "madeby-rnj/rusty-recorder";
pub const CHECKS_UNAVAILABLE: &str = "In-app update checks are unavailable.";
pub fn repository_for(id: usize) -> Option<&'static str> {
    match id {
        5019 => Some(SOURCE_REPOSITORY),
        5017 | 5018 | 5020 => OFFICIAL,
        _ => None,
    }
}
const OFFLINE: &str = "Check failed. Try again later.";
type Reply = Result<String, &'static str>;
fn base(repo: &str) -> String {
    format!("https://github.com/{repo}")
}
fn version(tag: &str) -> Option<[u32; 3]> {
    let mut parts = tag.strip_prefix('v').unwrap_or(tag).split('.');
    let mut numbers = [0; 3];
    for n in &mut numbers {
        let p = parts.next()?;
        *n = p.parse().ok()?;
        if n.to_string() != p {
            return None;
        }
    }
    parts.next().is_none().then_some(numbers)
}
fn newer(repo: &str, location: &str) -> Result<Option<String>, &'static str> {
    let err = "Unexpected release link.";
    let tag = location
        .strip_prefix(&format!("{}/releases/tag/", base(repo)))
        .ok_or(err)?;
    let stable = tag.split_once('-').map_or(tag, |x| x.0);
    let n = version(stable).ok_or(err)?;
    Ok((tag == stable && n > version(VERSION).unwrap()).then(|| tag.to_owned()))
}
#[derive(Default)]
pub struct Updates {
    pending: Option<(Receiver<Reply>, Instant)>,
    pub status: &'static str,
    pub available: Option<String>,
    pub notice: bool,
}
impl Updates {
    pub fn check(&mut self) {
        let Some(repo) = OFFICIAL else {
            self.status = CHECKS_UNAVAILABLE;
            return;
        };
        if self.pending.is_some() {
            return;
        }
        self.status = "Checking…";
        let (tx, rx) = mpsc::channel();
        self.pending = Some((rx, Instant::now()));
        std::thread::spawn(move || {
            let _ = tx.send(unsafe { request(repo) });
        });
    }
    pub fn poll(&mut self, prefs: &mut storage::Preferences) -> bool {
        let Some((rx, start)) = &self.pending else {
            return false;
        };
        let result = match rx.try_recv() {
            Err(mpsc::TryRecvError::Empty) if start.elapsed().as_secs() < 12 => return false,
            Err(_) => Err(OFFLINE),
            Ok(r) => r,
        };
        self.pending = None;
        if let Some(repo) = OFFICIAL {
            self.finish(repo, result, prefs);
        }
        true
    }
    fn finish(&mut self, repo: &str, result: Reply, prefs: &mut storage::Preferences) {
        match result.and_then(|url| newer(repo, &url)) {
            Ok(Some(tag)) => {
                self.status = "Update available";
                if prefs.seen != tag {
                    self.notice = true;
                }
                self.available = Some(tag);
            }
            Ok(None) => {
                self.available = None;
                self.notice = false;
                self.status = "No newer stable release.";
            }
            Err(e) => self.status = e,
        }
    }
    pub unsafe fn open(&mut self, h: Handle, id: usize) {
        let link = match id {
            5025 => {
                Some("https://apps.microsoft.com/detail/9N85VJVZVHQB?hl=en-us&gl=IN&ocid=pdpshare")
            }
            5026 => Some("https://rusty-recorder.vercel.app/"),
            5027 => Some("https://github.com/madeby-rnj/rusty-recorder/releases"),
            _ => None,
        };
        if let Some(url) = link {
            if !storage::browse(h, url) {
                self.status = "Could not open your browser.";
            }
            return;
        }
        let Some(repo) = repository_for(id) else {
            return;
        };
        let mut url = base(repo);
        match id {
            5018 => url.push_str("/releases"),
            5019 => {}
            5020 => {
                let Some(tag) = &self.available else { return };
                url.push_str(&format!("/releases/tag/{tag}"));
                if !matches!(newer(repo, &url), Ok(Some(_))) {
                    return;
                }
            }
            _ => return,
        }
        if !storage::browse(h, &url) {
            self.status = "Could not open your browser.";
        }
    }
}
#[link(name = "winhttp")]
extern "system" {
    fn WinHttpOpen(
        agent: *const u16,
        access: u32,
        proxy: usize,
        bypass: usize,
        flags: u32,
    ) -> usize;
    fn WinHttpConnect(s: usize, host: *const u16, port: u16, res: u32) -> usize;
    fn WinHttpOpenRequest(
        c: usize,
        verb: *const u16,
        path: *const u16,
        v: usize,
        r: usize,
        a: usize,
        f: u32,
    ) -> usize;
    fn WinHttpSetTimeouts(h: usize, a: i32, b: i32, c: i32, d: i32) -> i32;
    fn WinHttpSetOption(h: usize, k: u32, v: *const u32, n: u32) -> i32;
    fn WinHttpSendRequest(h: usize, a: usize, b: u32, c: usize, d: u32, e: u32, f: usize) -> i32;
    fn WinHttpReceiveResponse(h: usize, a: usize) -> i32;
    fn WinHttpQueryHeaders(h: usize, k: u32, n: usize, v: *mut u8, len: *mut u32, i: usize) -> i32;
    fn WinHttpCloseHandle(h: usize) -> i32;
}
struct Http(usize);
impl Drop for Http {
    fn drop(&mut self) {
        unsafe {
            if self.0 != 0 {
                WinHttpCloseHandle(self.0);
            }
        }
    }
}
unsafe fn request(repo: &str) -> Reply {
    let s = Http(WinHttpOpen(wide("RustyRecorder").as_ptr(), 1, 0, 0, 0));
    if s.0 == 0 || WinHttpSetTimeouts(s.0, 2000, 2500, 2500, 3000) == 0 {
        return Err(OFFLINE);
    }
    let c = Http(WinHttpConnect(s.0, wide("github.com").as_ptr(), 443, 0));
    if c.0 == 0 {
        return Err(OFFLINE);
    }
    let path = wide(&format!("/{repo}/releases/latest"));
    let h = Http(WinHttpOpenRequest(
        c.0,
        wide("HEAD").as_ptr(),
        path.as_ptr(),
        0,
        0,
        0,
        0x00800000,
    ));
    let mut status = 0u32;
    let mut buf = [0u16; 1024];
    let mut len = 2048;
    if h.0 == 0
        || WinHttpSetOption(h.0, 63, &7, 4) == 0
        || WinHttpSendRequest(h.0, 0, 0, 0, 0, 0, 0) == 0
        || WinHttpReceiveResponse(h.0, 0) == 0
        || WinHttpQueryHeaders(
            h.0,
            0x20000013,
            0,
            (&mut status as *mut u32).cast(),
            &mut 4,
            0,
        ) == 0
        || status != 302
        || WinHttpQueryHeaders(h.0, 33, 0, buf.as_mut_ptr().cast(), &mut len, 0) == 0
    {
        return Err(OFFLINE);
    }
    String::from_utf16(&buf[..len as usize / 2]).map_err(|_| OFFLINE)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn about_links_to_the_public_source() {
        assert_eq!(
            base(repository_for(5019).unwrap()),
            "https://github.com/madeby-rnj/rusty-recorder"
        );
        for id in [5017, 5018, 5020] {
            assert_eq!(repository_for(id), OFFICIAL);
        }
    }
    #[test]
    fn stable_only_and_offline() {
        let mut u = Updates::default();
        let mut p = storage::Preferences::default();
        let repo = "fixture/project";
        let link = |tag: &str| format!("{}/releases/tag/{tag}", base(repo));
        for tag in ["v0.7.3", "0.7.4", "v1.0.0-beta"] {
            assert_eq!(newer(repo, &link(tag)), Ok(None));
        }
        for bad in ["v1.2.3/other", "v2.0.0?", "v1.01.1"] {
            assert!(newer(repo, &link(bad)).is_err());
        }
        assert!(newer("fixture/other", &link("v2.0.0")).is_err());
        u.finish(repo, Ok(link("v0.10.0")), &mut p);
        assert!(u.notice);
        p.seen = u.available.clone().unwrap();
        u.notice = false;
        u.finish(repo, Ok(link("v0.10.0")), &mut p);
        assert!(!u.notice);
        u.finish(repo, Err(OFFLINE), &mut p);
        assert_eq!(u.status, OFFLINE);
        if OFFICIAL.is_none() {
            u.check();
            assert!(u.pending.is_none());
        }
    }
}
