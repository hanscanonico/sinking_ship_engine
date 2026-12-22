//! Compiled shaders kept on disk from run to run, as DX12 and wgpu keep none (ADR 0333).

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const UNUSED_DAYS: u64 = 30;
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// All a compiler's answer depends on, hashed twice over: 128 bits, so two never meet.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Key(String);

impl Key {
    fn of(compiler: (u32, u32, u64), source: &[u8], args: &[Vec<u16>]) -> Key {
        let half = |salt: u8| {
            let mut h = DefaultHasher::new();
            (salt, compiler, source, args).hash(&mut h);
            h.finish()
        };
        Key(format!("{:016x}{:016x}", half(0), half(1)))
    }
}

struct Folder(PathBuf);

impl Folder {
    /// Those unused for `UNUSED_DAYS` go: every change to a shader leaves its old ones behind.
    fn open(at: PathBuf) -> std::io::Result<Folder> {
        std::fs::create_dir_all(&at)?;
        for file in std::fs::read_dir(&at)?.flatten() {
            if age(&file.path()).is_some_and(|age| age > DAY * UNUSED_DAYS as u32) {
                let _ = std::fs::remove_file(file.path());
            }
        }
        Ok(Folder(at))
    }

    fn path(&self, key: &Key) -> PathBuf {
        self.0.join(&key.0).with_extension("dxil")
    }

    /// None too when the file is cut short or altered: it is compiled and written again.
    fn get(&self, key: &Key) -> Option<Vec<u8>> {
        let path = self.path(key);
        let mut file = std::fs::read(&path).ok()?;
        let shader = file.split_off(file.len().min(8));
        if file != sum(&shader) {
            return None;
        }
        if age(&path).is_some_and(|age| age > DAY) {
            let used = std::fs::File::options().write(true).open(&path);
            let _ = used.and_then(|file| file.set_modified(SystemTime::now()));
        }
        Some(shader)
    }

    /// Renamed into place, as another run may read or write the same one.
    fn put(&self, key: &Key, shader: &[u8]) -> std::io::Result<()> {
        let thread = std::thread::current().id();
        let part = format!("{}.{}.{thread:?}.part", key.0, std::process::id());
        let part = self.0.join(part.replace(['(', ')'], ""));
        std::fs::write(&part, [&sum(shader)[..], shader].concat())?;
        std::fs::rename(&part, self.path(key)).inspect_err(|_| {
            let _ = std::fs::remove_file(&part);
        })
    }
}

fn sum(shader: &[u8]) -> [u8; 8] {
    let mut h = DefaultHasher::new();
    shader.hash(&mut h);
    h.finish().to_le_bytes()
}

fn age(path: &Path) -> Option<Duration> {
    let written = std::fs::metadata(path).ok()?.modified().ok()?;
    SystemTime::now().duration_since(written).ok()
}

#[cfg(windows)]
pub use dxc::keep_shaders;
#[cfg(windows)]
pub(crate) use dxc::{in_use, log_counts, stand_in};

#[cfg(not(windows))]
mod elsewhere {
    /// Only DX12 needs it: the other backends' drivers keep their own.
    pub fn keep_shaders(_folder: std::path::PathBuf) {}

    pub(crate) fn in_use() -> bool {
        false
    }

    pub(crate) fn log_counts() {}
}
#[cfg(not(windows))]
pub use elsewhere::keep_shaders;
#[cfg(not(windows))]
pub(crate) use elsewhere::{in_use, log_counts};

/// wgpu takes its DXC as a DLL's path: given this executable's, it finds the one exported here.
#[cfg(windows)]
mod dxc {
    use super::{Folder, Key};
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
    use std::sync::OnceLock;
    use windows::Win32::Foundation::{E_INVALIDARG, E_POINTER, S_OK};
    use windows::Win32::Graphics::Direct3D::Dxc::{
        CLSID_DxcCompiler, CLSID_DxcUtils, DxcBuffer, IDxcBlob, IDxcBlobEncoding, IDxcBlobUtf16,
        IDxcBlobUtf8, IDxcCompiler3, IDxcCompiler3_Impl, IDxcIncludeHandler,
        IDxcOperationResult_Impl, IDxcResult, IDxcResult_Impl, IDxcUtils, IDxcVersionInfo,
        IDxcVersionInfo_Impl, DXC_CP, DXC_CP_UTF8, DXC_OUT_ERRORS, DXC_OUT_KIND, DXC_OUT_OBJECT,
    };
    use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
    use windows_core::{implement, s, Interface, OutRef, Ref, BOOL, GUID, HRESULT, PCWSTR};

    type Create = unsafe extern "system" fn(*const GUID, *const GUID, *mut *mut c_void) -> HRESULT;

    // An executable exports nothing of itself: this asks the linker to.
    std::arch::global_asm!(
        ".section .drectve,\"yni\"",
        ".ascii \" -export:DxcCreateInstance \"",
        ".text",
    );

    static FOLDER: OnceLock<Option<Folder>> = OnceLock::new();
    static REAL: OnceLock<Option<Real>> = OnceLock::new();
    static KEPT: AtomicU32 = AtomicU32::new(0);
    static COMPILED: AtomicU32 = AtomicU32::new(0);

    /// To be called before the first `GpuContext`; without it every run compiles its shaders.
    pub fn keep_shaders(folder: PathBuf) {
        FOLDER.get_or_init(|| {
            Folder::open(folder)
                .inspect_err(|why| log::warn!("compiled shaders not kept: {why}"))
                .ok()
        });
    }

    /// This executable's path, to give wgpu for `dll`'s; None when it cannot stand in for it.
    pub(crate) fn stand_in(dll: &Path) -> Option<PathBuf> {
        FOLDER.get()?.as_ref()?;
        // SAFETY: null names this executable, never unloaded.
        let own = unsafe { GetModuleHandleW(PCWSTR::null()) }.ok()?;
        // SAFETY: `own` is a loaded module, and the name ends in a zero.
        unsafe { GetProcAddress(own, s!("DxcCreateInstance")) }?;
        REAL.get_or_init(|| {
            Real::load(dll)
                .inspect_err(|why| log::warn!("compiled shaders not kept: {why}"))
                .ok()
        })
        .as_ref()?;
        std::env::current_exe().ok()
    }

    /// Each call then has a compiler of its own, so that threads may compile beside each other.
    pub(crate) fn in_use() -> bool {
        matches!(REAL.get(), Some(Some(_)))
    }

    pub(crate) fn log_counts() {
        if in_use() {
            let (kept, compiled) = (KEPT.load(Relaxed), COMPILED.load(Relaxed));
            log::info!("shaders: {kept} kept from before, {compiled} compiled");
        }
    }

    struct Real {
        create: Create,
        /// The compiler's version, major and minor, and its DLL's size.
        known_by: (u32, u32, u64),
    }

    impl Real {
        fn load(dll: &Path) -> windows_core::Result<Real> {
            let size = std::fs::metadata(dll)?.len();
            let path: Vec<u16> = dll.as_os_str().encode_wide().chain([0]).collect();
            // SAFETY: `path` ends in a zero and outlives the call; the module is never unloaded.
            let module = unsafe { LoadLibraryW(PCWSTR(path.as_ptr())) }?;
            // SAFETY: `module` is loaded, and the name ends in a zero.
            let found = unsafe { GetProcAddress(module, s!("DxcCreateInstance")) }
                .ok_or_else(windows_core::Error::from_thread)?;
            // SAFETY: DXC's `DxcCreateInstance` is of this type (dxcapi.h).
            let create = unsafe {
                std::mem::transmute::<unsafe extern "system" fn() -> isize, Create>(found)
            };
            let mut real = Real {
                create,
                known_by: (0, 0, size),
            };
            let version: IDxcVersionInfo =
                real.make::<IDxcCompiler3>(&CLSID_DxcCompiler)?.cast()?;
            let (major, minor, _) = &mut real.known_by;
            // SAFETY: both outlive the call.
            unsafe { version.GetVersion(major, minor) }?;
            Ok(real)
        }

        fn make<T: Interface>(&self, class: &GUID) -> windows_core::Result<T> {
            let mut made: Option<T> = None;
            // SAFETY: an `Option` of an interface is its pointer or null, and `T::IID` is its own.
            unsafe { (self.create)(class, &T::IID, (&raw mut made).cast()) }.ok()?;
            made.ok_or_else(|| E_POINTER.into())
        }
    }

    fn real() -> windows_core::Result<&'static Real> {
        let real = REAL.get().and_then(Option::as_ref);
        real.ok_or_else(|| E_INVALIDARG.into())
    }

    /// What wgpu finds here in the DLL's place: the compiler is ours, the rest DXC's own.
    #[no_mangle]
    unsafe extern "system" fn DxcCreateInstance(
        class: *const GUID,
        iid: *const GUID,
        out: *mut *mut c_void,
    ) -> HRESULT {
        let real = match real() {
            Ok(real) => real,
            Err(why) => return why.code(),
        };
        // SAFETY: the caller's id, there to be read.
        if unsafe { *class } == CLSID_DxcCompiler {
            let ours: IDxcCompiler3 = Compiler.into();
            // SAFETY: the caller's id and out pointer, passed on.
            unsafe { ours.query(iid, out) }
        } else {
            // SAFETY: the caller's arguments, passed on.
            unsafe { (real.create)(class, iid, out) }
        }
    }

    #[implement(IDxcCompiler3, IDxcVersionInfo)]
    struct Compiler;

    impl IDxcCompiler3_Impl for Compiler_Impl {
        fn Compile(
            &self,
            source: *const DxcBuffer,
            args: *const PCWSTR,
            count: u32,
            include: Ref<IDxcIncludeHandler>,
            iid: *const GUID,
            out: *mut *mut c_void,
        ) -> windows_core::Result<()> {
            let real = real()?;
            let args = if args.is_null() {
                &[]
            } else {
                // SAFETY: the caller's array, of `count` strings.
                unsafe { std::slice::from_raw_parts(args, count as usize) }
            };
            // An included file could change unseen, so what has one is not kept.
            let folder = FOLDER.get().and_then(Option::as_ref);
            let place = folder.filter(|_| include.is_none()).map(|folder| {
                // SAFETY: the caller's buffer, there until this returns.
                let source = unsafe { &*source };
                // SAFETY: the buffer's own pointer and size.
                let text =
                    unsafe { std::slice::from_raw_parts(source.Ptr.cast::<u8>(), source.Size) };
                let args: Vec<Vec<u16>> = args
                    .iter()
                    // SAFETY: each is a string ending in a zero.
                    .map(|arg| unsafe { arg.as_wide() }.to_vec())
                    .collect();
                (folder, Key::of(real.known_by, text, &args))
            });
            if let Some(shader) = place.as_ref().and_then(|(folder, key)| folder.get(key)) {
                let answer: IDxcResult = Answer::of(real, &shader)?.into();
                KEPT.fetch_add(1, Relaxed);
                // SAFETY: the caller's id and out pointer, passed on.
                return unsafe { answer.query(iid, out) }.ok();
            }
            let compiler: IDxcCompiler3 = real.make(&CLSID_DxcCompiler)?;
            // SAFETY: the caller's arguments, passed on; the compiler is this call's own.
            let answer: IDxcResult =
                unsafe { compiler.Compile(source, Some(args), include.as_ref()) }?;
            COMPILED.fetch_add(1, Relaxed);
            if let (Some((folder, key)), Some(shader)) = (&place, faultless(&answer)) {
                if let Err(why) = folder.put(key, &shader) {
                    log::warn!("a compiled shader not kept: {why}");
                }
            }
            // SAFETY: the caller's id and out pointer, passed on.
            unsafe { answer.query(iid, out) }.ok()
        }

        fn Disassemble(
            &self,
            object: *const DxcBuffer,
            iid: *const GUID,
            out: *mut *mut c_void,
        ) -> windows_core::Result<()> {
            let compiler: IDxcCompiler3 = real()?.make(&CLSID_DxcCompiler)?;
            // SAFETY: the caller's buffer, passed on.
            let answer: IDxcResult = unsafe { compiler.Disassemble(object) }?;
            // SAFETY: the caller's id and out pointer, passed on.
            unsafe { answer.query(iid, out) }.ok()
        }
    }

    impl IDxcVersionInfo_Impl for Compiler_Impl {
        fn GetVersion(&self, major: *mut u32, minor: *mut u32) -> windows_core::Result<()> {
            let known_by = real()?.known_by;
            // SAFETY: the caller's, to be written to.
            unsafe { major.write(known_by.0) };
            // SAFETY: as above.
            unsafe { minor.write(known_by.1) };
            Ok(())
        }

        fn GetFlags(&self) -> windows_core::Result<u32> {
            let version: IDxcVersionInfo =
                real()?.make::<IDxcCompiler3>(&CLSID_DxcCompiler)?.cast()?;
            // SAFETY: a call on an interface held.
            unsafe { version.GetFlags() }
        }
    }

    /// The shader of a compile with nothing to say; one with a warning or an error is not kept.
    fn faultless(answer: &IDxcResult) -> Option<Vec<u8>> {
        // SAFETY: a call on an interface held.
        unsafe { answer.GetStatus() }.ok()?.ok().ok()?;
        let mut said: Option<IDxcBlobUtf8> = None;
        // SAFETY: `said` outlives the call; the name is not asked for.
        let asked = unsafe { answer.GetOutput(DXC_OUT_ERRORS, std::ptr::null_mut(), &mut said) };
        asked.ok()?;
        // SAFETY: a call on an interface held.
        if said.is_some_and(|said| unsafe { said.GetStringLength() } != 0) {
            return None;
        }
        let mut shader: Option<IDxcBlob> = None;
        // SAFETY: `shader` outlives the call; the name is not asked for.
        unsafe { answer.GetOutput(DXC_OUT_OBJECT, std::ptr::null_mut(), &mut shader) }.ok()?;
        let shader = shader?;
        // SAFETY: a call on an interface held.
        let (at, size) = (unsafe { shader.GetBufferPointer() }, {
            // SAFETY: as above.
            unsafe { shader.GetBufferSize() }
        });
        // SAFETY: the blob's own pointer and size, while it is held.
        let bytes = unsafe { std::slice::from_raw_parts(at.cast::<u8>(), size) };
        (!bytes.is_empty()).then(|| bytes.to_vec())
    }

    /// A kept shader answered as DXC answers a compile: the object, and no error.
    #[implement(IDxcResult)]
    struct Answer {
        shader: IDxcBlobEncoding,
        errors: IDxcBlobEncoding,
    }

    impl Answer {
        fn of(real: &Real, shader: &[u8]) -> windows_core::Result<Answer> {
            let utils: IDxcUtils = real.make(&CLSID_DxcUtils)?;
            let blob = |bytes: &[u8], page: DXC_CP| {
                let size = u32::try_from(bytes.len()).map_err(|_| E_INVALIDARG)?;
                // SAFETY: `bytes` outlives the call, which copies it.
                unsafe { utils.CreateBlob(bytes.as_ptr().cast(), size, page) }
            };
            Ok(Answer {
                shader: blob(shader, DXC_CP(0))?,
                errors: blob(&[], DXC_CP_UTF8)?,
            })
        }
    }

    impl IDxcOperationResult_Impl for Answer_Impl {
        fn GetStatus(&self) -> windows_core::Result<HRESULT> {
            Ok(S_OK)
        }

        fn GetResult(&self) -> windows_core::Result<IDxcBlob> {
            self.shader.cast()
        }

        fn GetErrorBuffer(&self) -> windows_core::Result<IDxcBlobEncoding> {
            Ok(self.errors.clone())
        }
    }

    impl IDxcResult_Impl for Answer_Impl {
        fn HasOutput(&self, kind: DXC_OUT_KIND) -> BOOL {
            (kind == DXC_OUT_OBJECT || kind == DXC_OUT_ERRORS).into()
        }

        fn GetOutput(
            &self,
            kind: DXC_OUT_KIND,
            iid: *const GUID,
            out: *mut *mut c_void,
            name: OutRef<IDxcBlobUtf16>,
        ) -> windows_core::Result<()> {
            if !name.is_null() {
                name.write(None)?;
            }
            let blob = match kind {
                DXC_OUT_OBJECT => &self.shader,
                DXC_OUT_ERRORS => &self.errors,
                _ => return Err(E_INVALIDARG.into()),
            };
            // SAFETY: the caller's id and out pointer, passed on.
            unsafe { blob.query(iid, out) }.ok()
        }

        fn GetNumOutputs(&self) -> u32 {
            2
        }

        fn GetOutputByIndex(&self, index: u32) -> DXC_OUT_KIND {
            [DXC_OUT_OBJECT, DXC_OUT_ERRORS][usize::from(index != 0)]
        }

        fn PrimaryOutput(&self) -> DXC_OUT_KIND {
            DXC_OUT_OBJECT
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use windows_core::w;

        const SHADER: &str = "float4 main() : SV_Target { return float4(1, 0.5, 0, 1); }";

        fn compile(compiler: &IDxcCompiler3, source: &str) -> IDxcResult {
            let buffer = DxcBuffer {
                Ptr: source.as_ptr().cast(),
                Size: source.len(),
                Encoding: DXC_CP_UTF8.0,
            };
            let args = [w!("-E"), w!("main"), w!("-T"), w!("ps_6_0")];
            // SAFETY: the buffer and the arguments outlive the call.
            unsafe { compiler.Compile(&buffer, Some(&args), None) }.unwrap()
        }

        /// As wgpu does it: this executable loaded by its path, and the compiler made from it.
        #[test]
        fn a_shader_is_compiled_once_and_then_kept_and_a_faulty_one_never_is() {
            let folder = std::env::temp_dir().join(format!("shaders-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&folder);
            keep_shaders(folder.clone());
            let dll = concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../vendor/dxc/dxcompiler.dll"
            );
            if std::fs::metadata(dll).map_or(0, |dll| dll.len()) < 1 << 20 {
                return; // Git LFS left its pointer: no compiler to stand in for.
            }
            let own = stand_in(Path::new(dll)).expect("the export, seen from outside");
            let stood_in = Real::load(&own).unwrap();
            assert!(in_use() && stood_in.known_by.0 > 0);
            let compiler: IDxcCompiler3 = stood_in.make(&CLSID_DxcCompiler).unwrap();

            let first = faultless(&compile(&compiler, SHADER)).unwrap();
            assert_eq!((KEPT.load(Relaxed), COMPILED.load(Relaxed)), (0, 1));
            let second = compile(&compiler, SHADER);
            assert_eq!((KEPT.load(Relaxed), COMPILED.load(Relaxed)), (1, 1));
            assert_eq!(faultless(&second).unwrap(), first);

            for _ in 0..2 {
                let faulty = compile(&compiler, "float4 main() : SV_Target { return nothing; }");
                assert_eq!(faultless(&faulty), None);
            }
            assert_eq!((KEPT.load(Relaxed), COMPILED.load(Relaxed)), (1, 3));
            assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
            std::fs::remove_dir_all(&folder).unwrap();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> Folder {
        let at = std::env::temp_dir().join(format!("kept-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&at);
        Folder::open(at).unwrap()
    }

    #[test]
    fn a_key_is_the_compilers_the_sources_and_each_arguments() {
        let args = |of: &[&str]| -> Vec<Vec<u16>> {
            of.iter().map(|a| a.encode_utf16().collect()).collect()
        };
        let key = Key::of((1, 9, 5), b"fs", &args(&["-E", "main"]));
        assert_eq!(key, Key::of((1, 9, 5), b"fs", &args(&["-E", "main"])));
        assert_ne!(key, Key::of((1, 10, 5), b"fs", &args(&["-E", "main"])));
        assert_ne!(key, Key::of((1, 9, 5), b"vs", &args(&["-E", "main"])));
        assert_ne!(key, Key::of((1, 9, 5), b"fs", &args(&["-Em", "ain"])));
        assert_eq!(key.0.len(), 32);
    }

    #[test]
    fn a_shader_put_is_got_back_and_one_cut_short_or_altered_is_not() {
        let folder = folder("altered");
        let key = Key("a".into());
        assert_eq!(folder.get(&key), None);
        folder.put(&key, b"dxil").unwrap();
        assert_eq!(folder.get(&key).as_deref(), Some(&b"dxil"[..]));
        let whole = std::fs::read(folder.path(&key)).unwrap();
        for bad in [&whole[..whole.len() - 1], &whole[..3], b""] {
            std::fs::write(folder.path(&key), bad).unwrap();
            assert_eq!(folder.get(&key), None);
        }
        folder.put(&key, b"dxil").unwrap();
        assert_eq!(folder.get(&key).as_deref(), Some(&b"dxil"[..]));
        std::fs::remove_dir_all(&folder.0).unwrap();
    }

    #[test]
    fn those_long_unused_go_and_a_use_keeps_one() {
        let folder = folder("unused");
        let days_old = |key: &Key, days: u32| {
            let file = std::fs::File::options().write(true).open(folder.path(key));
            let then = SystemTime::now() - DAY * days;
            file.unwrap().set_modified(then).unwrap();
        };
        let (old, used) = (Key("old".into()), Key("used".into()));
        for key in [&old, &used] {
            folder.put(key, b"dxil").unwrap();
            days_old(key, UNUSED_DAYS as u32 + 1);
        }
        assert!(folder.get(&used).is_some());
        let again = Folder::open(folder.0.clone()).unwrap();
        assert!(again.get(&used).is_some() && again.get(&old).is_none());
        std::fs::remove_dir_all(&folder.0).unwrap();
    }
}
