use std::{path::{Path, PathBuf}, process::{Command, Stdio}, thread, time::{Duration, Instant}};

// A Windows job owns yt-dlp and the FFmpeg processes it starts.
pub struct ProcessTree {
    child: std::process::Child,
    #[cfg(windows)]
    job: windows_sys::Win32::Foundation::HANDLE,
}

// Windows handles can be used from any thread. Access to the child is serialized.
#[cfg(windows)]
unsafe impl Send for ProcessTree {}

impl ProcessTree {
    pub fn attach(mut child: std::process::Child) -> std::io::Result<Self> {
        #[cfg(windows)]
        {
            use std::{os::windows::io::AsRawHandle, ptr};
            use windows_sys::Win32::{Foundation::CloseHandle, System::JobObjects::*};
            unsafe {
                let job = CreateJobObjectW(ptr::null(), ptr::null());
                if job.is_null() { let _ = child.kill(); let _ = child.wait(); return Err(std::io::Error::last_os_error()); }
                let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
                info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                if SetInformationJobObject(job, JobObjectExtendedLimitInformation, &info as *const _ as _, std::mem::size_of_val(&info) as u32) == 0
                    || AssignProcessToJobObject(job, child.as_raw_handle() as _) == 0 {
                    let error = std::io::Error::last_os_error();
                    CloseHandle(job);
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(error);
                }
                return Ok(Self { child, job });
            }
        }
        #[cfg(not(windows))]
        Ok(Self { child })
    }
    pub fn kill(&mut self) -> std::io::Result<()> {
        #[cfg(windows)]
        unsafe {
            use windows_sys::Win32::System::JobObjects::*;
            if TerminateJobObject(self.job, 1) == 0 {
                return Err(std::io::Error::last_os_error());
            }
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                let mut info: JOBOBJECT_BASIC_ACCOUNTING_INFORMATION = std::mem::zeroed();
                if QueryInformationJobObject(self.job, JobObjectBasicAccountingInformation,
                    &mut info as *mut _ as _, std::mem::size_of_val(&info) as u32, std::ptr::null_mut()) == 0 {
                    return Err(std::io::Error::last_os_error());
                }
                if info.ActiveProcesses == 0 { break; }
                if Instant::now() >= deadline { return Err(std::io::Error::new(std::io::ErrorKind::TimedOut, "process tree termination timed out")); }
                thread::sleep(Duration::from_millis(20));
            }
            Ok(())
        }
        #[cfg(not(windows))]
        self.child.kill()
    }
    pub fn try_wait(&mut self) -> std::io::Result<Option<std::process::ExitStatus>> { self.child.try_wait() }
    pub fn wait(&mut self) -> std::io::Result<std::process::ExitStatus> { self.child.wait() }
}

#[cfg(windows)]
impl Drop for ProcessTree {
    fn drop(&mut self) { unsafe { windows_sys::Win32::Foundation::CloseHandle(self.job); } }
}

pub fn hide_console(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    #[cfg(not(windows))]
    let _ = command;
}
pub fn find_executable(configured: Option<&str>, name: &str) -> Result<PathBuf, String> {
    if let Some(path) = configured.map(str::trim).filter(|p| !p.is_empty()) { let p = PathBuf::from(path); if p.is_file() { return Ok(p); } return Err(format!("설정한 실행 파일을 찾을 수 없습니다: {path}")); }
    let extensions = if cfg!(windows) { vec![".exe", ".cmd", ".bat", ""] } else { vec![""] };
    for dir in std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()) { for ext in &extensions { let candidate = dir.join(format!("{name}{ext}")); if candidate.is_file() { return Ok(candidate); } } }
    Err(format!("{name}을(를) PATH에서 찾지 못했습니다. 설치하거나 실행 파일 경로를 설정하세요."))
}
pub fn find_executable_with_app_dir(configured:Option<&str>,name:&str,app_bin_dir:&Path)->Result<PathBuf,String>{if configured.is_some(){return find_executable(configured,name)}let extensions=if cfg!(windows){vec![".exe",""]}else{vec![""]};for ext in &extensions{let candidate=app_bin_dir.join(format!("{name}{ext}"));if candidate.is_file(){return Ok(candidate)}}find_executable(None,name)}
pub fn run_version(executable: &Path, arg: &str) -> Result<String, String> {
    let mut command = Command::new(executable);
    hide_console(&mut command);
    let mut child = command.arg(arg).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("프로그램 실행 실패: {e}"))?;
    let started = Instant::now();
    loop {
        if child.try_wait().map_err(|e| format!("프로그램 상태 확인 실패: {e}"))?.is_some() { break; }
        if started.elapsed() >= Duration::from_secs(8) { let _ = child.kill(); let _ = child.wait(); return Err("프로그램 확인 시간이 초과되었습니다(8초).".into()); }
        thread::sleep(Duration::from_millis(40));
    }
    let output = child.wait_with_output().map_err(|e| format!("프로그램 출력 확인 실패: {e}"))?;
    if !output.status.success() { return Err(format!("프로그램이 오류 코드 {:?}로 종료되었습니다.", output.status.code())); }
    let text = String::from_utf8_lossy(&output.stdout).lines().next().unwrap_or("").trim().to_string();
    if text.is_empty() { return Err("버전 정보를 반환하지 않았습니다.".into()); }
    Ok(text)
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use windows_sys::Win32::System::JobObjects::{
        QueryInformationJobObject, JobObjectBasicAccountingInformation, JOBOBJECT_BASIC_ACCOUNTING_INFORMATION,
    };

    fn active_processes(tree: &ProcessTree) -> u32 {
        let mut info: JOBOBJECT_BASIC_ACCOUNTING_INFORMATION = unsafe { std::mem::zeroed() };
        let ok = unsafe { QueryInformationJobObject(tree.job, JobObjectBasicAccountingInformation,
            &mut info as *mut _ as _, std::mem::size_of_val(&info) as u32, std::ptr::null_mut()) };
        assert_ne!(ok, 0);
        info.ActiveProcesses
    }

    #[test]
    fn cancellation_terminates_child_processes() {
        let mut command = Command::new("cmd.exe");
        hide_console(&mut command);
        let child = command.args(["/d", "/c", "ping -n 30 127.0.0.1"])
            .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
        let mut tree = ProcessTree::attach(child).unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while active_processes(&tree) < 2 && Instant::now() < deadline { thread::sleep(Duration::from_millis(20)); }
        assert!(active_processes(&tree) >= 2, "test child did not start");
        tree.kill().unwrap();
        tree.wait().unwrap();
        while active_processes(&tree) != 0 && Instant::now() < deadline { thread::sleep(Duration::from_millis(20)); }
        assert_eq!(active_processes(&tree), 0);
    }
}
