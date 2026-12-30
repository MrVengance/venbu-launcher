// The catalog and the launch path use the same official version manifest.
// Keep a short-lived copy only after a successful, bounded HTTPS response.
static CATALOG_BYTES:std::sync::Mutex<Option<(std::time::Instant,std::sync::Arc<[u8]>)>>=std::sync::Mutex::new(None);
fn fetch_manifest(c:&reqwest::blocking::Client)->R<Vec<u8>> {
    let mut raw=Vec::new();
    c.get("https://piston-meta.mojang.com/mc/game/version_manifest_v2.json").send()?
        .error_for_status()?.take(MANIFEST_LIMIT+1).read_to_end(&mut raw)?;
    if raw.len() as u64>MANIFEST_LIMIT{return Err("Version manifest exceeds size limit".into())}
    Ok(raw)
}
fn catalog_match(mc:&str)->Option<(std::sync::Arc<[u8]>,Value)> {
    let bytes={
        let mut slot=CATALOG_BYTES.lock().ok()?;
        if slot.as_ref()?.0.elapsed().as_secs()>=120{*slot=None;return None}
        slot.as_ref()?.1.clone()
    };
    let v=serde_json::from_slice(&bytes).ok()?;
    manifest_has_version(&v,mc).then_some((bytes,v))
}

// Borrow unescaped paths and hashes. Escaped keys, old layouts and unusual
// fields take the original parser so the compatibility policy stays identical.
#[derive(serde::Deserialize)]
struct CompactIndex<'a> {
    #[serde(borrow)]
    objects:HashMap<&'a str,CompactObject<'a>>,
    #[serde(default,rename="virtual")]
    virtual_assets:bool,
    #[serde(default)]
    map_to_resources:bool,
}
#[derive(serde::Deserialize)]
struct CompactObject<'a>{hash:&'a str,size:Option<u64>}

fn decode_index(raw:&[u8])->R<AssetPlan> {
    if let Ok(index)=serde_json::from_slice::<CompactIndex>(raw) {
        if !index.virtual_assets && !index.map_to_resources {
            let mut rows=Vec::with_capacity(index.objects.len());
            for obj in index.objects.into_values(){
                if obj.hash.len()!=40 || !obj.hash.bytes().all(|b|b.is_ascii_hexdigit()) {
                    return Err("Invalid asset hash".into())
                }
                if obj.size.is_some_and(|s|s>2*1024*1024*1024){return Err("Asset exceeds size limit".into())}
                rows.push((obj.hash,obj.size));
            }
            rows.sort_unstable_by_key(|r|r.0);
            let mut jobs:Vec<(String,Option<u64>)>=Vec::with_capacity(rows.len());
            for (hash,size) in rows {
                if let Some((_,old))=jobs.last_mut().filter(|(h,_)|h==hash) {
                    if old.is_some() && size.is_some() && *old!=size{return Err("Conflicting asset sizes".into())}
                    if old.is_none(){*old=size}
                } else {jobs.push((hash.to_owned(),size))}
            }
            return Ok(AssetPlan{index:serde_json::json!({}),jobs})
        }
    }
    decode_original(raw)
}
fn decode_original(raw:&[u8])->R<AssetPlan>{
    let mut index:Value=serde_json::from_slice(raw)?;
    let jobs=asset_jobs(index["objects"].as_object().ok_or("Assets missing")?)?;
    if index["virtual"]!=true && index["map_to_resources"]!=true {index=serde_json::json!({})}
    Ok(AssetPlan{index,jobs})
}

#[test]
fn blood_index_parity(){
    for raw in [
        r#"{"objects":{}}"#,r#"{"objects":{"x":{"hash":"bad"}}}"#,
        r#"{"objects":{"x":{"hash":"0123456789012345678901234567890123456789","size":2147483649}}}"#,
        r#"{"objects":{"x":{"hash":"0123456789012345678901234567890123456789","size":3},"y":{"hash":"0123456789012345678901234567890123456789","size":2}}}"#,
        r#"{"objects":{"x":{"hash":"0123456789012345678901234567890123456789"},"y":{"hash":"0123456789012345678901234567890123456789","size":2}}}"#,
        r#"{"map_to_resources":true,"objects":{"a":{"hash":"0123456789012345678901234567890123456789"}}}"#,
        r#"{"objects":{"a\u002fb":{"hash":"0123456789012345678901234567890123456789"}}}"#,
    ] {
        let map=|r:R<AssetPlan>|r.map(|p|(p.index,p.jobs)).map_err(|e|e.to_string());
        assert_eq!(map(decode_original(raw.as_bytes())),map(decode_index(raw.as_bytes())));
    }
}
#[test]
fn blood_index_speed(){
    let mut objects=serde_json::Map::new();
    for i in 0..20000u64{
        let hash=format!("{:016x}{:024x}",i.wrapping_mul(11400714819323198485),i);
        objects.insert(format!("minecraft/assets/file-{i}.png"),serde_json::json!({"hash":hash,"size":i}));
    }
    let raw=serde_json::to_vec(&serde_json::json!({"objects":objects})).unwrap();
    assert_eq!(decode_index(&raw).unwrap().jobs,decode_original(&raw).unwrap().jobs);
    let mut times=[Vec::new(),Vec::new()];
    for i in 0..11{
        for k in [i%2,1-i%2]{
            let now=std::time::Instant::now();
            let f=if k==0{decode_original}else{decode_index};
            std::hint::black_box(f(&raw).unwrap());
            times[k].push(now.elapsed().as_micros());
        }
    }
    for t in &mut times{t.sort_unstable()}
    println!("VB_INDEX_US old={} new={}",times[0][5],times[1][5]);
}
#[test]
fn blood_catalog_hit_and_expiry(){
    let raw=br#"{"versions":[{"id":"test-blood","sha1":"0123456789012345678901234567890123456789"}]}"#;
    let seed=|age|*CATALOG_BYTES.lock().unwrap()=Some((std::time::Instant::now()-std::time::Duration::from_secs(age),std::sync::Arc::from(&raw[..])));
    seed(0);
    assert!(catalog_match("absent").is_none());
    assert_eq!(&*catalog_match("test-blood").unwrap().0,raw);
    seed(121);
    assert!(catalog_match("test-blood").is_none());
}
