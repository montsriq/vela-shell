//! A second, tiny process that waits for the first one to end. However that happens, the
//! Windows taskbar comes back.
use smooth_platform::{taskbar, util};
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::time::Duration;
use windows::core::HSTRING;
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::*;

/// What a program that has panicked ends with.
pub const PANIC: u32 = 101;

fn conflicts(name: &str) -> bool {
    ["WinRust-Custom.exe", "smooth.exe", "topbar.exe", "reshell.exe", "rs-launcher.exe"].iter().any(|other| name.eq_ignore_ascii_case(other))
}

// Не закрываем конкурирующую оболочку и не перехватываем её сочетания.
fn occupied() -> windows::core::Result<bool> {
    use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
    use windows::Win32::UI::WindowsAndMessaging::FindWindowW;
    use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
    unsafe {
        if FindWindowW(windows::core::w!("SmoothShellHost"), None).is_ok() || FindWindowW(windows::core::w!("topbar"), None).is_ok() {
            return Ok(true);
        }
        let mut own = 0;
        ProcessIdToSessionId(std::process::id(), &mut own)?;
        let list = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if list == windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE {
            return Err(windows::core::Error::from_thread());
        }
        let mut proc = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(list, &mut proc);
        let mut found = more == 0;
        while more != 0 {
            let end = proc.szExeFile.iter().position(|&x| x == 0).unwrap_or(proc.szExeFile.len());
            let mut session = 0;
            if conflicts(&String::from_utf16_lossy(&proc.szExeFile[..end])) &&
                (ProcessIdToSessionId(proc.th32ProcessID, &mut session).is_err() || session == own) {
                found = true;
                break;
            }
            more = Process32NextW(list, &mut proc);
        }
        windows_sys::Win32::Foundation::CloseHandle(list);
        Ok(found)
    }
}

pub fn require_free_shell() {
    if occupied().unwrap_or(true) {
        eprintln!("Закройте WinRust Custom, Smooth, topbar, ReShell и rs-launcher перед переключением.");
        std::process::exit(3);
    }
}

#[test]
fn background_index_and_desktop_are_not_shell_owners() {
    assert!(conflicts("Smooth.EXE") && conflicts("RS-Launcher.exe"));
    assert!(conflicts("WinRust-Custom.exe"));
    assert!(!conflicts("rs.exe") && !conflicts("explorer.exe") && !conflicts("arke.exe"));
}

fn spawn(how: &str, pid: u32) -> std::io::Result<()> {
    Command::new(std::env::current_exe()?).args([how, &pid.to_string()])
        .creation_flags(CREATE_NEW_PROCESS_GROUP.0 | DETACHED_PROCESS.0).spawn()?;
    Ok(())
}
fn ready(pid: u32) -> HSTRING {
    HSTRING::from(format!("Local\\VelaGuard-{pid}"))
}
pub fn start() -> bool {
    let pid = std::process::id();
    unsafe {
        let Ok(event) = CreateEventW(None, true, false, &ready(pid)) else { return false };
        let ok = GetLastError() != ERROR_ALREADY_EXISTS && spawn("--guard", pid).is_ok() && WaitForSingleObject(event, 5000) == WAIT_OBJECT_0;
        let _ = CloseHandle(event);
        ok
    }
}
/// The guard is started by a process that ends at once. That way it belongs to nobody, and
/// "End process tree" in Task Manager does not reach it.
pub fn detach(pid: u32) {
    if spawn("--watch", pid).is_err() { std::process::exit(6); }
}

/// The guard itself.
pub fn watch(pid: u32) {
    let code = unsafe {
        let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return };
        let Ok(event) = OpenEventW(EVENT_MODIFY_STATE, false, &ready(pid)) else {
            let _ = CloseHandle(p);
            return;
        };
        let sent = SetEvent(event);
        let _ = CloseHandle(event);
        if sent.is_err() { let _ = CloseHandle(p); return; }
        // Holds almost nothing in memory while it waits.
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        let started = util::now();
        WaitForSingleObject(p, INFINITE);
        let mut code = 0;
        let _ = GetExitCodeProcess(p, &mut code);
        let _ = CloseHandle(p);
        (code, util::now() - started)
    };
    // The next copy may be there already. It looks after the taskbar itself.
    if !running() {
        crate::native_banners::sync(&[]);
        taskbar::restore();
    }
    let second = Duration::from_secs(1);
    std::thread::sleep(second * 2);
    taskbar::settle();
    // Come back after a crash, but not in circles, and not when somebody ended it on purpose.
    let (code, lived) = code;
    if (code == PANIC || code >= 0xC000_0000) && lived > 60 {
        if let Ok(exe) = std::env::current_exe() {
            let _ = Command::new(exe).arg("--shell").spawn();
        }
        return;
    }
    // Explorer itself may be down, or just starting. Wait until there is a taskbar to give back,
    // unless another copy has taken over.
    for _ in 0..600 {
        if !taskbar::hidden() || running() {
            break;
        }
        std::thread::sleep(second);
        taskbar::restore();
        if !taskbar::hidden() {
            std::thread::sleep(second * 2);
            taskbar::settle();
        }
    }
}

/// Each data folder has its own instance.
fn name() -> HSTRING {
    let id = util::data_dir().to_string_lossy().to_lowercase().bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    HSTRING::from(format!("Local\\VelaShell-{id:016x}"))
}
fn running() -> bool {
    unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, &name()).map(|m| CloseHandle(m)).is_ok() }
}
/// `true` when this is the only instance using this data folder.
pub fn alone() -> bool {
    unsafe {
        let Ok(m) = CreateMutexW(None, false, &name()) else { return false };
        // Kept open until the process ends, but not if it belongs to somebody else: it would outlive them.
        let ours = GetLastError() != ERROR_ALREADY_EXISTS;
        if !ours {
            let _ = CloseHandle(m);
        }
        ours
    }
}
/// Wait for a process to end, but not for longer than that.
pub fn ended(pid: u32, time: Duration) -> bool {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) else { return true };
        let gone = WaitForSingleObject(p, time.as_millis() as u32) == WAIT_OBJECT_0;
        let _ = CloseHandle(p);
        gone
    }
}
