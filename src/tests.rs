use crate::{db, model::*, operations::*, platform, scan::*};
use std::{
    cell::RefCell,
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};
use tempfile::tempdir;

fn collection(p: &Path) {
    for name in ["Photos", "Protected", "Copies"] {
        fs::create_dir_all(p.join(name)).unwrap()
    }
    for (k, name) in ["lake.jpg", "hills.png", "sunset.png"].iter().enumerate() {
        let image = image::RgbImage::from_fn(500, 320, |x, y| {
            let shore = 185. + 30. * (x as f32 / 75. + k as f32).sin();
            if (x as i32 - 350).pow(2) + (y as i32 - 85).pow(2) < 1550 {
                image::Rgb([255, 234, 144])
            } else if y as f32 > shore {
                image::Rgb([34 + k as u8 * 23, 110 + (y % 12) as u8, 116])
            } else {
                image::Rgb([
                    94 + (y / 2) as u8 + k as u8 * 18,
                    157 + (y / 3) as u8,
                    224 - k as u8 * 30,
                ])
            }
        });
        let src = p.join("Photos").join(name);
        image.save(&src).unwrap();
        if k < 2 {
            fs::copy(&src, p.join("Copies").join(name)).unwrap();
        }
        if k == 0 {
            fs::copy(&src, p.join("Protected/original.jpg")).unwrap();
        }
    }
    fs::write(p.join("note.txt"), "FilePilot · Sample collection").unwrap();
    fs::write(p.join("sample.tmp"), "temporary example").unwrap();
}
#[test]
#[ignore = "explicit generation of the distributable sample"]
fn samples() {
    collection(Path::new("examples/collection"))
}
fn read(paths: Vec<PathBuf>) -> Vec<Item> {
    let out = RefCell::new(None);
    scan(paths, &AtomicBool::default(), |e| {
        if let Update::Done(v, _) = e {
            *out.borrow_mut() = Some(v)
        }
    });
    out.into_inner().unwrap()
}
#[test]
fn acceptance() {
    let dir = tempdir().unwrap();
    let p = dir.path();
    collection(p);
    let items = read(vec![p.to_owned(), p.join("Photos")]);
    assert_eq!(items.len(), 8);
    let g = groups(&items);
    assert_eq!(g.len(), 2);
    let mut s = Session::default();
    s.protected.insert(p.join("Protected"));
    s.filter = Filter {
        extensions: ["jpg".into(), "png".into()].into(),
        duplicate: 1,
        outside: vec![p.join("Protected")],
        ..Default::default()
    };
    let mut hits: Vec<_> = items
        .iter()
        .enumerate()
        .filter(|(_, f)| s.filter.matches(f, &g, &s))
        .map(|(i, _)| i)
        .collect();
    assert_eq!(hits.len(), 4);
    let auto = s.redundant(&items, &g, &hits);
    assert_eq!(auto.len(), 3);
    assert!(auto.iter().all(|i| hits.contains(i)));
    s.vote(&items[hits[0]], 1);
    hits.sort_by_key(|&i| items[i].stamp.size);
    assert_eq!(s.keep.len(), 1);
    s.photos = hits.iter().map(|&i| items[i].path.clone()).collect();
    let i = *hits.iter().find(|&&i| !s.safe(&items[i].path)).unwrap();
    s.cursor = 1;
    s.vote(&items[i], 3);
    s.cursor += 1;
    s.undo();
    assert_eq!(s.cursor, 1);
    assert!(s.marked.is_empty());
    let c = db::open().unwrap();
    db::save(&c, &s).unwrap();
    drop(c);
    let mut restored = db::load(&db::open().unwrap()).unwrap();
    assert_eq!(restored.photos, s.photos);
    assert_eq!(restored.cursor, 1);
    restored.vote(&items[i], 3);
    restored.vote(items.iter().find(|f| f.ext == "tmp").unwrap(), 4);
    for f in &items {
        if restored.safe(&f.path) {
            restored.vote(f, 5)
        }
    }
    let mut jobs = plan(&restored, &items, &g, &Action::Recycle);
    assert_eq!(jobs.len(), 2);
    validate(&mut jobs, &AtomicBool::default());
    assert!(jobs.iter().all(|j| !j.blocked));
    drop(jobs);
    for f in items {
        assert_eq!(platform::inspect(&f.path).unwrap().0, f.stamp)
    }
}
#[test]
fn group_requires_an_unchanged_independent_copy() {
    let d = tempdir().unwrap();
    let p = d.path();
    for n in ["x.png", "y.txt"] {
        fs::write(p.join(n), "same").unwrap()
    }
    let items = read(vec![p.into()]);
    let g = groups(&items);
    let mut s = Session::default();
    s.vote(&items[0], 4);
    s.vote(&items[1], 4);
    assert!(
        plan(&s, &items, &g, &Action::Recycle)
            .iter()
            .all(|j| j.blocked)
    );
    s.undo();
    let mut jobs = plan(&s, &items, &g, &Action::Recycle);
    fs::write(&items[1].path, "changed").unwrap();
    validate(&mut jobs, &AtomicBool::default());
    assert!(jobs[0].blocked);
}
#[test]
fn links_corruption_and_cancel() {
    let d = tempdir().unwrap();
    let p = d.path();
    let file = p.join("bad.jpg");
    fs::write(&file, "broken").unwrap();
    fs::hard_link(&file, p.join("alias.jpg")).unwrap();
    let _ = std::os::windows::fs::symlink_dir(p, p.join("cycle"));
    let items = read(vec![p.into()]);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].stamp.links, 2);
    assert!(decode(&items[0]).is_err());
    let cancel = AtomicBool::new(true);
    scan(vec![p.into()], &cancel, |_| panic!("cancelled"));
}
#[test]
fn safe_copy_and_rename() {
    let d = tempdir().unwrap();
    let p = d.path();
    fs::write(p.join("a.txt"), "abc").unwrap();
    let items = read(vec![p.into()]);
    let mut s = Session::default();
    s.vote(&items[0], 4);
    let cancel = AtomicBool::default();
    let action = Action::Copy(p.join("Copies"));
    let job = plan(&s, &items, &groups(&items), &action).remove(0);
    execute(&action, &job, &cancel).unwrap();
    assert!(execute(&action, &job, &cancel).is_err());
    let action = Action::Rename("Test".into());
    let job = plan(&s, &items, &groups(&items), &action).remove(0);
    cancel.store(true, Ordering::Relaxed);
    assert!(execute(&action, &job, &cancel).is_err());
    cancel.store(false, Ordering::Relaxed);
    execute(&action, &job, &cancel).unwrap();
    assert_eq!(fs::read(p.join("Test-0001.txt")).unwrap(), b"abc");
}
#[test]
fn placeholder_and_reparse_states() {
    for attr in [0x1000, 0x40000, 0x400000] {
        let stamp = Stamp {
            attrs: attr | 0x400,
            tag: 0x9000301a,
            ..Default::default()
        };
        assert!(stamp.remote() && stamp.cloud() && !stamp.unsafe_link());
    }
    for tag in [0xa0000003, 0xa000000c] {
        assert!(
            Stamp {
                attrs: 0x400,
                tag,
                ..Default::default()
            }
            .unsafe_link()
        )
    }
}
#[test]
fn sensitivity_and_dates() {
    let mut items = [
        Item {
            visual: Some(1),
            hash: Some([1; 32]),
            taken: "2018-05-02".into(),
            ..Default::default()
        },
        Item {
            visual: Some(15),
            hash: Some([2; 32]),
            ..Default::default()
        },
    ];
    similarity(&mut items);
    let filter = Filter {
        duplicate: 2,
        date: 2,
        before: "2020".into(),
        ..Default::default()
    };
    let mut s = Session::default();
    assert!(!filter.matches(&items[0], &Groups::new(), &s));
    s.sensitivity = 1;
    assert!(filter.matches(&items[0], &Groups::new(), &s));
    assert!(!filter.matches(&items[1], &Groups::new(), &s));
}
#[test]
fn synthetic_million() {
    let total = std::time::Instant::now();
    let mut f = Item {
        ext: "jpg".into(),
        kind: 0,
        ..Default::default()
    };
    let filter = Filter {
        min: "0.5".into(),
        extensions: ["jpg".into(), "png".into()].into(),
        ..Default::default()
    };
    let session = Session::default();
    let groups = Groups::new();
    let mut hits = 0;
    for i in 0..1_000_000 {
        f.stamp.size = i;
        if filter.matches(std::hint::black_box(&f), &groups, &session) {
            hits += 1
        }
    }
    assert_eq!(hits, 499999);
    println!("1M predicates {:?}", total.elapsed());
}

#[test]
#[ignore = "Windows Shell integration, disposable temporary file only"]
fn recycle_synthetic() {
    let d = tempdir().unwrap();
    let file = d.path().join("FilePilot-recycle-integration-test.txt");
    fs::write(&file, b"FilePilot synthetic test file").unwrap();
    let stamp = platform::inspect(&file).unwrap().0;
    platform::recycle(&file, &stamp).unwrap();
    assert!(!file.exists());
}
#[test]
#[ignore = "disk benchmark with 10000 temporary files"]
fn large_scan() {
    let dir = tempdir().unwrap();
    for n in 0..10000 {
        let folder = dir.path().join((n / 1000).to_string());
        if n % 1000 == 0 {
            fs::create_dir(&folder).unwrap()
        }
        fs::write(
            folder.join(format!("{n:05}.txt")),
            format!("{:05}", n % 5000),
        )
        .unwrap();
    }
    for pass in ["cold", "warm"] {
        let start = std::time::Instant::now();
        let items = read(vec![dir.path().to_owned()]);
        let g = groups(&items);
        println!("{pass} scan + groups {:?}", start.elapsed());
        assert_eq!(items.len(), 10000);
        assert_eq!(g.len(), 5000)
    }
}
#[test]
fn locked_files_and_non_overwrite() {
    use std::os::windows::fs::OpenOptionsExt;
    let dir = tempdir().unwrap();
    let p = dir.path().join("a.txt");
    fs::write(&p, "original").unwrap();
    let items = read(vec![dir.path().to_owned()]);
    let mut session = Session::default();
    session.vote(&items[0], 4);
    let action = Action::Rename("new".into());
    let job = plan(&session, &items, &groups(&items), &action).remove(0);
    let guard = fs::File::options()
        .write(true)
        .share_mode(0)
        .open(&p)
        .unwrap();
    assert!(execute(&action, &job, &AtomicBool::default()).is_err());
    drop(guard);
    let dst = dir.path().join("new-0001.txt");
    fs::write(&dst, "already here").unwrap();
    assert!(execute(&action, &job, &AtomicBool::default()).is_err());
    assert_eq!(fs::read(dst).unwrap(), b"already here");
}
#[test]
fn missing_keeper_after_rescan_is_still_protected() {
    let d = tempdir().unwrap();
    fs::write(d.path().join("copy.txt"), "same").unwrap();
    let items = read(vec![d.path().to_owned()]);
    let mut s = Session::default();
    s.vote(&items[0], 5);
    assert!(plan(&s, &items, &Groups::new(), &Action::Recycle)[0].blocked);
}
#[test]
fn saved_rules_and_exclusion() {
    let mut s = Session::default();
    let f = Item {
        path: "D:/Example/photo.jpg".into(),
        kind: 0,
        ext: "jpg".into(),
        ..Default::default()
    };
    let mut filter = Filter {
        extensions: ["jpg".into(), "png".into()].into(),
        exclude: true,
        ..Default::default()
    };
    assert!(!filter.matches(&f, &Groups::new(), &s));
    filter.clauses.push((
        true,
        Filter {
            query: "photo".into(),
            ..Default::default()
        },
    ));
    assert!(filter.matches(&f, &Groups::new(), &s));
    s.protected.insert("d:/example".into());
    assert!(s.safe(&f.path));
    s.vote(&f, 3);
    assert!(s.marked.is_empty());
}
