//! How PimpMyShell starts its helpers (Streamlink, the Twatch player, the console, the game in it), so that each can do
//! as little as its work needs:
//!
//! - **A job of its own**, closed with the parent: when the daemon goes, however it goes, its helpers go with it. The job
//!   can also cap how many processes the helper may have (itself only, for most), and keep it from the clipboard, global
//!   atoms, the desktop and the display settings.
//! - **Only the handles it's given.** Its pipes, and whatever's named in `inherit` (shared memory, say), and nothing else
//!   the parent happens to have open: `PROC_THREAD_ATTRIBUTE_HANDLE_LIST`. And they're its alone: a program started some other
//!   way gets none of them, as long as it's started through `apart`.
//! - **No console**: `DETACHED_PROCESS`. Its standard handles are pipes, or the null device.
//! - **An environment of its own**, made from a short list (environment.rs) and never its parent's, which is yours: where
//!   Windows is, a `PATH` of Windows' own folders, where it may write, and what it's given by name. So no key or token of
//!   yours is handed to it, and no proxy variable decides where its traffic goes.
//! - **Mitigations** chosen per helper: no injected AppInit DLLs or global hooks (extension points), strict handle checks,
//!   the heap ending the process when it's corrupted, no DLLs from network shares, and, for one that draws nothing, no
//!   win32k at all.
//! - **No processes of its own**, for one that has no need of any (the child process policy).
//!
//! - **An AppContainer**, for one that's sandboxed (`container`): Windows' own sandbox, which keeps it from your files, other
//!   programs and the network, but for what it's been let have. Making the container, and letting it into folders, is the
//!   daemon's (pms::sandbox): this only starts a process in one.
//! - **Efficiency mode**, for one whose work is never in a hurry (`power`): Windows' EcoQoS, the slowest clock speed that will
//!   do, and on a processor that has them, the efficient cores. Not inherited: a helper that starts another says so for it.
//!
//! Each is something Windows enforces, set as the process is made, before it runs any of its own code.

use std::ffi::{OsStr, OsString, c_void};
use std::fs::File;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{FromRawHandle, RawHandle};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};

mod environment;
pub use environment::{FROM_PARENT, SYSTEM};

type Handle = *mut c_void;

/// Mitigations, as `PROCESS_CREATION_MITIGATION_POLICY_*_ALWAYS_ON` has them.
pub mod mitigate {
    /// A corrupted heap ends the process, rather than letting it carry on.
    pub const HEAP_TERMINATE: u64 = 1 << 12;
    /// Using a handle that isn't one ends the process.
    pub const STRICT_HANDLES: u64 = 1 << 24;
    /// No win32k system calls at all: no windows, no GDI, no Direct3D. Only for a helper that draws nothing.
    pub const NO_WIN32K: u64 = 1 << 28;
    /// No AppInit DLLs, Winsock layered providers, global window hooks or old-style IMEs loaded into it.
    pub const EXTENSION_POINTS_OFF: u64 = 1 << 32;
    /// No fonts but Windows' own, from its Fonts folder: none it's handed, or finds elsewhere, which a font parser in the
    /// kernel would otherwise open. For one that draws, but needs no font of anybody else's (ROCK: its letters are pictures).
    pub const NO_FONTS: u64 = 1 << 48;
    /// No DLLs from network shares.
    pub const NO_REMOTE_IMAGES: u64 = 1 << 52;
    /// No DLLs marked low (as a download, or a sandboxed program, can write them): only what a program of the user's own level
    /// could have put there.
    pub const NO_LOW_LABEL_IMAGES: u64 = 1 << 56;
    /// What costs nothing to a program of ours.
    pub const USUAL: u64 = HEAP_TERMINATE | STRICT_HANDLES | EXTENSION_POINTS_OFF | NO_REMOTE_IMAGES;
    /// What costs nothing to somebody else's program, whose handle use isn't ours to vouch for.
    pub const THEIRS: u64 = HEAP_TERMINATE | EXTENSION_POINTS_OFF | NO_REMOTE_IMAGES;
}

/// Efficiency mode, as `PROCESS_POWER_THROTTLING_*` has it: what `power` takes, any of these together.
pub mod power {
    /// Windows decides, as it does for any program: by whether its window can be seen, whether it's playing sound, the battery.
    pub const WINDOWS: u32 = 0;
    /// EcoQoS: the slowest clock speed that will do, and the efficient cores where there are some. Windows 11 does this on mains
    /// power too; Windows 10, only on battery.
    pub const EFFICIENT: u32 = 0x1;
    /// The finer timer it may ask for (timeBeginPeriod) is ignored, so Windows doesn't wake the processor more often for it.
    /// Rust's own sleeps don't ask: they use a high-resolution timer of their own, which this leaves alone.
    pub const COARSE_TIMERS: u32 = 0x4;
    /// Never in efficiency mode: Windows is told so, rather than left to decide, as it may for a program with no window of its
    /// own, or on battery. For work somebody's sitting watching. Not one of Windows' flags: it's the first, asked for off.
    pub const FULL_SPEED: u32 = 0x1_0000;
    /// Behind whatever else wants the processors: a priority below everybody's usual one. With any of the others. Not one of Windows'
    /// flags for this either: it's the process's priority class.
    pub const BEHIND: u32 = 0x2_0000;
}

/// Puts a process in efficiency mode (`power`, from `power`), or leaves it to Windows (`power::WINDOWS`): with a handle that
/// may set its information, the limited kind being enough. Whether Windows took it (before Windows 10's 1709, it can't).
fn set_power(process: Handle, power: u32) -> bool {
    // Each call says all of it: what's left out of the mask is Windows' to decide again. Full speed is the clock's in the mask,
    // and off.
    let throttles = power & !crate::power::BEHIND;
    let (control, on) = if power & crate::power::FULL_SPEED != 0 { (crate::power::EFFICIENT, 0) } else { (throttles, throttles) };
    let state = PowerThrottling { version: 1, control, state: on };
    unsafe {
        let placed = SetPriorityClass(process, if power & crate::power::BEHIND != 0 { BELOW_NORMAL_PRIORITY_CLASS } else { NORMAL_PRIORITY_CLASS }) != 0;
        SetProcessInformation(process, PROCESS_POWER_THROTTLING, (&raw const state).cast(), size_of::<PowerThrottling>() as u32) != 0 && placed
    }
}

/// What a process has asked for (or been put in): its `power` flags, or None if it can't be asked (a handle that may query
/// its information, the limited kind being enough; before Windows 11's 22H2, nobody can be). What it asked for, not what
/// Windows does with it, which nothing says.
fn power_of(process: Handle) -> Option<u32> {
    let mut state = PowerThrottling { version: 1, control: 0, state: 0 };
    let asked = unsafe { GetProcessInformation(process, PROCESS_POWER_THROTTLING, (&raw mut state).cast(), size_of::<PowerThrottling>() as u32) };
    // What's asked for on, and full speed where the clock's asked for off.
    let full = state.control & !state.state & crate::power::EFFICIENT != 0;
    let behind = unsafe { GetPriorityClass(process) } == BELOW_NORMAL_PRIORITY_CLASS;
    (asked != 0).then_some(state.state & state.control | if full { crate::power::FULL_SPEED } else { 0 } | if behind { crate::power::BEHIND } else { 0 })
}

/// This process in efficiency mode, or left to Windows: whether Windows took it.
pub fn set_own_power(power: u32) -> bool {
    set_power(unsafe { GetCurrentProcess() }, power)
}

/// What the process `pid` has asked for, as `power` flags: None where it can't be told.
pub fn power_of_process(pid: u32) -> Option<u32> {
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let process = Owned(process);
        power_of(process.0)
    }
}

/// What one of its standard handles is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stdio {
    /// The null device: nothing comes in, and what goes out goes nowhere.
    Null,
    /// A pipe, whose other end the parent gets as a `File`.
    Piped,
}

/// A helper, before it's started.
pub struct Command {
    program: PathBuf,
    args: Vec<OsString>,
    env: Vec<(OsString, OsString)>,
    cwd: Option<PathBuf>,
    stdio: [Stdio; 3],
    inherit: Vec<RawHandle>,
    processes: u32,
    no_children: bool,
    mitigations: u64,
    ui_limits: bool,
    with_parent: bool,
    container: Option<Container>,
    power: u32,
}

/// An AppContainer to start a helper in: the container's SID, the capabilities it's given (each a SID too), whether it's the
/// stricter kind (LPAC, which ALL APPLICATION PACKAGES doesn't count for), and its own folder, where Windows keeps what it
/// writes (Windows points its TEMP and LOCALAPPDATA there by itself). SIDs are as Windows lays them out in memory.
#[derive(Clone, Debug)]
pub struct Container {
    pub sid: Vec<u8>,
    pub capabilities: Vec<Vec<u8>>,
    pub lpac: bool,
    pub folder: PathBuf,
}

impl Command {
    pub fn new(program: impl AsRef<Path>) -> Command {
        Command {
            program: program.as_ref().to_path_buf(),
            args: Vec::new(),
            env: Vec::new(),
            cwd: None,
            stdio: [Stdio::Null; 3],
            inherit: Vec::new(),
            processes: 1,
            no_children: true,
            mitigations: mitigate::USUAL,
            ui_limits: true,
            with_parent: true,
            container: None,
            power: power::WINDOWS,
        }
    }

    pub fn arg(mut self, arg: impl AsRef<OsStr>) -> Command {
        self.args.push(arg.as_ref().to_os_string());
        self
    }

    pub fn args<I: IntoIterator<Item = S>, S: AsRef<OsStr>>(mut self, args: I) -> Command {
        self.args.extend(args.into_iter().map(|a| a.as_ref().to_os_string()));
        self
    }

    /// A variable it's given, by name: besides these it has only what every helper has (environment.rs), and nothing of the
    /// parent's. Nothing secret: any program of yours can read another's environment.
    pub fn env(mut self, key: impl AsRef<OsStr>, value: impl AsRef<OsStr>) -> Command {
        self.env.push((key.as_ref().to_os_string(), value.as_ref().to_os_string()));
        self
    }

    pub fn current_dir(mut self, dir: impl AsRef<Path>) -> Command {
        self.cwd = Some(dir.as_ref().to_path_buf());
        self
    }

    pub fn stdin(mut self, how: Stdio) -> Command {
        self.stdio[0] = how;
        self
    }

    pub fn stdout(mut self, how: Stdio) -> Command {
        self.stdio[1] = how;
        self
    }

    pub fn stderr(mut self, how: Stdio) -> Command {
        self.stdio[2] = how;
        self
    }

    /// A handle it inherits. It has it by `shared.number()`: tell it that, on its command line, say.
    pub fn inherit(mut self, shared: &Shared) -> Command {
        self.inherit.push(shared.0.0);
        self
    }

    /// How many processes its job may hold, itself included (1, unless said). 0 for no limit.
    pub fn processes(mut self, most: u32) -> Command {
        self.processes = most;
        self
    }

    /// Whether it may start programs of its own at all (no, unless said).
    pub fn children(mut self, allowed: bool) -> Command {
        self.no_children = !allowed;
        self
    }

    /// Its mitigations, from `mitigate` (`USUAL`, unless said).
    pub fn mitigations(mut self, flags: u64) -> Command {
        self.mitigations = flags;
        self
    }

    /// Whether its job keeps it from the clipboard, global atoms, the desktop, the display settings and the system's
    /// parameters (yes, unless said).
    pub fn ui_limits(mut self, on: bool) -> Command {
        self.ui_limits = on;
        self
    }

    /// Whether it ends when the parent lets go of it, or the parent ends (yes, unless said). One that doesn't still can't
    /// leave its job, and ends when it ends of itself: for a build that has to end as a program does to write what it
    /// recorded (PGO training).
    pub fn ends_with_parent(mut self, yes: bool) -> Command {
        self.with_parent = yes;
        self
    }

    /// Starts it in this AppContainer.
    pub fn container(mut self, container: Container) -> Command {
        self.container = Some(container);
        self
    }

    /// Starts it in efficiency mode (`power`, from `power`), or left to Windows (`power::WINDOWS`, unless said). If Windows
    /// won't have it, it's started anyway: it's only what it costs.
    pub fn power(mut self, power: u32) -> Command {
        self.power = power;
        self
    }

    /// The command line as Windows wants it: each argument quoted where it has to be, the way the C runtime reads them back.
    fn command_line(&self) -> Vec<u16> {
        let mut line = String::new();
        for (i, arg) in std::iter::once(self.program.as_os_str()).chain(self.args.iter().map(OsString::as_os_str)).enumerate() {
            if i > 0 {
                line.push(' ');
            }
            quote(&arg.to_string_lossy(), &mut line);
        }
        wide(&line)
    }

    /// Its environment block: what every helper has, and what this one's given (environment.rs). The parent's own is looked
    /// at only for where a helper may write; and one that isn't in a container writes its temporary files in PimpMyShell's
    /// folder for them, not the parent's (in one, Windows makes them the container's own whatever this says).
    fn environment(&self) -> Result<Vec<u16>, String> {
        let windows = environment::Windows::here().ok_or("where Windows is")?;
        let parent: Vec<(OsString, OsString)> = std::env::vars_os().collect();
        let mut given = self.env.clone();
        if self.container.is_none()
            && let Some(temp) = environment::own_temp(&parent)
        {
            for name in ["TEMP", "TMP"] {
                if !given.iter().any(|(k, _)| k.eq_ignore_ascii_case(name)) {
                    given.insert(0, (name.into(), temp.clone()));
                }
            }
        }
        environment::block(&windows, &parent, &given)
    }

    /// Starts it.
    pub fn spawn(self) -> Result<Child, String> {
        let name = self.program.file_name().map_or_else(|| self.program.display().to_string(), |n| n.to_string_lossy().into_owned());
        let fail = |what: &str| format!("{name}: {what}: {}", std::io::Error::last_os_error());
        unsafe {
            let job = make_job(self.processes, self.ui_limits, self.with_parent).ok_or_else(|| fail("its job"))?;
            let job = Owned(job);
            // Its ends of the pipes, and what it inherits, made inheritable for this alone: the handle list then gives it these
            // and nothing else. Nothing started some other way meanwhile gets them (`apart`): held until they're closed, or
            // aren't inheritable again, when this returns (declared first, it's let go last).
            let _handing_over = HANDING_OVER.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            let _inheritable = InheritableFor::new(&self.inherit).ok_or_else(|| fail("what it inherits"))?;
            let mut theirs: Vec<Owned> = Vec::new();
            let mut ours: [Option<File>; 3] = [None, None, None];
            for (at, how) in self.stdio.iter().enumerate() {
                let handle = match how {
                    Stdio::Null => null_device().ok_or_else(|| fail("the null device"))?,
                    Stdio::Piped => {
                        let (mut read, mut write) = (null_mut(), null_mut());
                        if CreatePipe(&mut read, &mut write, null(), 0) == 0 {
                            return Err(fail("a pipe"));
                        }
                        let (mine, child) = if at == 0 { (write, read) } else { (read, write) };
                        ours[at] = Some(File::from_raw_handle(mine));
                        let shared = inheritable(child);
                        CloseHandle(child);
                        shared.ok_or_else(|| fail("a pipe"))?
                    }
                };
                theirs.push(Owned(handle));
            }
            let list: Vec<Handle> = theirs.iter().map(|h| h.0).chain(self.inherit.iter().copied()).collect();
            let job_list = [job.0];
            let mitigations: [u64; 2] = [self.mitigations, 0];
            let no_children: u32 = 1;
            let lpac: u32 = 1;
            // The container and its capabilities, as Windows takes them: pointers into the SIDs held above, which outlive this.
            let mut granted: Vec<SidAndAttributes> = self.container.iter().flat_map(|c| c.capabilities.iter()).map(|sid| SidAndAttributes { sid: sid.as_ptr().cast_mut().cast(), attributes: SE_GROUP_ENABLED }).collect();
            let security = self.container.as_ref().map(|c| SecurityCapabilities {
                container: c.sid.as_ptr().cast_mut().cast(),
                capabilities: if granted.is_empty() { null_mut() } else { granted.as_mut_ptr() },
                count: granted.len() as u32,
                reserved: 0,
            });
            let is_lpac = self.container.as_ref().is_some_and(|c| c.lpac);
            let count = 2 + u32::from(self.mitigations != 0) + u32::from(self.no_children) + u32::from(security.is_some()) + u32::from(is_lpac);
            let mut attributes = Attributes::new(count).ok_or_else(|| fail("its attributes"))?;
            if let Some(security) = &security {
                attributes.set(SECURITY_CAPABILITIES, (security as *const SecurityCapabilities).cast(), size_of::<SecurityCapabilities>()).ok_or_else(|| fail("its container"))?;
            }
            if is_lpac {
                attributes.set(ALL_APPLICATION_PACKAGES_POLICY, (&raw const lpac).cast(), 4).ok_or_else(|| fail("its container's strictness"))?;
            }
            attributes.set(HANDLE_LIST, list.as_ptr().cast(), size_of_val(list.as_slice())).ok_or_else(|| fail("the handles it inherits"))?;
            attributes.set(JOB_LIST, job_list.as_ptr().cast(), size_of_val(&job_list)).ok_or_else(|| fail("its job"))?;
            if self.mitigations != 0 {
                attributes.set(MITIGATION_POLICY, mitigations.as_ptr().cast(), size_of_val(&mitigations)).ok_or_else(|| fail("its mitigations"))?;
            }
            if self.no_children {
                attributes.set(CHILD_PROCESS_POLICY, (&raw const no_children).cast(), 4).ok_or_else(|| fail("its child process policy"))?;
            }
            let mut info: StartupInfoExW = std::mem::zeroed();
            info.startup.cb = size_of::<StartupInfoExW>() as u32;
            // No busy pointer for it: Windows would keep one going for seconds after a program starts, until it asked for its first
            // message, and a helper isn't something you started, nor (without win32k) able to ask.
            info.startup.flags = STARTF_USESTDHANDLES | STARTF_FORCEOFFFEEDBACK;
            (info.startup.stdin, info.startup.stdout, info.startup.stderr) = (list[0], list[1], list[2]);
            info.attributes = attributes.list();
            let mut line = self.command_line();
            let mut environment = self.environment().map_err(|e| format!("{name}: its environment: {e}"))?;
            let program = wide(&self.program.to_string_lossy());
            let cwd = self.cwd.as_ref().map(|d| wide(&d.to_string_lossy()));
            let mut made: ProcessInformation = std::mem::zeroed();
            // Efficiency mode isn't one of the attributes a process can be made with: it's made suspended, put in it, and only
            // then let go, so it's in it from its first instruction.
            let suspended = if self.power != power::WINDOWS { CREATE_SUSPENDED } else { 0 };
            let flags = DETACHED_PROCESS | CREATE_UNICODE_ENVIRONMENT | EXTENDED_STARTUPINFO_PRESENT | suspended;
            // No box on your desktop from it, ever: one that can't start (a DLL that won't load, or won't set itself up, as
            // user32 won't without win32k), or that falls over, just ends, with why as its exit code, for whoever started it to
            // say. A helper takes the error mode this process has as it's made: so it's this, for that moment.
            let before = GetErrorMode();
            SetErrorMode(before | SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX | SEM_NOOPENFILEERRORBOX);
            let started = CreateProcessW(program.as_ptr(), line.as_mut_ptr(), null(), null(), 1, flags, environment.as_mut_ptr().cast(), cwd.as_ref().map_or(null(), |d| d.as_ptr()), &info.startup, &mut made);
            SetErrorMode(before);
            if started == 0 {
                return Err(fail("it didn't start"));
            }
            if suspended != 0 {
                set_power(made.process, self.power);
                if ResumeThread(made.thread) == u32::MAX {
                    let why = fail("it couldn't be let go");
                    TerminateJobObject(job.0, 1);
                    CloseHandle(made.thread);
                    CloseHandle(made.process);
                    return Err(why);
                }
            }
            CloseHandle(made.thread);
            let [stdin, stdout, stderr] = ours;
            Ok(Child { process: Owned(made.process), job, pid: made.pid, stdin, stdout, stderr })
        }
    }
}

/// Held while a helper's being started, from the moment its pipes' ends are made until they're closed here: they're
/// inheritable meanwhile, as the handle list wants. A process started some other way (std::process::Command), which inherits
/// every inheritable handle there is, would get them too, and hold a helper's pipe open after the helper had ended
/// (with one started every 100 ms or so, every helper's output pipe stayed open after it, until that process ended).
/// So everything in PimpMyShell that starts a process some other way does it through `apart`.
static HANDING_OVER: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Starts a process some other way than this (`std::process::Command`'s spawn, say, run in `start`) so that it gets none of the
/// handles being handed to a helper at that moment. Only the start: what waits for it to end goes after, not in `start`.
pub fn apart<T>(start: impl FnOnce() -> T) -> T {
    let _apart = HANDING_OVER.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    start()
}

/// A handle made ready to hand to a helper, which the helper gets by the same number (`number`), closed here when this is
/// dropped. It's inheritable only while a helper that's given it is being started (`Command::inherit`), so that nothing else
/// gets it.
pub struct Shared(Owned);

impl Shared {
    /// `handle` is its number, as this process has it.
    pub fn new(handle: usize) -> Result<Shared, String> {
        unsafe { duplicate(handle as Handle, false) }.map(|h| Shared(Owned(h))).ok_or_else(|| format!("a handle to hand over: {}", std::io::Error::last_os_error()))
    }

    /// The number the helper has it by.
    pub fn number(&self) -> usize {
        self.0.0 as usize
    }
}

/// Puts a copy of `handle`, this process's, in `process` (one this process started, so that it may), with the same rights: the number
/// it has it by there. For handing a helper what it can't make or open itself, sandboxed: the screen it draws on (a process goes by
/// `Child::hand_to`). Closed there with whatever takes it up.
pub fn hand_to(process: RawHandle, handle: usize) -> Result<usize, String> {
    let mut theirs = null_mut();
    if unsafe { DuplicateHandle(GetCurrentProcess(), handle as Handle, process as Handle, &mut theirs, 0, 0, DUPLICATE_SAME_ACCESS) } == 0 {
        return Err(format!("handing a handle over: {}", std::io::Error::last_os_error()));
    }
    Ok(theirs as usize)
}

/// Closes `handle`, which `hand_to` put in `process` and nothing there's been told of.
pub fn take_back(process: RawHandle, handle: usize) {
    unsafe { DuplicateHandle(process as Handle, handle as Handle, null_mut(), null_mut(), 0, 0, DUPLICATE_CLOSE_SOURCE) };
}

/// `hand_to`, with only the rights `access`.
fn hand_with(process: RawHandle, handle: Handle, access: u32) -> Result<usize, String> {
    let mut theirs = null_mut();
    if unsafe { DuplicateHandle(GetCurrentProcess(), handle, process as Handle, &mut theirs, access, 0, 0) } == 0 {
        return Err(format!("handing a handle over: {}", std::io::Error::last_os_error()));
    }
    Ok(theirs as usize)
}

/// Hands `handle`, which is process `from`'s, to process `to`, for it to use as its own: the number it has it by there. For one
/// helper's surface that another shows, neither of which can reach the other's process.
pub fn pass(from: RawHandle, handle: usize, to: RawHandle) -> Result<usize, String> {
    let mut theirs = null_mut();
    if unsafe { DuplicateHandle(from as Handle, handle as Handle, to as Handle, &mut theirs, 0, 0, DUPLICATE_SAME_ACCESS) } == 0 {
        return Err(format!("passing a handle on: {}", std::io::Error::last_os_error()));
    }
    Ok(theirs as usize)
}

/// A helper that's been started. Dropped, it's ended, with everything in its job (unless it was started not to be).
pub struct Child {
    process: Owned,
    job: Owned,
    pid: u32,
    pub stdin: Option<File>,
    pub stdout: Option<File>,
    pub stderr: Option<File>,
}

impl Child {
    /// One that another process started and handed over (`hand_to`): its process, its job and what it writes on its stderr, by
    /// the numbers this process has them by. Taken as the one that started it has it: ended when this is dropped, if its job ends
    /// with its last handle, which may be this one.
    ///
    /// # Safety
    /// Each number is a handle of this process's, of what it says it is, that nothing else will close.
    pub unsafe fn adopt(process: usize, job: usize, pid: u32, stderr: Option<usize>) -> Child {
        let stderr = stderr.map(|h| unsafe { File::from_raw_handle(h as RawHandle) });
        Child { process: Owned(process as Handle), job: Owned(job as Handle), pid, stdin: None, stdout: None, stderr }
    }

    pub fn id(&self) -> u32 {
        self.pid
    }

    /// Puts its process and its job in `process` (one this process started), for `adopt` there: what they may be used for is to wait
    /// for it and to end it. Not with this process's own rights, which would let whoever has them write in it, whatever sandbox
    /// they're in themselves.
    pub fn hand_to(&self, process: RawHandle) -> Result<(usize, usize), String> {
        Ok((hand_with(process, self.process.0, SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION)?, hand_with(process, self.job.0, JOB_OBJECT_TERMINATE)?))
    }

    /// Its process, for asking about (how much memory, its token): valid for as long as this is.
    pub fn handle(&self) -> RawHandle {
        self.process.0
    }

    /// Puts it in efficiency mode (`power`, from `power`), or leaves it to Windows, from now on: whether Windows took it.
    pub fn set_power(&self, power: u32) -> bool {
        set_power(self.process.0, power)
    }

    /// What it's asked for, as `power` flags: None where that can't be told (before Windows 11's 22H2).
    pub fn power(&self) -> Option<u32> {
        power_of(self.process.0)
    }

    /// Ends it, and anything it started.
    pub fn kill(&mut self) {
        unsafe { TerminateJobObject(self.job.0, 1) };
    }

    /// Its exit code, once it's ended; None while it runs.
    pub fn try_wait(&mut self) -> Option<u32> {
        let mut code = 0u32;
        unsafe { (WaitForSingleObject(self.process.0, 0) == 0 && GetExitCodeProcess(self.process.0, &mut code) != 0).then_some(code) }
    }

    /// Waits for it to end, and says how.
    pub fn wait(&mut self) -> u32 {
        unsafe { WaitForSingleObject(self.process.0, u32::MAX) };
        self.try_wait().unwrap_or(1)
    }

    /// Waits for it to end, for no longer than `patience`: its exit code, or None if it's still going. A thread that has
    /// something else to watch for waits on this rather than looking now and then.
    pub fn wait_timeout(&mut self, patience: std::time::Duration) -> Option<u32> {
        // Rounded up, and never INFINITE.
        let ms = u32::try_from(patience.as_micros().div_ceil(1000)).unwrap_or(u32::MAX - 1).min(u32::MAX - 1);
        unsafe { WaitForSingleObject(self.process.0, ms) };
        self.try_wait()
    }
}

/// A job for one helper: ended with the last handle to it (the parent's), unless `with_parent` says otherwise, and with no
/// way out for what's in it.
unsafe fn make_job(processes: u32, ui_limits: bool, with_parent: bool) -> Option<Handle> {
    unsafe {
        let job = CreateJobObjectW(null(), null());
        if job.is_null() {
            return None;
        }
        let mut limits: ExtendedLimits = std::mem::zeroed();
        limits.basic.flags = JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION;
        if with_parent {
            limits.basic.flags |= JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        }
        if processes > 0 {
            limits.basic.flags |= JOB_OBJECT_LIMIT_ACTIVE_PROCESS;
            limits.basic.active_processes = processes;
        }
        let ok = SetInformationJobObject(job, JOB_EXTENDED_LIMITS, (&raw const limits).cast(), size_of::<ExtendedLimits>() as u32) != 0;
        let ui: u32 = JOB_OBJECT_UILIMIT_DESKTOP | JOB_OBJECT_UILIMIT_DISPLAYSETTINGS | JOB_OBJECT_UILIMIT_EXITWINDOWS | JOB_OBJECT_UILIMIT_GLOBALATOMS | JOB_OBJECT_UILIMIT_READCLIPBOARD | JOB_OBJECT_UILIMIT_SYSTEMPARAMETERS | JOB_OBJECT_UILIMIT_WRITECLIPBOARD;
        let ok = ok && (!ui_limits || SetInformationJobObject(job, JOB_UI_LIMITS, (&raw const ui).cast(), 4) != 0);
        if !ok {
            CloseHandle(job);
            return None;
        }
        Some(job)
    }
}

/// An inheritable copy of `handle`, for one child (made while HANDING_OVER is held).
unsafe fn inheritable(handle: Handle) -> Option<Handle> {
    unsafe { duplicate(handle, true) }
}

/// A copy of `handle`, inheritable or not.
unsafe fn duplicate(handle: Handle, inherit: bool) -> Option<Handle> {
    unsafe {
        let me = GetCurrentProcess();
        let mut copy = null_mut();
        (DuplicateHandle(me, handle, me, &mut copy, 0, i32::from(inherit), DUPLICATE_SAME_ACCESS) != 0).then_some(copy)
    }
}

/// Handles made inheritable for one helper's start (`Command::inherit`'s, which a `Shared` holds), and made not so again when
/// this is dropped, whichever way the start goes.
struct InheritableFor(Vec<Handle>);

const HANDLE_FLAG_INHERIT: u32 = 1;

impl InheritableFor {
    unsafe fn new(handles: &[Handle]) -> Option<InheritableFor> {
        let mut made = InheritableFor(Vec::new());
        for &h in handles {
            if unsafe { SetHandleInformation(h, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT) } == 0 {
                return None;
            }
            made.0.push(h);
        }
        Some(made)
    }
}

impl Drop for InheritableFor {
    fn drop(&mut self) {
        for &h in &self.0 {
            unsafe { SetHandleInformation(h, HANDLE_FLAG_INHERIT, 0) };
        }
    }
}

/// The null device, inheritable, for reading and writing.
unsafe fn null_device() -> Option<Handle> {
    let sa = SecurityAttributes { length: size_of::<SecurityAttributes>() as u32, descriptor: null_mut(), inherit: 1 };
    let handle = unsafe { CreateFileW(wide("NUL").as_ptr(), GENERIC_READ | GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE, &sa, OPEN_EXISTING, 0, null_mut()) };
    (handle as isize != -1).then_some(handle)
}

/// An argument as the C runtime would read it back: in quotes if it has a space, a tab or a quote in it, or nothing; a
/// quote inside escaped, and the backslashes before a quote, or before the closing one, doubled.
fn quote(arg: &str, line: &mut String) {
    if !arg.is_empty() && !arg.contains([' ', '\t', '"', '\n']) {
        line.push_str(arg);
        return;
    }
    line.push('"');
    let mut slashes = 0;
    for c in arg.chars() {
        match c {
            '\\' => slashes += 1,
            '"' => {
                line.extend(std::iter::repeat_n('\\', slashes * 2 + 1));
                slashes = 0;
            }
            _ => {
                line.extend(std::iter::repeat_n('\\', slashes));
                slashes = 0;
            }
        }
        if c != '\\' {
            line.push(c);
        }
    }
    line.extend(std::iter::repeat_n('\\', slashes * 2));
    line.push('"');
}

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

/// A handle closed when it's dropped.
struct Owned(Handle);

impl Drop for Owned {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CloseHandle(self.0) };
        }
    }
}

// Handles are for any thread.
unsafe impl Send for Owned {}
unsafe impl Sync for Owned {}

/// A process's attribute list, freed when it's dropped. What's set in it must outlive it.
struct Attributes(Vec<u8>);

impl Attributes {
    fn new(count: u32) -> Option<Attributes> {
        let mut size = 0usize;
        unsafe { InitializeProcThreadAttributeList(null_mut(), count, 0, &mut size) };
        let mut list = Attributes(vec![0u8; size]);
        (unsafe { InitializeProcThreadAttributeList(list.list(), count, 0, &mut size) } != 0).then_some(list)
    }

    fn list(&mut self) -> *mut c_void {
        self.0.as_mut_ptr().cast()
    }

    unsafe fn set(&mut self, attribute: usize, value: *const c_void, size: usize) -> Option<()> {
        (unsafe { UpdateProcThreadAttribute(self.list(), 0, attribute, value, size, null_mut(), null_mut()) } != 0).then_some(())
    }
}

impl Drop for Attributes {
    fn drop(&mut self) {
        unsafe { DeleteProcThreadAttributeList(self.list()) };
    }
}

const HANDLE_LIST: usize = 0x0002_0002;
const SECURITY_CAPABILITIES: usize = 0x0002_0009;
const ALL_APPLICATION_PACKAGES_POLICY: usize = 0x0002_000F;
const SE_GROUP_ENABLED: u32 = 4;
const MITIGATION_POLICY: usize = 0x0002_0007;
const JOB_LIST: usize = 0x0002_000D;
const CHILD_PROCESS_POLICY: usize = 0x0002_000E;
const DETACHED_PROCESS: u32 = 0x0000_0008;
const CREATE_UNICODE_ENVIRONMENT: u32 = 0x0000_0400;
const EXTENDED_STARTUPINFO_PRESENT: u32 = 0x0008_0000;
const CREATE_SUSPENDED: u32 = 0x0000_0004;
const NORMAL_PRIORITY_CLASS: u32 = 0x0000_0020;
const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
const SYNCHRONIZE: u32 = 0x0010_0000;
const JOB_OBJECT_TERMINATE: u32 = 0x0008;
/// ProcessPowerThrottling, of PROCESS_INFORMATION_CLASS.
const PROCESS_POWER_THROTTLING: u32 = 4;
const STARTF_USESTDHANDLES: u32 = 0x100;
const STARTF_FORCEOFFFEEDBACK: u32 = 0x80;
const SEM_FAILCRITICALERRORS: u32 = 0x0001;
const SEM_NOGPFAULTERRORBOX: u32 = 0x0002;
const SEM_NOOPENFILEERRORBOX: u32 = 0x8000;
const DUPLICATE_CLOSE_SOURCE: u32 = 1;
const DUPLICATE_SAME_ACCESS: u32 = 2;
const GENERIC_READ: u32 = 0x8000_0000;
const GENERIC_WRITE: u32 = 0x4000_0000;
const FILE_SHARE_READ: u32 = 1;
const FILE_SHARE_WRITE: u32 = 2;
const OPEN_EXISTING: u32 = 3;
const JOB_EXTENDED_LIMITS: u32 = 9;
const JOB_UI_LIMITS: u32 = 4;
const JOB_OBJECT_LIMIT_ACTIVE_PROCESS: u32 = 0x0008;
const JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION: u32 = 0x0400;
const JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: u32 = 0x2000;
const JOB_OBJECT_UILIMIT_READCLIPBOARD: u32 = 0x0002;
const JOB_OBJECT_UILIMIT_WRITECLIPBOARD: u32 = 0x0004;
const JOB_OBJECT_UILIMIT_SYSTEMPARAMETERS: u32 = 0x0008;
const JOB_OBJECT_UILIMIT_DISPLAYSETTINGS: u32 = 0x0010;
const JOB_OBJECT_UILIMIT_GLOBALATOMS: u32 = 0x0020;
const JOB_OBJECT_UILIMIT_DESKTOP: u32 = 0x0040;
const JOB_OBJECT_UILIMIT_EXITWINDOWS: u32 = 0x0080;

#[repr(C)]
struct SidAndAttributes {
    sid: *mut c_void,
    attributes: u32,
}

#[repr(C)]
struct SecurityCapabilities {
    container: *mut c_void,
    capabilities: *mut SidAndAttributes,
    count: u32,
    reserved: u32,
}

#[repr(C)]
struct SecurityAttributes {
    length: u32,
    descriptor: *mut c_void,
    inherit: i32,
}

#[repr(C)]
struct StartupInfoW {
    cb: u32,
    reserved: *mut u16,
    desktop: *mut u16,
    title: *mut u16,
    x: u32,
    y: u32,
    x_size: u32,
    y_size: u32,
    x_chars: u32,
    y_chars: u32,
    fill: u32,
    flags: u32,
    show: u16,
    cb_reserved2: u16,
    reserved2: *mut u8,
    stdin: Handle,
    stdout: Handle,
    stderr: Handle,
}

#[repr(C)]
struct StartupInfoExW {
    startup: StartupInfoW,
    attributes: *mut c_void,
}

#[repr(C)]
struct ProcessInformation {
    process: Handle,
    thread: Handle,
    pid: u32,
    tid: u32,
}

/// PROCESS_POWER_THROTTLING_STATE.
#[repr(C)]
struct PowerThrottling {
    version: u32,
    control: u32,
    state: u32,
}

#[repr(C)]
struct BasicLimits {
    per_process_time: i64,
    per_job_time: i64,
    flags: u32,
    min_working_set: usize,
    max_working_set: usize,
    active_processes: u32,
    affinity: usize,
    priority_class: u32,
    scheduling_class: u32,
}

#[repr(C)]
struct IoCounters {
    counts: [u64; 6],
}

#[repr(C)]
struct ExtendedLimits {
    basic: BasicLimits,
    io: IoCounters,
    process_memory: usize,
    job_memory: usize,
    peak_process_memory: usize,
    peak_job_memory: usize,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn InitializeProcThreadAttributeList(list: *mut c_void, count: u32, flags: u32, size: *mut usize) -> i32;
    fn UpdateProcThreadAttribute(list: *mut c_void, flags: u32, attribute: usize, value: *const c_void, size: usize, previous: *mut c_void, returned: *mut usize) -> i32;
    fn DeleteProcThreadAttributeList(list: *mut c_void);
    fn CreateProcessW(app: *const u16, cmd: *mut u16, pa: *const c_void, ta: *const c_void, inherit: i32, flags: u32, env: *const c_void, dir: *const u16, si: *const StartupInfoW, pi: *mut ProcessInformation) -> i32;
    fn CreatePipe(read: *mut Handle, write: *mut Handle, sa: *const SecurityAttributes, size: u32) -> i32;
    fn CreateFileW(name: *const u16, access: u32, share: u32, sa: *const SecurityAttributes, disposition: u32, flags: u32, template: Handle) -> Handle;
    fn DuplicateHandle(from: Handle, handle: Handle, to: Handle, copy: *mut Handle, access: u32, inherit: i32, options: u32) -> i32;
    fn SetHandleInformation(handle: Handle, mask: u32, flags: u32) -> i32;
    fn GetCurrentProcess() -> Handle;
    fn CreateJobObjectW(sa: *const c_void, name: *const u16) -> Handle;
    fn SetInformationJobObject(job: Handle, class: u32, info: *const c_void, len: u32) -> i32;
    fn TerminateJobObject(job: Handle, code: u32) -> i32;
    fn WaitForSingleObject(handle: Handle, ms: u32) -> u32;
    fn GetExitCodeProcess(process: Handle, code: *mut u32) -> i32;
    fn CloseHandle(handle: Handle) -> i32;
    fn GetErrorMode() -> u32;
    fn SetErrorMode(mode: u32) -> u32;
    fn ResumeThread(thread: Handle) -> u32;
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> Handle;
    fn SetProcessInformation(process: Handle, class: u32, info: *const c_void, size: u32) -> i32;
    fn SetPriorityClass(process: Handle, class: u32) -> i32;
    fn GetPriorityClass(process: Handle) -> u32;
    fn GetProcessInformation(process: Handle, class: u32, info: *mut c_void, size: u32) -> i32;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    #[test]
    fn arguments_come_back_as_they_went() {
        let line = |args: &[&str]| {
            let mut out = String::new();
            for (i, a) in args.iter().enumerate() {
                if i > 0 {
                    out.push(' ');
                }
                quote(a, &mut out);
            }
            out
        };
        assert_eq!(line(&["plain", "two words", ""]), r#"plain "two words" """#);
        assert_eq!(line(&[r#"say "hi""#]), r#""say \"hi\"""#);
        assert_eq!(line(&[r"C:\a dir\"]), r#""C:\a dir\\""#);
        assert_eq!(line(&[r"C:\plain\path"]), r"C:\plain\path");
    }

    /// cmd.exe, started as a helper: what it echoes comes back up its pipe, and it can't start a program of its own.
    #[test]
    fn a_helper_says_what_it_says_and_can_start_nothing() {
        let cmd = PathBuf::from(std::env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".into()));
        let mut child = Command::new(&cmd).args(["/c", "echo", "hello"]).stdout(Stdio::Piped).mitigations(mitigate::THEIRS).spawn().expect("cmd starts");
        let mut said = String::new();
        child.stdout.take().unwrap().read_to_string(&mut said).unwrap();
        assert_eq!(said.trim(), "hello");
        assert_eq!(child.wait(), 0);
        // whoami.exe is a program of its own: refused.
        let mut child = Command::new(&cmd).args(["/c", "whoami"]).stdout(Stdio::Piped).stderr(Stdio::Piped).mitigations(mitigate::THEIRS).spawn().unwrap();
        let mut said = String::new();
        child.stdout.take().unwrap().read_to_string(&mut said).unwrap();
        assert_ne!(child.wait(), 0, "it ran whoami: {said}");
    }

    /// Helpers started while programs are started the std way on another thread, `apart` or not, for `secs`: how many helpers'
    /// output pipes stayed open after the helper ended, of how many, with how many started the other way. Each of those lives
    /// until its stdin's closed (cmd reads its commands from it), a dozen at a time, holding whatever it inherited.
    fn held_open(through_apart: bool, secs: u64) -> (usize, usize, usize) {
        let cmd = PathBuf::from(std::env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".into()));
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (stopped, theirs) = (stop.clone(), cmd.clone());
        let other = std::thread::spawn(move || {
            let mut started = 0;
            let mut alive: std::collections::VecDeque<std::process::Child> = Default::default();
            while !stopped.load(std::sync::atomic::Ordering::Relaxed) {
                let mut c = std::process::Command::new(&theirs);
                c.stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
                let c = if through_apart { apart(|| c.spawn()) } else { c.spawn() }.unwrap();
                started += 1;
                alive.push_back(c);
                // Each lives about half a second, longer than a helper's pipe is waited on.
                std::thread::sleep(std::time::Duration::from_millis(10));
                if alive.len() >= 50 {
                    let mut oldest = alive.pop_front().unwrap();
                    drop(oldest.stdin.take());
                    let _ = oldest.wait();
                }
            }
            for mut c in alive {
                drop(c.stdin.take());
                let _ = c.wait();
            }
            started
        });
        let (mut open, mut helpers) = (0, 0);
        let began = std::time::Instant::now();
        while began.elapsed() < std::time::Duration::from_secs(secs) {
            let mut child = Command::new(&cmd).args(["/c", "exit"]).stdout(Stdio::Piped).mitigations(mitigate::THEIRS).spawn().unwrap();
            // Ended: its end of the pipe is closed, unless another process has it too.
            child.wait();
            let (reader, mut said) = (child.stdout.take().unwrap(), Vec::new());
            let read = std::thread::spawn(move || {
                let mut reader = reader;
                reader.read_to_end(&mut said).map(|_| ())
            });
            let t = std::time::Instant::now();
            while !read.is_finished() && t.elapsed() < std::time::Duration::from_millis(200) {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            open += usize::from(!read.is_finished());
            helpers += 1;
            // One held open is let go when what holds it ends, as they all do here.
            let _ = read.join();
        }
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        (open, helpers, other.join().unwrap())
    }

    /// A program started the std way while a helper's started (`apart`) doesn't get the helper's pipes: it would hold them open
    /// after the helper ended, and whoever reads the helper would never hear it end.
    #[test]
    fn what_starts_apart_gets_no_helpers_pipes() {
        let (open, helpers, theirs) = held_open(true, 3);
        assert!(helpers > 5 && theirs > 10, "{helpers} helpers, {theirs} others");
        assert_eq!(open, 0, "{open} of {helpers} helpers' pipes stayed open after them");
        // And the same, not `apart`, does get them: else this would measure nothing.
        let (open, helpers, _) = held_open(false, 3);
        assert!(open > 0, "none of {helpers} helpers' pipes stayed open, even without `apart`");
    }

    /// Waiting a while: None while it's going, its code once it's ended.
    #[test]
    fn a_wait_can_give_up() {
        let cmd = PathBuf::from(std::env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".into()));
        // cmd waits on its stdin, which is kept open here, until it's killed.
        let mut child = Command::new(&cmd).stdin(Stdio::Piped).stdout(Stdio::Piped).mitigations(mitigate::THEIRS).spawn().unwrap();
        let started = std::time::Instant::now();
        assert_eq!(child.wait_timeout(std::time::Duration::from_millis(200)), None);
        assert!(started.elapsed() >= std::time::Duration::from_millis(190));
        child.kill();
        assert_eq!(child.wait_timeout(std::time::Duration::from_secs(10)), Some(1));
    }

    /// What `handle` may be used for: its access rights, as the kernel has them.
    fn allows(handle: Handle) -> u32 {
        #[link(name = "ntdll")]
        unsafe extern "system" {
            fn NtQueryObject(handle: Handle, class: i32, info: *mut c_void, len: u32, got: *mut u32) -> i32;
        }
        // OBJECT_BASIC_INFORMATION: 56 bytes, whose second number is the rights.
        let mut info = [0u32; 14];
        assert_eq!(unsafe { NtQueryObject(handle, 0, info.as_mut_ptr().cast(), 56, null_mut()) }, 0);
        info[1]
    }

    /// One handed to another process can be waited for and ended there, and nothing else done to it.
    #[test]
    fn whoevers_handed_one_may_wait_for_it_and_end_it_and_no_more() {
        let cmd = PathBuf::from(std::env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".into()));
        let mut child = Command::new(&cmd).stdin(Stdio::Piped).stdout(Stdio::Piped).mitigations(mitigate::THEIRS).spawn().unwrap();
        // To this process itself, as if it were the other.
        let (process, job) = child.hand_to(unsafe { GetCurrentProcess() } as RawHandle).unwrap();
        let (process, job) = (Owned(process as Handle), Owned(job as Handle));
        // What each allows, as Windows has it: nothing that writes in it, starts code in it or lets it out of its job. (A stronger one
        // made from it is up to who asks: this process may, as it may open any of its own; one in a sandbox may not.)
        assert_eq!(allows(process.0), SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION);
        assert_eq!(allows(job.0), JOB_OBJECT_TERMINATE);
        assert_eq!(unsafe { WaitForSingleObject(process.0, 0) }, 0x102, "still going");
        assert_ne!(unsafe { TerminateJobObject(job.0, 7) }, 0);
        assert_eq!(unsafe { WaitForSingleObject(process.0, 10_000) }, 0);
        assert_eq!(child.wait_timeout(std::time::Duration::from_secs(10)), Some(7));
    }

    /// What a helper really starts with, asked of one (cmd's `set`): the short list and what it's given, whatever this process
    /// has. The block's own tests are environment.rs's.
    #[test]
    fn its_environment_is_the_short_list_and_what_its_given_whatever_its_parent_has() {
        for (name, value) in [("HTTPS_PROXY", "socks5://example:1"), ("all_proxy", "socks5://example:1"), ("PYTHONPATH", r"C:\example"), ("PMS_TWATCH_SOURCE", "example"), ("EXAMPLE_TOKEN", "hunter2")] {
            // SAFETY: tests in this file don't read these variables from other threads.
            unsafe { std::env::set_var(name, value) };
        }
        let cmd = PathBuf::from(std::env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".into()));
        let mut child = Command::new(&cmd).args(["/c", "set"]).env("PMS_GIVEN", "yes").stdout(Stdio::Piped).mitigations(mitigate::THEIRS).spawn().unwrap();
        let mut said = String::new();
        child.stdout.take().unwrap().read_to_string(&mut said).unwrap();
        child.wait();
        assert!(said.contains("PMS_GIVEN=yes"), "{said}");
        assert!(!said.contains("example") && !said.contains("hunter2"), "{said}");
        // cmd makes itself these three where it finds none.
        let cmds = ["COMSPEC", "PATHEXT", "PROMPT"];
        let mut names: Vec<String> = said.lines().filter_map(|line| line.split_once('=')).map(|(name, _)| name.to_uppercase()).filter(|name| !cmds.contains(&name.as_str())).collect();
        names.sort();
        let mut wanted: Vec<String> = SYSTEM.iter().map(|name| name.to_uppercase()).chain(FROM_PARENT.iter().filter(|name| std::env::var_os(name).is_some_and(|v| !v.is_empty())).map(|name| name.to_uppercase())).collect();
        wanted.push("PMS_GIVEN".into());
        wanted.sort();
        assert_eq!(names, wanted, "{said}");
        // And Windows' own folders are its whole PATH.
        let path = said.lines().find_map(|line| line.strip_prefix("PATH=")).expect("a PATH");
        let windows = std::env::var("SystemRoot").expect("SystemRoot").to_lowercase();
        assert!(path.split(';').all(|folder| folder.to_lowercase().starts_with(&windows)), "{path}");
        // Not in a container, its temporary files go in PimpMyShell's folder for them, not the parent's TEMP.
        if let Some(local) = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) {
            let ours = PathBuf::from(local).join("PimpMyShell").join("temp").to_string_lossy().to_lowercase();
            for name in ["TEMP=", "TMP="] {
                let temp = said.lines().find_map(|line| line.get(..name.len()).filter(|n| n.eq_ignore_ascii_case(name)).map(|_| line[name.len()..].to_lowercase())).expect(name);
                assert_eq!(temp, ours, "{name}");
            }
        }
    }

    /// A program that needs user32, started without win32k, can't set user32 up: it ends there, saying so in its exit code
    /// (STATUS_DLL_INIT_FAILED), and puts no box on the desktop that would keep it waiting for a click.
    #[test]
    fn one_that_cant_start_ends_without_a_box() {
        let notepad = PathBuf::from(std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into())).join("System32").join("notepad.exe");
        let mut child = Command::new(&notepad).mitigations(mitigate::THEIRS | mitigate::NO_WIN32K).spawn().expect("it's made");
        let until = std::time::Instant::now() + std::time::Duration::from_secs(15);
        let code = loop {
            if let Some(code) = child.try_wait() {
                break code;
            }
            if std::time::Instant::now() > until {
                child.kill();
                panic!("it's still there: waiting on a box?");
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        };
        assert_eq!(code, 0xC000_0142);
    }

    /// Started in efficiency mode, it's in it from the start, and can be taken out and put back; this process can too.
    #[test]
    fn efficiency_mode_is_had_from_the_start_and_can_be_changed() {
        let cmd = PathBuf::from(std::env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".into()));
        let both = power::EFFICIENT | power::COARSE_TIMERS;
        let mut child = Command::new(&cmd).stdin(Stdio::Piped).stdout(Stdio::Piped).mitigations(mitigate::THEIRS).power(both).spawn().unwrap();
        // Before 22H2 nothing can be asked: then there's nothing to see here.
        if child.power().is_some() {
            assert_eq!(child.power(), Some(both));
            assert_eq!(power_of_process(child.id()), Some(both));
            assert!(child.set_power(power::WINDOWS));
            assert_eq!(child.power(), Some(power::WINDOWS));
            assert!(child.set_power(power::EFFICIENT));
            assert_eq!(child.power(), Some(power::EFFICIENT), "what's left out isn't kept from before");
            assert!(child.set_power(power::FULL_SPEED));
            assert_eq!(child.power(), Some(power::FULL_SPEED), "asked never to be in it");
            assert!(child.set_power(power::EFFICIENT | power::BEHIND));
            assert_eq!(child.power(), Some(power::EFFICIENT | power::BEHIND), "and behind everybody, as well");
            assert!(child.set_power(power::EFFICIENT));
            assert_eq!(child.power(), Some(power::EFFICIENT), "and no longer");
            assert!(child.set_power(power::WINDOWS));
            assert_eq!(child.power(), Some(power::WINDOWS), "and left to Windows again");
        }
        // And it runs: it echoes what it's told.
        let mut stdin = child.stdin.take().unwrap();
        let _ = stdin.write_all(b"echo awake\r\nexit\r\n");
        drop(stdin);
        let mut said = String::new();
        child.stdout.take().unwrap().read_to_string(&mut said).unwrap();
        assert!(said.contains("awake"), "{said}");
        assert_eq!(child.wait(), 0);
        let me = unsafe { GetCurrentProcess() };
        let mine = power_of(me);
        assert!(set_own_power(both));
        if mine.is_some() {
            assert_eq!(power_of(me), Some(both));
        }
        set_own_power(mine.unwrap_or(power::WINDOWS));
    }

    #[test]
    fn dropped_it_ends() {
        let cmd = PathBuf::from(std::env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".into()));
        let mut child = Command::new(&cmd).stdin(Stdio::Piped).stdout(Stdio::Piped).mitigations(mitigate::THEIRS).spawn().unwrap();
        let (mut stdin, process) = (child.stdin.take().unwrap(), child.handle() as usize);
        let mut copy = null_mut();
        unsafe { DuplicateHandle(GetCurrentProcess(), process as Handle, GetCurrentProcess(), &mut copy, 0, 0, DUPLICATE_SAME_ACCESS) };
        let _ = stdin.write_all(b"rem still here\r\n");
        assert!(child.try_wait().is_none(), "it waits for more");
        drop(child);
        assert_eq!(unsafe { WaitForSingleObject(copy, 5000) }, 0, "its job closed, and it ended");
        unsafe { CloseHandle(copy) };
    }

    /// A helper kept from fonts but Windows' own, and from images marked low (as ROCK is), has both, as Windows says of it; and
    /// one that isn't, neither.
    #[test]
    fn fonts_and_low_label_images_can_be_kept_from_it() {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetProcessMitigationPolicy(process: Handle, policy: i32, buffer: *mut c_void, length: usize) -> i32;
        }
        // PROCESS_MITIGATION_POLICY's ProcessFontDisablePolicy and ProcessImageLoadPolicy.
        const FONTS: i32 = 9;
        const IMAGES: i32 = 10;
        let cmd = PathBuf::from(std::env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".into()));
        for kept in [true, false] {
            let extra = if kept { mitigate::NO_FONTS | mitigate::NO_LOW_LABEL_IMAGES } else { 0 };
            let mut child = Command::new(&cmd).stdin(Stdio::Piped).stdout(Stdio::Piped).mitigations(mitigate::THEIRS | extra).spawn().unwrap();
            let policy = |which: i32| {
                let mut flags = 0u32;
                assert_ne!(unsafe { GetProcessMitigationPolicy(child.handle(), which, (&raw mut flags).cast(), 4) }, 0, "Windows says");
                flags
            };
            // DisableNonSystemFonts; NoRemoteImages (THEIRS has it) and NoLowMandatoryLabelImages.
            assert_eq!(policy(FONTS) & 1, u32::from(kept), "fonts, kept {kept}");
            assert_eq!(policy(IMAGES) & 3, if kept { 3 } else { 1 }, "images, kept {kept}");
            child.kill();
        }
    }
}
