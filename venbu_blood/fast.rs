// Included in engine.rs. Jobs are sorted and hashes validated by asset_jobs.
fn observe_chunk(root:&Path, jobs:&[(String,Option<u64>)], out:&mut [Option<AssetStamp>]) {
    let mut path=PathBuf::new();
    let mut start=0;
    while start<jobs.len() {
        let prefix=&jobs[start].0[..2];
        let mut end=start+1;
        while end<jobs.len() && jobs[end].0.starts_with(prefix) { end+=1; }
        let group=&jobs[start..end];
        let slots=&mut out[start..end];
        if group.len()<12 || !observe_directory(root,prefix,group,slots) {
            for ((hash,_),slot) in group.iter().zip(slots) {
                set_asset_path(&mut path,root,hash);
                *slot=asset_stamp(&path);
            }
        }
        start=end;
    }
}

fn observe_directory(root:&Path,prefix:&str,jobs:&[(String,Option<u64>)],out:&mut [Option<AssetStamp>])->bool {
    use std::os::windows::fs::MetadataExt;
    let folder=root.join(prefix);
    if !plain_meta(&folder).is_ok_and(|m|m.is_dir()){return false}
    let Ok(entries)=fs::read_dir(folder) else{return false};
    for (i,item) in entries.enumerate() {
        // Fall back for huge shared directories or incomplete enumerations.
        if i>=jobs.len().saturating_mul(4){return false}
        let Ok(item)=item else{return false};
        let name=item.file_name();
        let Some(name)=name.to_str() else{continue};
        let Ok(ix)=jobs.binary_search_by(|(h,_)|h.as_str().cmp(name)) else{continue};
        let Ok(meta)=item.metadata() else{return false};
        if meta.is_file() && meta.file_attributes()&0x400==0 {
            if let Ok(t)=meta.modified(){out[ix]=Some((meta.len(),t))}
        }
    }
    // Case-insensitive Windows paths, missing entries and reparse points
    // use exactly the same lookup as the original scanner.
    let mut path=PathBuf::new();
    for ((hash,_),slot) in jobs.iter().zip(out) {
        if slot.is_none(){
            set_asset_path(&mut path,root,hash);
            *slot=asset_stamp(&path);
        }
    }
    true
}

#[test]
fn blood_asset_equivalence(){
    let dir=tempfile::tempdir().unwrap();
    let root=dir.path();
    let jobs=(0..4096).map(|i|(format!("{:02x}{:038x}",i/64,i),Some(4u64))).collect::<Vec<_>>();
    for (h,_) in &jobs {
        let folder=root.join(&h[..2]);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join(h),b"data").unwrap();
    }
    let old=||{
        let mut path=PathBuf::new();
        let mut v=vec![None;jobs.len()];
        for ((h,_),slot) in jobs.iter().zip(&mut v){
            set_asset_path(&mut path,root,h);
            *slot=asset_stamp(&path);
        }
        v
    };
    let new=||{let mut v=vec![None;jobs.len()];observe_chunk(root,&jobs,&mut v);v};
    assert_eq!(old(),new());
    let mut timings=[Vec::new(),Vec::new()];
    for round in 0..10{
        for k in [round%2,1-round%2]{
            let now=std::time::Instant::now();
            std::hint::black_box(if k==0 {old()} else {new()});
            timings[k].push(now.elapsed().as_micros());
        }
    }
    for t in &mut timings{t.sort_unstable()}
    println!("VB_ASSET_US old={} new={}",timings[0][5],timings[1][5]);
    fs::remove_file(root.join("00").join(&jobs[1].0)).unwrap();
    fs::write(root.join("00").join(&jobs[2].0),b"changed").unwrap();
    for i in 0..300 {fs::write(root.join("01").join(i.to_string()),b"").unwrap()}
    assert_eq!(old(),new());
    assert_eq!(old(),observe_assets(root,&jobs,4).unwrap());
}
