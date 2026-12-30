# FilePilot

FilePilot is a native x64 Windows file browser and photo review tool built with Rust and GPUI. The interface starts in German. Select **Einstellungen → English** to switch languages.

**Preview release.** Try the included sample collection first. Keep separate backups of valuable files. The test report and outstanding limitations below are part of the release.

## Run

Extract [the portable ZIP](release/FilePilot-win-x64.zip) and open **FilePilot.exe**. No Rust installation, account or FilePilot service is required. The executable is unsigned. Use current x64 Windows 10 or Windows 11 with Direct3D 11 support. Installed image codecs affect HEIC, AVIF and RAW previews.

1. Drop a directory into the window or choose **Ordner auswählen**. Adding another location extends the collection. Remove a root in Settings to narrow the collection.
2. Choose **Duplicates**, open **Extensions**, tick JPG and PNG, then choose **Show matches**. In **Filter**, cycle the date field to **Taken** and select **< 2020**. Files without a capture date are excluded. The supplied sample images have no capture dates, so omit that date condition when trying them.
3. Right-click a row for details. Keep a file, set a preferred folder or start **Review photos**. A mark adds a file to review. It never deletes it.
4. Open **Review selection** and choose **Delete files …** or press **Delete**. The preview checks the files without changing them. Only ✓ rows will be recycled. Each × row explains why it will be skipped.
5. If all copies in a group are selected, choose **Keep one per group and recheck** to remove the recommended copies from the selection. Check the paths marked **Keeping**. To choose a different copy, cancel and adjust your selection. Confirm **Move to Recycle Bin** to proceed. Restore files through the Windows Recycle Bin.

See the [German handbook](docs/Handbuch.md) and [technical notes](docs/Architecture.md). In the ZIP these documents are beside the executable.

## Duplicate groups

**Duplicates** keeps every set together when you sort by name, size, date, number of copies or folder. Each row shows the full path. Scroll long paths horizontally or use **Copy path**.

- **Same folder** finds copies with another identical file in the same immediate directory. **Across folders** finds sets spanning different directories. A set can qualify for both.
- **Only here** uses the directory of a displayed copy. **Filter by folder** lets you choose a directory within the scanned collection. Switch between **Inside** and **Outside**, include subfolders, or require **2+ matches** after all filters.
- Other copies are labeled **For context only**. **Matches only** hides those rows. Select all, range selection, photo review and automatic marking apply only to matching rows. Previous selections stay in Review, even when hidden.

Folder and sort changes reuse the current scan. Visual similarity is computed on demand when the Similar filter is active.

## Build

Use PowerShell 7, stable x64 MSVC Rust with rustfmt and Clippy, Visual Studio C++ build tools and a Windows SDK. Run `./build.ps1` from this checkout. It checks the locked dependencies, runs the tests, builds with static CRT linkage and generates `dist/FilePilot.exe`, `dist/THIRD-PARTY.txt` and `dist/FilePilot-win-x64.zip`. For development use `cargo run -- "C:\path\to\sample"`. Only absolute directory arguments are accepted.

FilePilot uses the repository's [GPL v3 license](LICENSE). The ZIP includes package identities, declared license expressions, sources and available top-level license notices from the resolved Windows dependency graph. See [Cargo.lock](Cargo.lock) for exact source versions.

## Verification and scope

Built with stable Rust 1.101.0 and GPUI 0.3.0 on Windows build 26300. Inspected the running German home, file list, thumbnail grid, filters, photo viewer, selection and dry-run screens with synthetic files. Tested the Windows Shell recycle request separately with one generated temporary file. The synthetic acceptance test covers combined filters, hidden and protected copies, persisted decisions, mixed review and cancellation before any change. The benchmark details are in the technical notes.

Known limits of this version:

- Windows 10, alternative DPI and accessibility configurations, real OneDrive Personal and Business accounts, offline transitions and optional WIC codecs still need hands-on testing. Sync problems can appear as pending or unknown. Cloud actions rely on Windows and the configured sync provider.
- A scan refreshes metadata for the entire collection. File events request a refresh. Large sorts, filter edits, session writes and overview calculations can still take time on the UI thread. A million-file live library has not been tested.
- Similarity uses a nearest visual match. It can miss edits or confuse unrelated images. There is no sharpness ranking. The viewer bounds preview resolution, and double-click uses the source dimensions for display.
- Empty folders are discoverable and excluded from batch changes. Moves are same-volume only. Batch naming uses a prefix and sequence, date or suffix removal. A failed copy can leave a partial destination for inspection. Undo covers review decisions and recorded moves or renames. One active review session is saved per Windows profile.
- Right-click opens the details pane. Drag and drop imports folders. Filter fields support keyboard entry, Backspace and Delete with limited editing. The saved-rule editor combines flat rules from left to right. There is no full expression editor, custom high-contrast palette or animation setting. The interface avoids animated transitions.

Local storage includes paths, file metadata, cached fingerprints and review history in `%LOCALAPPDATA%\FilePilot`. No telemetry or external application backend is used. Removing a root does not erase the index. To reset all local data including protected-file decisions, close the application and remove that directory.
