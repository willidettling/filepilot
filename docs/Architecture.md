# FilePilot technical notes

## Execution model

GPUI 0.3 uses the Windows platform backend and its D3D11 renderer. The window owns a Pilot entity. The UI modules build views over a common collection, an index of matching item positions and a path-keyed review session. Sorting permutes visible positions. A photo queue takes a path snapshot so voting does not move the next image out from under the cursor.

The scanner walks directories on a worker thread. File identities combine the volume serial and file index. A visited set handles overlapping roots and hard links. Non-cloud reparse points, system entries and inaccessible items are skipped. A bounded channel sends batches and progress to the application. A generation counter invalidates late messages after cancellation. File notifications advise the user to refresh. Each refresh walks the roots again and reuses SQLite metadata and fingerprints when the file stamp matches. Stamps include identity, byte length, creation and write times, link count, attributes and reparse tag. There is no journal-based incremental update.

Photos use EXIF capture dates where available. The image decoder applies orientation and limits decoded dimensions. Selected formats use Windows Imaging Component on the opened file handle. Difference hashes use a 9 × 8 grayscale sample and Hamming distance, with a BK tree search radius of 10. The three thresholds are 2, 6 and 10 differing bits. Scores describe hash agreement. They cannot establish identity. GPUI gets BGRA frames via bounded concurrent decoding and a small FIFO cache. The cache holds up to 96 thumbnails and four large previews. The viewer preloads the next local image.

## Review boundary

The logical group key is a full BLAKE3 digest. Size buckets and an 8 KiB prefix for files over 64 KiB reduce reads. Cloud recall flags prevent normal local reads. A cached digest helps with discovery only. Automatic selection and final recycling compare the candidate with an unselected independently identified witness byte by byte. The witness stays open without delete or write sharing during the operation. Copy requirements persist across refreshes. If every member is selected, all are blocked.

The review session records a stamp with every selection. A dry run creates an explicit job list. Execution rechecks each job before changing anything. The Windows Shell guard vetoes delete callbacks without the recycle flag or with a changed stamp. Unsupported drive types and failures are skipped. No direct file deletion API is used. Filesystem changes outside the program can still race path-based calls. This is not an atomic multi-file transaction. Cancellation stops subsequent work. Moves use MoveFileW on the same volume. Copies use exclusive creation followed by a digest check. Interrupted copies may require manual cleanup. Storage figures use Windows allocation sizes and exclude hard links and remote items from the selection estimate. The Recycle Bin can continue to occupy disk space.

SQLite runs in WAL mode. The state row stores user choices locally as JSON. The files table is a cache keyed by path and stamp. Session state includes personal paths and is unencrypted. There is no remote analytics endpoint. Run one instance per profile to avoid competing session writes.

## Reproduction and measurements

Tests use temporary directories. Explicitly opt in to the Shell test only on a Windows machine with a working Recycle Bin. The sample generator writes into the repository sample directory.

```powershell
cargo test --release synthetic_million -- --nocapture
cargo test --release large_scan -- --ignored --nocapture
cargo test recycle_synthetic -- --ignored
cargo test samples -- --ignored
```

One local run on x64 Windows build 26300 with release optimization level 2 gave the following timings. They are observations, not throughput guarantees.

| Exercise | Elapsed |
|---|---:|
| One million size and extension predicates on a reused synthetic record | 10.8 ms |
| 10,000 five-byte files, ten subdirectories, 5,000 identical pairs, first scan and grouping | 942 ms |
| Same files and process, repeated scan and grouping | 394 ms |

File generation is outside the measured interval. The first pass starts with no FilePilot index for the directory. OS caches are not flushed. These numbers exclude rendering, sorting in the window, physical cloud hydration and large-image decoding. They do not measure a million resident records or a million actual filesystem entries.

## APIs consulted

- [GPUI API reference](https://docs.rs/gpui/0.3.0/gpui/) and the published crate sources for uniform lists, accessibility, images, keyboard events and async contexts.
- [Windows Shell file operation flags](https://learn.microsoft.com/windows/win32/api/shobjidl_core/nf-shobjidl_core-ifileoperation-setoperationflags) and [PreDeleteItem](https://learn.microsoft.com/windows/win32/api/shobjidl_core/nf-shobjidl_core-ifileoperationprogresssink-predeleteitem).
