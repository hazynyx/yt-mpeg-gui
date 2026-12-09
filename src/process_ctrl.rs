use std::process::Child;

#[cfg(unix)]
pub fn configure_child_process(cmd: &mut std::process::Command) {
    use std::os::unix::process::CommandExt;
    cmd.process_group(0);
}

#[cfg(windows)]
pub fn configure_child_process(cmd: &mut std::process::Command) {
    crate::paths::hide_console_window(cmd);
}

#[cfg(unix)]
pub fn suspend_process_tree(pid: u32) -> Result<(), String> {
    let pgid = pid as libc::pid_t;
    let rc = unsafe { libc::killpg(pgid, libc::SIGSTOP) };
    if rc == 0 {
        Ok(())
    } else {
        // Fallback to single pid if process group is unavailable
        let rc2 = unsafe { libc::kill(pgid, libc::SIGSTOP) };
        if rc2 == 0 {
            Ok(())
        } else {
            Err(format!("Failed to pause process {pid}"))
        }
    }
}

#[cfg(unix)]
pub fn resume_process_tree(pid: u32) -> Result<(), String> {
    let pgid = pid as libc::pid_t;
    let rc = unsafe { libc::killpg(pgid, libc::SIGCONT) };
    if rc == 0 {
        Ok(())
    } else {
        let rc2 = unsafe { libc::kill(pgid, libc::SIGCONT) };
        if rc2 == 0 {
            Ok(())
        } else {
            Err(format!("Failed to resume process {pid}"))
        }
    }
}

#[cfg(unix)]
pub fn terminate_pid_tree(root_pid: u32) {
    let pgid = root_pid as libc::pid_t;
    unsafe {
        let _ = libc::killpg(pgid, libc::SIGKILL);
        let _ = libc::killpg(pgid, libc::SIGCONT);
        let _ = libc::kill(pgid, libc::SIGKILL);
        let _ = libc::kill(pgid, libc::SIGCONT);
    }
}

#[cfg(unix)]
pub fn terminate_process_tree(child: &mut Child) {
    terminate_pid_tree(child.id());
    let _ = child.kill();
    let _ = child.wait();
}

#[cfg(windows)]
fn collect_descendant_pids(root_pid: u32) -> Vec<u32> {
    use std::collections::{HashMap, VecDeque};
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };

    let mut children_map: HashMap<u32, Vec<u32>> = HashMap::new();
    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snap != INVALID_HANDLE_VALUE && !snap.is_null() {
        let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        if unsafe { Process32FirstW(snap, &mut entry) } != 0 {
            loop {
                children_map
                    .entry(entry.th32ParentProcessID)
                    .or_default()
                    .push(entry.th32ProcessID);
                if unsafe { Process32NextW(snap, &mut entry) } == 0 {
                    break;
                }
            }
        }
        unsafe {
            CloseHandle(snap);
        }
    }

    let mut result = Vec::new();
    let mut queue = VecDeque::new();
    queue.push_back(root_pid);
    while let Some(pid) = queue.pop_front() {
        if !result.contains(&pid) {
            result.push(pid);
            if let Some(kids) = children_map.get(&pid) {
                for &k in kids {
                    queue.push_back(k);
                }
            }
        }
    }
    result
}

#[cfg(windows)]
fn set_threads_suspended(pids: &[u32], suspend: bool) -> Result<(), String> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Thread32First, Thread32Next, TH32CS_SNAPTHREAD, THREADENTRY32,
    };
    use windows_sys::Win32::System::Threading::{
        OpenThread, ResumeThread, SuspendThread, THREAD_SUSPEND_RESUME,
    };

    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) };
    if snap == INVALID_HANDLE_VALUE || snap.is_null() {
        return Err("Failed to snapshot threads".to_string());
    }

    let mut entry: THREADENTRY32 = unsafe { std::mem::zeroed() };
    entry.dwSize = std::mem::size_of::<THREADENTRY32>() as u32;
    let mut touched = 0usize;

    if unsafe { Thread32First(snap, &mut entry) } != 0 {
        loop {
            if pids.contains(&entry.th32OwnerProcessID) {
                let h = unsafe { OpenThread(THREAD_SUSPEND_RESUME, 0, entry.th32ThreadID) };
                if !h.is_null() {
                    unsafe {
                        if suspend {
                            SuspendThread(h);
                        } else {
                            ResumeThread(h);
                        }
                        CloseHandle(h);
                    }
                    touched += 1;
                }
            }
            if unsafe { Thread32Next(snap, &mut entry) } == 0 {
                break;
            }
        }
    }

    unsafe {
        CloseHandle(snap);
    }

    if touched == 0 {
        Err("No active process threads found".to_string())
    } else {
        Ok(())
    }
}

#[cfg(windows)]
pub fn suspend_process_tree(pid: u32) -> Result<(), String> {
    let pids = collect_descendant_pids(pid);
    set_threads_suspended(&pids, true)
}

#[cfg(windows)]
pub fn resume_process_tree(pid: u32) -> Result<(), String> {
    let pids = collect_descendant_pids(pid);
    set_threads_suspended(&pids, false)
}

#[cfg(windows)]
pub fn terminate_pid_tree(root_pid: u32) {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};

    let pids = collect_descendant_pids(root_pid);
    for pid in pids.into_iter().rev() {
        let h = unsafe { OpenProcess(PROCESS_TERMINATE, 0, pid) };
        if !h.is_null() {
            unsafe {
                let _ = TerminateProcess(h, 1);
                CloseHandle(h);
            }
        }
    }
}

#[cfg(windows)]
pub fn terminate_process_tree(child: &mut Child) {
    terminate_pid_tree(child.id());
    let _ = child.kill();
    let _ = child.wait();
}
