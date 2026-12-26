//! What the other end of a socket is, and how it gets descriptors of its own.

use std::io::{self, IoSlice, IoSliceMut};
use std::mem;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::ptr;

/// Where the executable of the process at the other end is.
#[cfg(target_os = "macos")]
pub fn executable_of(other: &UnixStream) -> Option<PathBuf> {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let mut process: libc::pid_t = 0;
    let mut size = size_of::<libc::pid_t>() as libc::socklen_t;
    // SAFETY: both are as large as they say.
    let asked = unsafe {
        libc::getsockopt(
            other.as_raw_fd(),
            libc::SOL_LOCAL,
            libc::LOCAL_PEERPID,
            ptr::from_mut(&mut process).cast(),
            &raw mut size,
        )
    };
    if asked != 0 {
        return None;
    }
    let mut path = [0_u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    // SAFETY: the buffer is as large as it says.
    let length =
        unsafe { libc::proc_pidpath(process, path.as_mut_ptr().cast(), path.len() as u32) };
    let length = usize::try_from(length).ok().filter(|length| *length > 0)?;
    Some(PathBuf::from(OsStr::from_bytes(&path[..length])))
}

/// Linux builds are for checking and testing the code.
#[cfg(not(target_os = "macos"))]
pub fn executable_of(other: &UnixStream) -> Option<PathBuf> {
    let mut process = mem::MaybeUninit::<libc::ucred>::zeroed();
    let mut size = size_of::<libc::ucred>() as libc::socklen_t;
    // SAFETY: both are as large as they say, and zeroes are a `ucred` too.
    let process = unsafe {
        let asked = libc::getsockopt(
            other.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            process.as_mut_ptr().cast(),
            &raw mut size,
        );
        (asked == 0).then(|| process.assume_init())
    }?;
    std::fs::read_link(format!("/proc/{}/exe", process.pid)).ok()
}

/// Room for two descriptors beside a message, as aligned as its head has to be.
#[repr(C)]
union Room {
    head: libc::cmsghdr,
    bytes: [u8; 64],
}

const TWO: u32 = 2 * size_of::<RawFd>() as u32;

/// Sends `says` with both descriptors, of which the other end gets some of its own.
pub fn send(to: &UnixStream, says: u8, both: [RawFd; 2]) -> io::Result<()> {
    let says = [says];
    let mut data = [IoSlice::new(&says)];
    let mut room = Room { bytes: [0; 64] };
    // SAFETY: zeroes are a `msghdr`, and all that it points to is there until it is sent. The
    // room is larger than what two descriptors take.
    let sent = unsafe {
        let mut message: libc::msghdr = mem::zeroed();
        // An `IoSlice` is an `iovec`.
        message.msg_iov = data.as_mut_ptr().cast();
        message.msg_iovlen = 1;
        message.msg_control = ptr::from_mut(&mut room).cast();
        message.msg_controllen = libc::CMSG_SPACE(TWO) as _;
        let head = libc::CMSG_FIRSTHDR(&raw const message);
        (*head).cmsg_level = libc::SOL_SOCKET;
        (*head).cmsg_type = libc::SCM_RIGHTS;
        (*head).cmsg_len = libc::CMSG_LEN(TWO) as _;
        ptr::write_unaligned(libc::CMSG_DATA(head).cast(), both);
        libc::sendmsg(to.as_raw_fd(), &raw const message, 0)
    };
    match sent {
        1 => Ok(()),
        0 => Err(io::ErrorKind::WriteZero.into()),
        _ => Err(io::Error::last_os_error()),
    }
}

/// What [`send`] sent, or a byte with nothing beside it.
pub fn receive(from: &UnixStream) -> io::Result<(u8, Option<[OwnedFd; 2]>)> {
    let mut says = [0];
    let mut data = [IoSliceMut::new(&mut says)];
    let mut room = Room { bytes: [0; 64] };
    // SAFETY: as in `send`. What comes with it is nobody else's.
    let both = unsafe {
        let mut message: libc::msghdr = mem::zeroed();
        message.msg_iov = data.as_mut_ptr().cast();
        message.msg_iovlen = 1;
        message.msg_control = ptr::from_mut(&mut room).cast();
        message.msg_controllen = size_of::<Room>() as _;
        match libc::recvmsg(from.as_raw_fd(), &raw mut message, 0) {
            1 => {}
            0 => return Err(io::ErrorKind::UnexpectedEof.into()),
            _ => return Err(io::Error::last_os_error()),
        }
        let head = libc::CMSG_FIRSTHDR(&raw const message);
        let has_both = !head.is_null()
            && (*head).cmsg_level == libc::SOL_SOCKET
            && (*head).cmsg_type == libc::SCM_RIGHTS
            && (*head).cmsg_len as usize == libc::CMSG_LEN(TWO) as usize;
        has_both.then(|| {
            let both: [RawFd; 2] = ptr::read_unaligned(libc::CMSG_DATA(head).cast());
            both.map(|one| {
                // Before anything is started: what has it too keeps the Bots running after
                // Hako ended.
                libc::fcntl(one, libc::F_SETFD, libc::FD_CLOEXEC);
                OwnedFd::from_raw_fd(one)
            })
        })
    };
    Ok((says[0], both))
}
