use crate::model::Stamp;
use anyhow::{Result, ensure};
use std::{
    fs::File,
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
    path::{Path, PathBuf},
};
use windows::{
    Win32::{
        Foundation::HANDLE,
        Storage::{CloudFilters::*, FileSystem::*},
        System::Com::*,
        UI::Shell::*,
    },
    core::HSTRING,
};

pub fn accounts() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Ok(key) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\OneDrive\Accounts")
    {
        for name in key.enum_keys().flatten() {
            if let Ok(path) = key
                .open_subkey(name)
                .and_then(|k| k.get_value::<String, _>("UserFolder"))
            {
                roots.push(path.into());
            }
        }
    }
    for key in ["OneDrive", "OneDriveCommercial", "OneDriveConsumer"] {
        if let Some(p) = std::env::var_os(key) {
            roots.push(p.into())
        }
    }
    roots.sort();
    roots.dedup();
    roots
}
pub fn system(p: &Path) -> bool {
    static BLOCKED: std::sync::OnceLock<Vec<PathBuf>> = std::sync::OnceLock::new();
    let blocked = BLOCKED.get_or_init(|| {
        [
            "SystemRoot",
            "ProgramFiles",
            "ProgramFiles(x86)",
            "ProgramData",
        ]
        .iter()
        .filter_map(std::env::var_os)
        .map(PathBuf::from)
        .chain([crate::db::dir()])
        .collect()
    });
    blocked.iter().any(|b| crate::model::within(p, b))
        || p.components().any(|c| {
            matches!(
                c.as_os_str()
                    .to_string_lossy()
                    .to_ascii_lowercase()
                    .as_str(),
                "$recycle.bin" | "system volume information"
            )
        })
}
pub fn inspect(p: &Path) -> Result<(Stamp, u64)> {
    let f = File::options()
        .access_mode(FILE_READ_ATTRIBUTES.0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(p)?;
    describe(&f)
}
pub fn describe(f: &File) -> Result<(Stamp, u64)> {
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    let mut standard = FILE_STANDARD_INFO::default();
    let mut tag = FILE_ATTRIBUTE_TAG_INFO::default();
    let h = HANDLE(f.as_raw_handle());
    // The borrowed file outlives the calls. Each output uses the corresponding Win32 layout.
    unsafe {
        GetFileInformationByHandle(h, &mut info)?;
        GetFileInformationByHandleEx(
            h,
            FileStandardInfo,
            (&raw mut standard).cast(),
            size_of_val(&standard) as u32,
        )?;
        if info.dwFileAttributes & 0x400 != 0 {
            GetFileInformationByHandleEx(
                h,
                FileAttributeTagInfo,
                (&raw mut tag).cast(),
                size_of_val(&tag) as u32,
            )?;
        }
    }
    Ok((
        Stamp {
            id: (
                info.dwVolumeSerialNumber,
                (info.nFileIndexHigh as u64) << 32 | info.nFileIndexLow as u64,
            ),
            size: standard.EndOfFile as u64,
            modified: (u64::from(info.ftLastWriteTime.dwHighDateTime) << 32)
                | u64::from(info.ftLastWriteTime.dwLowDateTime),
            created: (u64::from(info.ftCreationTime.dwHighDateTime) << 32)
                | u64::from(info.ftCreationTime.dwLowDateTime),
            links: info.nNumberOfLinks,
            attrs: info.dwFileAttributes,
            tag: tag.ReparseTag,
        },
        standard.AllocationSize.max(0) as u64,
    ))
}
pub fn local(p: &Path, s: &Stamp) -> Result<File> {
    ensure!(!s.remote() && !s.unsafe_link(), "unavailable");
    // For ordinary files open the entry itself and verify the handle before any
    // read. A replacement symlink/placeholder must never be followed here.
    let mut flags = FILE_FLAG_OPEN_NO_RECALL.0;
    if s.cloud() {
        ensure!(inspect(p)?.0 == *s, "changed");
    } else {
        flags |= FILE_FLAG_OPEN_REPARSE_POINT.0;
    }
    let f = File::options()
        .read(true)
        .share_mode(FILE_SHARE_READ.0)
        .custom_flags(flags)
        .open(p)?;
    ensure!(describe(&f)?.0 == *s, "changed");
    Ok(f)
}
pub fn pin(p: &Path, on: bool) -> Result<()> {
    let path = HSTRING::from(p.as_os_str());
    // Use exclusive access for dehydration and always release the protected handle.
    unsafe {
        let h = CfOpenFileWithOplock(
            &path,
            CF_OPEN_FILE_FLAG_EXCLUSIVE | CF_OPEN_FILE_FLAG_WRITE_ACCESS,
        )?;
        let r = CfSetPinState(
            h,
            if on {
                CF_PIN_STATE_PINNED
            } else {
                CF_PIN_STATE_UNPINNED
            },
            CF_SET_PIN_FLAG_NONE,
            None,
        )
        .and_then(|_| {
            if on {
                CfHydratePlaceholder(h, 0, -1, CF_HYDRATE_FLAG_NONE, None)
            } else {
                CfDehydratePlaceholder(h, 0, -1, CF_DEHYDRATE_FLAG_NONE, None)
            }
        });
        CfCloseHandle(h);
        r?;
    }
    Ok(())
}
/// Query the right to remove this name without requesting delete-on-close.
pub fn check_delete_access(p: &Path) -> Result<()> {
    File::options()
        .access_mode(DELETE.0)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(p)?;
    Ok(())
}
pub fn recycle(p: &Path, stamp: &Stamp) -> Result<()> {
    let root = PathBuf::from_iter(p.components().take(2));
    ensure!(
        p.is_absolute()
            && matches!(p.components().next(),Some(std::path::Component::Prefix(x)) if matches!(x.kind(),std::path::Prefix::Disk(_))),
        "local drive required"
    );
    let volume = HSTRING::from(root.as_os_str());
    let path = HSTRING::from(p.as_os_str());
    // Run in a dedicated STA. Refuse unsupported volumes and never retry as a direct delete.
    unsafe {
        ensure!(GetDriveTypeW(&volume) == 3, "fixed drive required");
        let mut bin = SHQUERYRBINFO {
            cbSize: size_of::<SHQUERYRBINFO>() as u32,
            ..Default::default()
        };
        SHQueryRecycleBinW(&volume, &mut bin)?;
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let result = (|| -> Result<()> {
            let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_INPROC_SERVER)?;
            op.SetOperationFlags(
                FOFX_RECYCLEONDELETE
                    | FOFX_EARLYFAILURE
                    | FOF_NOERRORUI
                    | FOF_NO_CONNECTED_ELEMENTS
                    | FOF_WANTNUKEWARNING
                    | FOF_NORECURSEREPARSE,
            )?;
            let item: IShellItem = SHCreateItemFromParsingName(&path, None)?;
            let guard: IFileOperationProgressSink =
                crate::recycle_guard::RecycleGuard(p.to_owned(), stamp.clone()).into();
            op.DeleteItem(&item, &guard)?;
            op.PerformOperations()?;
            ensure!(
                !op.GetAnyOperationsAborted()?.as_bool() && !p.try_exists()?,
                "cancelled"
            );
            Ok(())
        })();
        CoUninitialize();
        result
    }
}

/// Decode through the installed Windows codecs, using the same validated non-recalling handle.
pub fn wic<T>(
    f: &File,
    read: impl FnOnce(&windows::Win32::Graphics::Imaging::IWICBitmapFrameDecode, u32, u32) -> Result<T>,
) -> Result<T> {
    use windows::Win32::Graphics::Imaging::*;
    // COM interfaces drop before uninitialization. The pixel buffer is bounded and
    // CopyPixels receives both its stride and slice length.
    unsafe {
        let initialized = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let result = (|| -> Result<_> {
            let factory: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let decoder = factory.CreateDecoderFromFileHandle(
                f.as_raw_handle() as usize,
                std::ptr::null(),
                WICDecodeMetadataCacheOnDemand,
            )?;
            let frame = decoder.GetFrame(0)?;
            let (mut w, mut h) = (0, 0);
            frame.GetSize(&mut w, &mut h)?;
            ensure!(
                w > 0 && h > 0 && u64::from(w) * u64::from(h) <= 64000000,
                "unsupported dimensions"
            );
            read(&frame, w, h)
        })();
        if initialized {
            CoUninitialize()
        }
        result
    }
}
pub fn wic_decode(file: &File) -> Result<image::DynamicImage> {
    use windows::Win32::Graphics::Imaging::*;
    wic(file, |frame, w, h| {
        let mut pixels = image::RgbaImage::new(w, h);
        // wic already checked dimensions. The converter writes RGBA into the owned slice.
        unsafe {
            let converter = WICConvertBitmapSource(&GUID_WICPixelFormat32bppRGBA, frame)?;
            converter.CopyPixels(std::ptr::null(), w * 4, pixels.as_mut())?;
        }
        Ok(image::DynamicImage::ImageRgba8(pixels))
    })
}
pub fn sync_status(stamp: &Stamp) -> Option<bool> {
    if !stamp.cloud() {
        return None;
    }
    // Pure attribute query, never requests content.
    let state = unsafe { CfGetPlaceholderStateFromAttributeTag(stamp.attrs, stamp.tag) };
    if state == CF_PLACEHOLDER_STATE_INVALID || state.0 & CF_PLACEHOLDER_STATE_PLACEHOLDER.0 == 0 {
        return None;
    }
    Some(state.0 & CF_PLACEHOLDER_STATE_IN_SYNC.0 != 0)
}
