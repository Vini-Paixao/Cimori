//! Runs a scheduled Windows command without a console and keeps one line of output.
use std::time::Duration;

#[derive(Debug, Clone, PartialEq)]
pub struct CommandOutcome {
    pub code: Option<i32>,
    pub error_line: Option<String>,
}

pub fn run(command: &str, timeout: Duration) -> CommandOutcome {
    #[cfg(windows)]
    {
        win::run(command, timeout)
    }
    #[cfg(not(windows))]
    {
        let _ = (command, timeout);
        CommandOutcome { code: None, error_line: None }
    }
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::io::Read;
    use std::os::windows::{io::{AsRawHandle, FromRawHandle, OwnedHandle}, process::CommandExt};
    use std::process::{Child, Command, Stdio};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::thread;
    use std::time::Instant;
    use windows::Win32::{Foundation::HANDLE, System::{
        Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next},
        JobObjects::{AssignProcessToJobObject, CreateJobObjectW, TerminateJobObject},
        Pipes::PeekNamedPipe,
        Threading::{CREATE_NO_WINDOW, CREATE_SUSPENDED, OpenThread, ResumeThread, THREAD_SUSPEND_RESUME},
    }};

    pub(super) fn run(command: &str, timeout: Duration) -> CommandOutcome {
        let Ok(mut child) = spawn_suspended(command) else {
            return CommandOutcome { code: None, error_line: None };
        };
        let started = Instant::now();
        let job = command_job(&child);
        if !resume_initial_thread(child.id()) {
            let _ = child.kill();
            let _ = child.wait();
            return CommandOutcome { code: None, error_line: None };
        }
        let stdout = child.stdout.take().expect("command stdout is piped");
        let stderr = child.stderr.take().expect("command stderr is piped");
        let finished = AtomicBool::new(false);
        thread::scope(|scope| {
            let out = scope.spawn(|| drain_output(stdout, &finished));
            let err = scope.spawn(|| drain_output(stderr, &finished));
            let code = loop {
                match child.try_wait() {
                    Ok(Some(status)) => break status.code(),
                    Ok(None) if started.elapsed() < timeout => {
                        thread::sleep(Duration::from_millis(100).min(timeout.saturating_sub(started.elapsed())));
                    }
                    _ => {
                        if let Some(job) = &job {
                            let _ = unsafe { TerminateJobObject(HANDLE(job.as_raw_handle()), 1) };
                        }
                        let _ = child.kill();
                        let _ = child.wait();
                        break None;
                    }
                }
            };
            finished.store(true, Ordering::Release);
            let stderr = err.join().ok().flatten();
            let stdout = out.join().ok().flatten();
            CommandOutcome { code, error_line: stderr.or(stdout) }
        })
    }

    fn spawn_suspended(command: &str) -> std::io::Result<Child> {
        // /S strips the outer quotes; raw_arg preserves cmd's own quoting within them.
        // Assign the job before resuming so even the first external command belongs to it.
        Command::new("cmd.exe")
            .args(["/D", "/S", "/C"])
            .raw_arg(format!("\"{command}\""))
            .creation_flags(CREATE_NO_WINDOW.0 | CREATE_SUSPENDED.0)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
    }

    fn resume_initial_thread(pid: u32) -> bool {
        // std::process::Child exposes the process handle, so find the suspended primary thread by PID.
        let Ok(snapshot) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) }) else {
            return false;
        };
        let _snapshot = unsafe { OwnedHandle::from_raw_handle(snapshot.0) };
        let mut entry = THREADENTRY32 {
            dwSize: std::mem::size_of::<THREADENTRY32>() as u32,
            ..Default::default()
        };
        let mut next = unsafe { Thread32First(snapshot, &mut entry) };
        while next.is_ok() {
            if entry.th32OwnerProcessID == pid {
                let Ok(thread) = (unsafe { OpenThread(THREAD_SUSPEND_RESUME, false, entry.th32ThreadID) }) else {
                    return false;
                };
                let _thread = unsafe { OwnedHandle::from_raw_handle(thread.0) };
                return unsafe { ResumeThread(thread) } != u32::MAX;
            }
            next = unsafe { Thread32Next(snapshot, &mut entry) };
        }
        false
    }

    fn command_job(child: &Child) -> Option<OwnedHandle> {
        // Keep descendants in reach on timeout. Windows can deny assignment if the host already
        // put Cimori in a restrictive job; the shell itself is still killed in that case.
        let job = unsafe { CreateJobObjectW(None, None) }.ok()?;
        let owned = unsafe { OwnedHandle::from_raw_handle(job.0) };
        unsafe { AssignProcessToJobObject(job, HANDLE(child.as_raw_handle())) }.ok()?;
        Some(owned)
    }

    fn drain_output(mut pipe: impl Read + AsRawHandle, finished: &AtomicBool) -> Option<String> {
        const LINE_MAX: usize = 4096;
        let mut buf = [0; 8192];
        let mut line = Vec::new();
        let mut first = None;
        let mut remaining = None;
        loop {
            let done = finished.load(Ordering::Acquire);
            let available = match remaining {
                Some(n) => n,
                None => {
                    let mut bytes = 0;
                    if unsafe { PeekNamedPipe(HANDLE(pipe.as_raw_handle()), None, 0, None, Some(&mut bytes), None) }.is_err() {
                        break;
                    }
                    bytes as usize
                }
            };
            if available == 0 {
                if done { break; }
                thread::sleep(Duration::from_millis(10));
                continue;
            }
            let limit = available.min(buf.len());
            let Ok(n) = pipe.read(&mut buf[..limit]) else { break };
            if n == 0 { break; }
            // A detached descendant may keep the pipe open after cmd exits.
            if done { remaining = Some(available - n); }
            if first.is_some() { continue; }
            for part in buf[..n].split_inclusive(|&byte| byte == b'\n') {
                let content = if line.is_empty() { part.trim_ascii_start() } else { part };
                line.extend_from_slice(&content[..content.len().min(LINE_MAX - line.len())]);
                if part.ends_with(b"\n") || line.len() == LINE_MAX {
                    first = nonempty_line(&line);
                    line.clear();
                    if first.is_some() { break; }
                }
            }
        }
        first.or_else(|| nonempty_line(&line))
    }

    fn nonempty_line(bytes: &[u8]) -> Option<String> {
        let text = String::from_utf8_lossy(bytes);
        let line = text.trim();
        (!line.is_empty()).then(|| line.to_owned())
    }

    #[cfg(test)]
    #[test]
    fn run_shell_waits_for_resume_before_executing() {
        let mut child = spawn_suspended("exit 42").unwrap();
        thread::sleep(Duration::from_millis(150));
        let early_exit = child.try_wait().unwrap();
        if !resume_initial_thread(child.id()) {
            let _ = child.kill();
        }
        let exit = child.wait().unwrap().code();
        assert_eq!(early_exit, None, "the shell is suspended while its job is assigned");
        assert_eq!(exit, Some(42));
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn run_reports_code_and_error() {
        assert_eq!(run("exit 0", Duration::from_secs(10)).code, Some(0));
        let r = run("echo boom 1>&2 & exit 3", Duration::from_secs(10));
        assert_eq!((r.code, r.error_line.as_deref()), (Some(3), Some("boom")));
    }

    #[test]
    fn run_times_out() {
        let started = std::time::Instant::now();
        let r = run("ping -n 30 127.0.0.1 >nul", Duration::from_secs(1));
        assert_eq!(r.code, None);
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn run_preserves_cmd_quotes_and_falls_back_to_stdout() {
        let r = run(r#"echo "first line" & echo later & exit 4"#, Duration::from_secs(10));
        assert_eq!((r.code, r.error_line.as_deref()), (Some(4), Some(r#""first line""#)));
    }
}
