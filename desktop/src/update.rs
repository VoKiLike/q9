//! Windows HTTPS client. The only network feature is the optional updater.
//! Pin repository, stable channel, versioned filename and GitHub asset digest.
use crate::{VERSION, folder};
use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    ffi::c_void,
    fs,
    io::{Read, Write},
    os::windows::fs::OpenOptionsExt,
    path::PathBuf,
};
use windows::{Win32::Networking::WinHttp::*, core::*};
type Check<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
struct Handle(*mut c_void);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}
fn handle(v: *mut c_void) -> Check<Handle> {
    if v.is_null() {
        Err(std::io::Error::last_os_error().into())
    } else {
        Ok(Handle(v))
    }
}
fn get(host: &str, path: &str, mut out: impl Write, limit: u64) -> Check<u32> {
    unsafe {
        let session = handle(WinHttpOpen(
            w!("QBiX-Q9/1.1"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            None,
            None,
            0,
        ))?;
        WinHttpSetTimeouts(session.0, 5000, 8000, 10000, 30000)?;
        let conn = handle(WinHttpConnect(session.0, &HSTRING::from(host), 443, 0))?;
        let req = handle(WinHttpOpenRequest(
            conn.0,
            w!("GET"),
            &HSTRING::from(path),
            None,
            None,
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        WinHttpSendRequest(req.0, None, None, 0, 0, 0)?;
        WinHttpReceiveResponse(req.0, std::ptr::null_mut())?;
        let mut status = 0u32;
        WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            None,
            Some((&raw mut status).cast()),
            &mut 4,
            std::ptr::null_mut(),
        )?;
        if status != 200 {
            return Ok(status);
        }
        let mut buf = [0u8; 32768];
        let mut total = 0;
        loop {
            let mut n = 0;
            WinHttpReadData(req.0, buf.as_mut_ptr().cast(), buf.len() as _, &mut n)?;
            if n == 0 {
                break;
            }
            total += u64::from(n);
            if total > limit {
                return Err("oversized response".into());
            }
            out.write_all(&buf[..n as usize])?
        }
        Ok(status)
    }
}
#[derive(Deserialize)]
struct Release {
    tag_name: String,
    prerelease: bool,
    draft: bool,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    digest: Option<String>,
}
#[derive(Clone, Debug)]
pub struct Package {
    pub version: Version,
    name: String,
    size: u64,
    hash: String,
}
fn select(bytes: &[u8]) -> Check<Option<Package>> {
    let r: Release = serde_json::from_slice(bytes)?;
    let v = Version::parse(r.tag_name.strip_prefix('v').ok_or("invalid tag")?)?;
    if r.draft
        || r.prerelease
        || !v.pre.is_empty()
        || !v.build.is_empty()
        || v <= Version::parse(VERSION)?
    {
        return Ok(None);
    }
    let name = format!("Q9-{v}-setup-x64.exe");
    let a = r
        .assets
        .into_iter()
        .find(|a| a.name == name)
        .ok_or("missing installer")?;
    let hash = a
        .digest
        .as_deref()
        .and_then(|d| d.strip_prefix("sha256:"))
        .ok_or("missing digest")?;
    if hash.len() != 64
        || !hash.bytes().all(|c| c.is_ascii_hexdigit())
        || !(1..=128 * 1024 * 1024).contains(&a.size)
    {
        return Err("invalid asset".into());
    }
    Ok(Some(Package {
        version: v,
        name,
        size: a.size,
        hash: hash.to_lowercase(),
    }))
}
pub fn latest() -> Check<Option<Package>> {
    let mut buf = Vec::new();
    match get(
        "api.github.com",
        "/repos/VoKiLike/q9/releases/latest",
        &mut buf,
        1024 * 1024,
    )? {
        200 => select(&buf),
        404 => Ok(None),
        _ => Err("GitHub unavailable".into()),
    }
}
impl Package {
    pub fn path(&self) -> PathBuf {
        folder().join("updates").join(&self.name)
    }
    fn verify(&self, path: &std::path::Path) -> Check<fs::File> {
        let mut file = fs::OpenOptions::new().read(true).share_mode(1).open(path)?;
        if file.metadata()?.len() != self.size {
            return Err("invalid size".into());
        }
        let mut hash = Sha256::new();
        std::io::copy(&mut Read::by_ref(&mut file).take(self.size + 1), &mut hash)?;
        if format!("{:x}", hash.finalize()) != self.hash {
            return Err("hash mismatch".into());
        }
        Ok(file)
    }
    pub fn download(&self) -> Check<()> {
        self.download_to(self.path())
    }
    fn download_to(&self, path: PathBuf) -> Check<()> {
        if self.verify(&path).is_ok() {
            return Ok(());
        }
        fs::create_dir_all(path.parent().unwrap())?;
        let tmp = path.with_extension("part");
        let result = (|| -> Check<()> {
            let file = fs::File::create(&tmp)?;
            if get(
                "github.com",
                &format!(
                    "/VoKiLike/q9/releases/download/v{}/{}",
                    self.version, self.name
                ),
                file,
                self.size,
            )? != 200
            {
                return Err("download failed".into());
            }
            self.verify(&tmp)?;
            fs::rename(&tmp, path)?;
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result
    }
    pub fn launch(&self, restart: bool) -> Check<()> {
        let path = self.path();
        let _verified = self.verify(&path)?;
        let mut c = std::process::Command::new(path);
        if installed() {
            c.args([
                "/SILENT",
                "/NORESTART",
                if restart {
                    "/Q9UPDATE=1"
                } else {
                    "/Q9UPDATE=2"
                },
            ]);
        } else if !restart {
            return Err("not an installed copy".into());
        }
        c.spawn()?;
        Ok(())
    }
}
pub fn installed() -> bool {
    use windows::Win32::System::Registry::*;
    let mut buf = [0u16; 2048];
    let mut len = size_of_val(&buf) as u32;
    let ok = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(
                r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{09DAE0E2-415D-4190-B48A-26869DBBAF91}_is1"
            ),
            w!("InstallLocation"),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut len),
        )
    };
    ok.is_ok()
        && PathBuf::from(String::from_utf16_lossy(
            &buf[..buf.iter().position(|v| *v == 0).unwrap_or(0)],
        ))
        .canonicalize()
        .ok()
        .is_some_and(|p| Some(p) == crate::root().canonicalize().ok())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "explicit network smoke test against the previous public installer"]
    fn github_download() {
        // Download to an isolated test directory. Never execute a test fixture.
        let mut buf = Vec::new();
        assert_eq!(
            get(
                "api.github.com",
                "/repos/VoKiLike/q9/releases/tags/v0.13.1",
                &mut buf,
                1024 * 1024
            )
            .unwrap(),
            200
        );
        let release: Release = serde_json::from_slice(&buf).unwrap();
        let asset = release
            .assets
            .into_iter()
            .find(|a| a.name == "Q9-0.13.1-setup-x64.exe")
            .unwrap();
        let pkg = Package {
            version: Version::parse("0.13.1").unwrap(),
            size: asset.size,
            name: asset.name,
            hash: asset
                .digest
                .unwrap()
                .strip_prefix("sha256:")
                .unwrap()
                .into(),
        };
        let temp = std::env::temp_dir().join(format!("q9-download-{}", std::process::id()));
        fs::create_dir(&temp).unwrap();
        let path = temp.join(&pkg.name);
        pkg.download_to(path.clone()).unwrap();
        assert!(pkg.verify(&path).is_ok());
        fs::remove_file(path).unwrap();
        fs::remove_dir(temp).unwrap();
    }
    #[test]
    fn stable_and_intact() {
        let mut r = serde_json::json!({"tag_name":"v1.3.0","draft":false,"prerelease":false,"assets":[{"name":"Q9-1.3.0-setup-x64.exe","size":3,"digest":format!("sha256:{:x}",Sha256::digest(b"abc"))}]});
        let parse = |r: &serde_json::Value| select(r.to_string().as_bytes());
        let p = parse(&r).unwrap().unwrap();
        let d = std::env::temp_dir().join(format!("q9-test-{}.part", std::process::id()));
        fs::write(&d, b"abc").unwrap();
        assert!(p.verify(&d).is_ok());
        fs::write(&d, b"xyz").unwrap();
        assert!(p.verify(&d).is_err());
        fs::remove_file(d).unwrap();
        r["assets"][0]["digest"] = serde_json::Value::Null;
        assert!(parse(&r).is_err());
        for v in ["v0.9.9", "v1.0.0", "v1.1.0", "v1.2.0", "v1.3.0-beta.1"] {
            r["tag_name"] = v.into();
            assert!(parse(&r).unwrap().is_none())
        }
        r["tag_name"] = "v1.3.0/../../oops".into();
        assert!(parse(&r).is_err());
    }
}
