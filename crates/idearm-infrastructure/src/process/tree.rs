//! Ownership of a process and everything it starts.
//!
//! On Windows the tree belongs to a Job Object whose members terminate when its
//! last handle closes, so nothing survives the IDE even when the IDE dies
//! abruptly (ADR-002). Elsewhere the process leads a process group of its own,
//! which is signalled as a whole.

use std::io;
use std::process::{Child, Command, ExitStatus};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

const POLL: Duration = Duration::from_millis(5);

pub(crate) struct ProcessTree {
    #[cfg(windows)]
    job: job::Job,
}

impl ProcessTree {
    /// Prepares the ownership of the process `command` is about to start.
    pub(crate) fn prepare(command: &mut Command) -> io::Result<Self> {
        #[cfg(windows)]
        {
            let _ = command;
            // Created before the child starts; it is assigned immediately after.
            Ok(Self {
                job: job::Job::create()?,
            })
        }
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            command.process_group(0);
            Ok(Self {})
        }
    }

    /// Owns a process that was not started through `Command`, such as the shell of a pseudo-terminal.
    #[cfg(windows)]
    pub(crate) fn owning(process: std::os::windows::io::RawHandle) -> io::Result<Self> {
        let job = job::Job::create()?;
        job.assign(process)?;
        Ok(Self { job })
    }

    /// Terminates every process of the tree, however it was started.
    #[cfg(windows)]
    pub(crate) fn terminate_all(&self) {
        self.job.terminate();
    }

    /// Takes ownership of the started process. A command that already finished needs none.
    pub(crate) fn adopt(&self, child: &mut Child) -> io::Result<()> {
        #[cfg(windows)]
        if let Err(failure) = self.job.assign(std::os::windows::io::AsRawHandle::as_raw_handle(child))
            && matches!(child.try_wait(), Ok(None))
        {
            return Err(failure);
        }
        #[cfg(unix)]
        let _ = child;
        Ok(())
    }

    /// Terminates the process and everything it started, and reports how the process ended.
    pub(crate) fn terminate(&self, child: &mut Child) -> Option<ExitStatus> {
        #[cfg(windows)]
        self.job.terminate();
        #[cfg(unix)]
        {
            signal_group(child, libc::SIGTERM);
            if let Some(status) = wait_for(child, Duration::from_millis(500)) {
                // The leader is gone; whatever it left behind in its group goes too.
                signal_group(child, libc::SIGKILL);
                return Some(status);
            }
            signal_group(child, libc::SIGKILL);
        }
        let _ = child.kill();
        wait_for(child, Duration::from_secs(2))
    }
}

#[cfg(unix)]
fn signal_group(child: &Child, signal: libc::c_int) {
    if let Ok(group) = libc::pid_t::try_from(child.id()) {
        // SAFETY: signalling a process group has no memory-safety requirements.
        unsafe { libc::kill(-group, signal) };
    }
}

/// How the process ended, waiting up to `timeout` for it.
pub(crate) fn wait_for(child: &mut Child, timeout: Duration) -> Option<ExitStatus> {
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Some(status),
            Ok(None) if Instant::now() < deadline => thread::sleep(POLL),
            _ => return None,
        }
    }
}

/// The exit code of a process other threads may stop meanwhile, waiting up to
/// `timeout` for it: the process is only held for an instant at a time.
pub(crate) fn wait_shared(child: &Mutex<Child>, timeout: Duration) -> Option<i32> {
    let deadline = Instant::now() + timeout;
    loop {
        let status = child.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).try_wait();
        match status {
            Ok(Some(status)) => return Some(exit_code(status)),
            Ok(None) if Instant::now() < deadline => thread::sleep(POLL),
            _ => return None,
        }
    }
}

/// The exit code of a finished process; one ended by a signal reports 128 plus the signal, as a shell does.
pub(crate) fn exit_code(status: ExitStatus) -> i32 {
    #[cfg(unix)]
    if let Some(signal) = std::os::unix::process::ExitStatusExt::signal(&status) {
        return 128 + signal;
    }
    status.code().unwrap_or(-1)
}

#[cfg(windows)]
mod job {
    use std::ffi::c_void;
    use std::io;
    use std::os::windows::io::RawHandle;
    use std::ptr;

    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation, SetInformationJobObject,
        TerminateJobObject,
    };

    /// A Job Object whose processes terminate when it is dropped.
    pub(super) struct Job(HANDLE);

    // SAFETY: a job handle may be used and closed from any thread.
    unsafe impl Send for Job {}
    // SAFETY: the kernel serialises operations on the handle.
    unsafe impl Sync for Job {}

    impl Job {
        pub(super) fn create() -> io::Result<Self> {
            // SAFETY: both arguments may be null: default security and no name.
            let handle = unsafe { CreateJobObjectW(ptr::null(), ptr::null()) };
            if handle.is_null() {
                return Err(io::Error::last_os_error());
            }
            let job = Self(handle);
            // SAFETY: an all-zero limit structure is valid and means "no limits".
            let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            // SAFETY: `limits` is a JOBOBJECT_EXTENDED_LIMIT_INFORMATION of the size passed.
            let set = unsafe {
                SetInformationJobObject(
                    job.0,
                    JobObjectExtendedLimitInformation,
                    (&raw const limits).cast::<c_void>(),
                    size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                )
            };
            if set == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(job)
        }

        pub(super) fn assign(&self, process: RawHandle) -> io::Result<()> {
            // SAFETY: both handles are open for as long as their owners live.
            let assigned = unsafe { AssignProcessToJobObject(self.0, process as HANDLE) };
            if assigned == 0 {
                Err(io::Error::last_os_error())
            } else {
                Ok(())
            }
        }

        pub(super) fn terminate(&self) {
            // SAFETY: the handle is open.
            unsafe { TerminateJobObject(self.0, 1) };
        }
    }

    impl Drop for Job {
        fn drop(&mut self) {
            // SAFETY: the handle is open and closed exactly once.
            unsafe { CloseHandle(self.0) };
        }
    }
}
