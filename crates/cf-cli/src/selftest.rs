use cf_core::Result;
use cf_store::Store;

pub fn run_selftest() -> Result<()> {
    cf_parse::selftest::run()?;
    let store = Store::open_in_memory()?;
    let id = store.begin_run("selftest", "{}")?;
    store.insert_credentials(id, &[("a@b.com".into(), "pw".into(), 44, "b.com".into())])?;
    store.dedupe_insert(id, &["k1".into(), "k2".into()])?;
    assert!(store.dedupe_contains(id, "k1")?);
    assert_eq!(store.total_credentials()?, 1);
    let (iid, ins) = store.inbox_upsert(1, 2, "fid", "x.txt", &cf_core::util::sha256_hex(b"x"), 1, "/tmp/x")?;
    assert!(ins);
    store.inbox_mark(iid, "done", Some(id), None)?;
    println!("CF-STORE SELFTEST OK — schema, credentials, dedupe, inbox verified.");
    Ok(())
}
