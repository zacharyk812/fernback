//! The apps' connection on Windows: a named pipe that only this user can open.

use super::*;
use anyhow::bail;
use std::ffi::c_void;
use std::ptr::null_mut;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader, ReadHalf, WriteHalf};
use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, LocalFree};
use windows_sys::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows_sys::Win32::Security::{GetTokenInformation, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER, TokenUser};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

const WRITE_LIMIT: Duration = Duration::from_secs(10);

/// The current user's ID, such as `S-1-5-21-...`.
fn user_id() -> Result<String> {
    let error = std::io::Error::last_os_error;
    // SAFETY: each buffer outlives the call that uses it, and everything Windows allocates is freed.
    unsafe {
        let mut token: HANDLE = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return Err(error().into());
        }
        // Larger than any token's user, and aligned for the pointers inside.
        let mut buffer = [0u64; 32];
        let mut size = 0;
        let bytes = size_of_val(&buffer) as u32;
        let found = GetTokenInformation(token, TokenUser, buffer.as_mut_ptr().cast(), bytes, &mut size);
        let failure = error();
        CloseHandle(token);
        if found == 0 {
            return Err(failure.into());
        }
        let user = &*buffer.as_ptr().cast::<TOKEN_USER>();
        let mut text = null_mut();
        if ConvertSidToStringSidW(user.User.Sid, &mut text) == 0 {
            return Err(error().into());
        }
        let length = (0..).take_while(|i| *text.add(*i) != 0).count();
        let id = String::from_utf16_lossy(std::slice::from_raw_parts(text, length));
        LocalFree(text.cast());
        Ok(id)
    }
}

/// Lets in one user and nobody else.
struct OnlyUser(*mut c_void);

// SAFETY: it's only read after it's made.
unsafe impl Send for OnlyUser {}

impl OnlyUser {
    fn new(id: &str) -> Result<Self> {
        let rule: Vec<u16> = format!("D:P(A;;GA;;;{id})").encode_utf16().chain([0]).collect();
        let mut descriptor = null_mut();
        // SAFETY: `rule` ends with a zero and outlives the call.
        let made = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                rule.as_ptr(),
                SDDL_REVISION_1,
                &mut descriptor,
                null_mut(),
            )
        };
        if made == 0 {
            bail!("can't protect the pipe: {}", std::io::Error::last_os_error());
        }
        Ok(Self(descriptor))
    }

    fn pipe(&self, name: &str, is_first: bool) -> std::io::Result<NamedPipeServer> {
        let mut attributes = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: self.0,
            bInheritHandle: 0,
        };
        let mut options = ServerOptions::new();
        // Failing when the name is taken stops another program from posing as the agent.
        options.first_pipe_instance(is_first).reject_remote_clients(true);
        // SAFETY: the attributes and descriptor are valid during the call.
        unsafe { options.create_with_security_attributes_raw(name, (&raw mut attributes).cast()) }
    }
}

impl Drop for OnlyUser {
    fn drop(&mut self) {
        // SAFETY: Windows allocated it, and nothing uses it after this.
        unsafe { LocalFree(self.0) };
    }
}

type Writer = tokio::sync::Mutex<WriteHalf<NamedPipeServer>>;

async fn send(writer: &Writer, value: &Value) -> Result<()> {
    let line = format!("{value}\n");
    let mut writer = writer.lock().await;
    // Don't let an app that stopped reading hold things up.
    Ok(tokio::time::timeout(WRITE_LIMIT, writer.write_all(line.as_bytes())).await??)
}

async fn send_changes(hub: Arc<Hub>, writer: Arc<Writer>, mut last: Value) -> Result<()> {
    let mut seen = 0;
    loop {
        let hub = hub.clone();
        let (count, status) = tokio::task::spawn_blocking(move || {
            hub.status.wait(seen, RECHECK);
            (hub.status.count(), hub.status())
        })
        .await?;
        seen = count;
        let status = status?;
        if status != last {
            send(&writer, &json!({"jsonrpc": "2.0", "method": "status", "params": status})).await?;
            last = status;
        }
    }
}

async fn talk(hub: Arc<Hub>, pipe: NamedPipeServer) -> Result<()> {
    let (reader, writer) = tokio::io::split(pipe);
    let mut reader = BufReader::new(reader);
    let writer = Arc::new(Writer::new(writer));
    let mut changes: Option<tokio::task::JoinHandle<Result<()>>> = None;
    // The pipe closes once both ends of it are dropped, so the other task must never outlive this one.
    let result = answer_all(&hub, &mut reader, &writer, &mut changes).await;
    if let Some(changes) = changes {
        changes.abort();
    }
    result
}

async fn answer_all(
    hub: &Arc<Hub>,
    reader: &mut BufReader<ReadHalf<NamedPipeServer>>,
    writer: &Arc<Writer>,
    changes: &mut Option<tokio::task::JoinHandle<Result<()>>>,
) -> Result<()> {
    loop {
        let mut line = String::new();
        let mut limited = (&mut *reader).take(MAX_REQUEST);
        let read = limited.read_line(&mut line);
        let size = match changes.as_mut() {
            // After a failed write, half a line may be sent. Closing tells the app to connect again.
            Some(changes) => tokio::select! {
                size = read => size?,
                _ = changes => bail!("status changes can't be sent any more"),
            },
            None => read.await?,
        };
        if size == 0 {
            return Ok(());
        }
        if line.trim().is_empty() {
            continue;
        }
        let asked = hub.clone();
        let (reply, subscribe) = tokio::task::spawn_blocking(move || asked.answer(&line)).await?;
        let Some(reply) = reply else { continue };
        send(writer, &reply).await?;
        if subscribe && changes.is_none() {
            let last = reply["result"].clone();
            *changes = Some(tokio::spawn(send_changes(hub.clone(), writer.clone(), last)));
        }
    }
}

/// Starts answering. Only call this while holding the agent's lock.
pub fn serve(hub: Arc<Hub>) -> Result<()> {
    let id = user_id()?;
    let name = std::env::var("FERNBACK_PIPE").unwrap_or_else(|_| format!("fernback-{id}"));
    let name = format!(r"\\.\pipe\{name}");
    let access = OnlyUser::new(&id)?;
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
    let first = {
        let _inside = runtime.enter();
        access.pipe(&name, true).with_context(|| format!("can't open {name}"))?
    };
    std::thread::spawn(move || {
        runtime.block_on(async move {
            let mut next = Some(first);
            loop {
                let pipe = match next.take() {
                    Some(pipe) => pipe,
                    None => match access.pipe(&name, false) {
                        Ok(pipe) => pipe,
                        Err(_) => {
                            tokio::time::sleep(Duration::from_millis(100)).await;
                            continue;
                        }
                    },
                };
                if pipe.connect().await.is_ok() {
                    // Have another ready before talking, so the next app always finds one.
                    next = access.pipe(&name, false).ok();
                    tokio::spawn(talk(hub.clone(), pipe));
                }
            }
        })
    });
    Ok(())
}
