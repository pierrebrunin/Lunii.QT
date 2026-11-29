//! Safe removal of a storyteller: its writes flushed, its volume unmounted
//! and the drive released, as the "Eject" of the file manager.
//!
//! Linux: `udisksctl` (`umount` without it), macOS: `diskutil`, Windows:
//! Plug and Play (`CM_Request_Device_EjectW`).

use std::path::Path;
#[cfg(any(target_os = "linux", target_os = "macos"))]
use std::process::{Command, Output};

use anyhow::Result;
#[cfg(any(target_os = "linux", target_os = "macos"))]
use anyhow::anyhow;
#[cfg(not(any(windows, target_os = "macos")))]
use anyhow::bail;

/// Ejects the storyteller mounted at `mount`. Nothing must use it anymore
/// (opened device closed, no file open on it).
pub fn eject(mount: &Path) -> Result<()> {
    platform_eject(mount)
}

/// The error output of a command, or its standard one.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn output_text(out: &Output) -> String {
    let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
    if err.is_empty() {
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    } else {
        err
    }
}

/// The error of an ejection refused by the system (`text`: its message):
/// in use, or another reason.
#[cfg(any(target_os = "linux", target_os = "macos", test))]
fn refused(mount: &Path, text: &str) -> anyhow::Error {
    // udisks: "...UDisks2.Error.DeviceBusy: target is busy" (umount: "target
    // is busy"), diskutil: "...dissented by PID 123 (/usr/bin/foo)"
    let busy = ["DeviceBusy", "target is busy", "dissented"]
        .iter()
        .any(|marker| text.contains(marker));
    if busy {
        log::info!(target: "lunii", "{text}");
        anyhow::anyhow!(
            "{} is still in use: close the programs using it, then try again",
            mount.display()
        )
    } else {
        anyhow::anyhow!("Unable to eject {}: {}", mount.display(), text)
    }
}

#[cfg(target_os = "linux")]
fn platform_eject(mount: &Path) -> Result<()> {
    let block = super::proc_mounts()
        .into_iter()
        .find(|(_, m, _)| m == mount)
        .map(|(device, _, _)| device);
    let Some(block) = block else {
        bail!("{} is not a mounted drive", mount.display());
    };
    match Command::new("udisksctl")
        .args(["unmount", "-b", &block])
        .output()
    {
        Ok(out) if out.status.success() => {
            // the drive powered off: the storyteller sees itself unplugged
            // (not essential: the volume is already unmounted)
            match Command::new("udisksctl")
                .args(["power-off", "-b", &block])
                .output()
            {
                Ok(out) if out.status.success() => {}
                Ok(out) => {
                    log::warn!(target: "lunii", "udisksctl power-off: {}", output_text(&out))
                }
                Err(e) => log::warn!(target: "lunii", "udisksctl power-off: {e}"),
            }
            Ok(())
        }
        Ok(out) => Err(refused(mount, &output_text(&out))),
        // without udisks: a mount allowed to the user (fstab)
        Err(_) => {
            let out = Command::new("umount")
                .arg(mount)
                .output()
                .map_err(|e| anyhow!("Unable to eject {}: {}", mount.display(), e))?;
            if !out.status.success() {
                return Err(refused(mount, &output_text(&out)));
            }
            Ok(())
        }
    }
}

#[cfg(target_os = "macos")]
fn platform_eject(mount: &Path) -> Result<()> {
    let out = Command::new("diskutil")
        .arg("eject")
        .arg(mount)
        .output()
        .map_err(|e| anyhow!("Unable to eject {}: {}", mount.display(), e))?;
    if !out.status.success() {
        return Err(refused(mount, &output_text(&out)));
    }
    Ok(())
}

#[cfg(windows)]
fn platform_eject(mount: &Path) -> Result<()> {
    windows::eject(mount)
}

/// As "Safely Remove Hardware": the USB storage holding the volume removed
/// through Plug and Play. Its file system flushes and dismounts itself, or
/// Windows tells what still uses it.
#[cfg(windows)]
mod windows {
    use std::ffi::{OsStr, OsString};
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::path::Path;
    use std::ptr::{null, null_mut};
    use std::time::Duration;

    use anyhow::{Result, bail};
    use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
        CM_Get_Parent, CM_Request_Device_EjectW, CR_SUCCESS, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT,
        PNP_VETO_TYPE, PNP_VetoAlreadyRemoved, PNP_VetoOutstandingOpen, PNP_VetoPendingClose,
        PNP_VetoTypeUnknown, PNP_VetoWindowsApp, PNP_VetoWindowsService, SP_DEVICE_INTERFACE_DATA,
        SP_DEVICE_INTERFACE_DETAIL_DATA_W, SP_DEVINFO_DATA, SetupDiDestroyDeviceInfoList,
        SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW, SetupDiGetDeviceInterfaceDetailW,
    };
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE, MAX_PATH};
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows_sys::Win32::System::IO::DeviceIoControl;
    use windows_sys::Win32::System::Ioctl::{
        GUID_DEVINTERFACE_DISK, IOCTL_STORAGE_GET_DEVICE_NUMBER, STORAGE_DEVICE_NUMBER,
    };

    /// A volume or a disk opened for its queries only (no access to its
    /// data), closed on drop.
    struct Handle(HANDLE);

    impl Handle {
        fn open(path: &OsStr) -> Option<Handle> {
            let wide: Vec<u16> = path.encode_wide().chain([0]).collect();
            // SAFETY: `wide` is null-terminated and outlives the call
            let handle = unsafe {
                CreateFileW(
                    wide.as_ptr(),
                    0,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    null(),
                    OPEN_EXISTING,
                    0,
                    null_mut(),
                )
            };
            (handle != INVALID_HANDLE_VALUE).then_some(Handle(handle))
        }

        /// The disk holding it: its kind and number.
        fn device_number(&self) -> Option<(u32, u32)> {
            // SAFETY: plain data, filled by the call
            let mut number: STORAGE_DEVICE_NUMBER = unsafe { std::mem::zeroed() };
            let mut returned = 0;
            // SAFETY: the output buffer is `number`, of the size given
            let ok = unsafe {
                DeviceIoControl(
                    self.0,
                    IOCTL_STORAGE_GET_DEVICE_NUMBER,
                    null(),
                    0,
                    (&raw mut number).cast(),
                    size_of::<STORAGE_DEVICE_NUMBER>() as u32,
                    &mut returned,
                    null_mut(),
                )
            };
            (ok != 0).then_some((number.DeviceType, number.DeviceNumber))
        }
    }

    impl Drop for Handle {
        fn drop(&mut self) {
            // SAFETY: a handle opened by `open`, closed once
            unsafe { CloseHandle(self.0) };
        }
    }

    /// The device instance of the disk `number` (see `device_number`).
    fn disk_instance(number: (u32, u32)) -> Option<u32> {
        // SAFETY: the list is destroyed below, the structures are given
        // with their sizes, the detail buffer is sized (and aligned) as
        // asked by Windows
        unsafe {
            let set = SetupDiGetClassDevsW(
                &GUID_DEVINTERFACE_DISK,
                null(),
                null_mut(),
                DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
            );
            // HDEVINFO: an integer, INVALID_HANDLE_VALUE when it fails
            if set == -1 {
                return None;
            }
            let mut found = None;
            for index in 0.. {
                let mut interface: SP_DEVICE_INTERFACE_DATA = std::mem::zeroed();
                interface.cbSize = size_of::<SP_DEVICE_INTERFACE_DATA>() as u32;
                if SetupDiEnumDeviceInterfaces(
                    set,
                    null(),
                    &GUID_DEVINTERFACE_DISK,
                    index,
                    &mut interface,
                ) == 0
                {
                    break;
                }
                let mut size = 0;
                SetupDiGetDeviceInterfaceDetailW(
                    set,
                    &interface,
                    null_mut(),
                    0,
                    &mut size,
                    null_mut(),
                );
                if size == 0 {
                    continue;
                }
                let mut buffer = vec![0u64; (size as usize).div_ceil(8)];
                let detail = buffer
                    .as_mut_ptr()
                    .cast::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>();
                (*detail).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
                let mut info: SP_DEVINFO_DATA = std::mem::zeroed();
                info.cbSize = size_of::<SP_DEVINFO_DATA>() as u32;
                if SetupDiGetDeviceInterfaceDetailW(
                    set,
                    &interface,
                    detail,
                    size,
                    null_mut(),
                    &mut info,
                ) == 0
                {
                    continue;
                }
                let path = (&raw const (*detail).DevicePath).cast::<u16>();
                let len = (0..).take_while(|&i| *path.add(i) != 0).count();
                let path = OsString::from_wide(std::slice::from_raw_parts(path, len));
                if Handle::open(&path).and_then(|h| h.device_number()) == Some(number) {
                    found = Some(info.DevInst);
                    break;
                }
            }
            SetupDiDestroyDeviceInfoList(set);
            found
        }
    }

    pub(super) fn eject(mount: &Path) -> Result<()> {
        // "E:/" -> "E:"
        let drive: String = mount.to_string_lossy().chars().take(2).collect();
        let is_drive = drive.len() == 2
            && drive.ends_with(':')
            && drive.starts_with(|c: char| c.is_ascii_alphabetic());
        // closed at once: an open handle would prevent the removal
        let number = is_drive
            .then(|| Handle::open(OsStr::new(&format!(r"\\.\{drive}"))))
            .flatten()
            .and_then(|volume| volume.device_number());
        let Some(disk) = number.and_then(disk_instance) else {
            bail!("{} is not a mounted drive", mount.display());
        };
        // the USB storage holding the disk
        let mut storage = 0;
        // SAFETY: `storage` is filled by the call
        if unsafe { CM_Get_Parent(&mut storage, disk, 0) } != CR_SUCCESS {
            bail!("{} is not a mounted drive", mount.display());
        }
        // a few attempts: right after the last writes, it may still be busy
        let mut refusal = (CR_SUCCESS, PNP_VetoTypeUnknown, String::new());
        for attempt in 0..3 {
            if attempt > 0 {
                std::thread::sleep(Duration::from_millis(500));
            }
            let mut veto: PNP_VETO_TYPE = PNP_VetoTypeUnknown;
            let mut name = [0u16; MAX_PATH as usize];
            // SAFETY: `name` holds MAX_PATH characters; given, it also
            // keeps Windows from showing its own message
            let result = unsafe {
                CM_Request_Device_EjectW(storage, &mut veto, name.as_mut_ptr(), MAX_PATH, 0)
            };
            if result == CR_SUCCESS
                && (veto == PNP_VetoTypeUnknown || veto == PNP_VetoAlreadyRemoved)
            {
                return Ok(());
            }
            let len = name.iter().position(|&c| c == 0).unwrap_or(name.len());
            refusal = (result, veto, String::from_utf16_lossy(&name[..len]));
        }
        let (result, veto, name) = refusal;
        let in_use = [
            PNP_VetoOutstandingOpen,
            PNP_VetoPendingClose,
            PNP_VetoWindowsApp,
            PNP_VetoWindowsService,
        ];
        if (veto == PNP_VetoWindowsApp || veto == PNP_VetoWindowsService) && !name.is_empty() {
            bail!(
                "{} is used by {}: close it, then try again",
                mount.display(),
                name
            );
        }
        if in_use.contains(&veto) {
            bail!(
                "{} is still in use: close the programs using it, then try again",
                mount.display()
            );
        }
        bail!(
            "Unable to eject {}: {}",
            mount.display(),
            format!("CONFIGRET {result}, PNP_VETO_TYPE {veto} {name}").trim_end()
        )
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn platform_eject(mount: &Path) -> Result<()> {
    bail!(
        "Unable to eject {}: not supported on this system",
        mount.display()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn busy_refusals() {
        let mount = Path::new("/media/LUNII");
        let busy = [
            "Error unmounting /dev/sda1: GDBus.Error:org.freedesktop.UDisks2.Error.DeviceBusy: \
             Error unmounting /dev/sda1: target is busy",
            "umount: /media/LUNII: target is busy.",
            "Unmount of disk4 failed: at least one volume could not be unmounted\n\
             Unmount was dissented by PID 312 (/usr/libexec/mds)",
        ];
        for text in busy {
            assert!(
                refused(mount, text).to_string().contains("still in use"),
                "{text}"
            );
        }
        let other = refused(mount, "Error looking up object for device /dev/sdz1");
        assert_eq!(
            other.to_string(),
            "Unable to eject /media/LUNII: Error looking up object for device /dev/sdz1"
        );
    }
}
