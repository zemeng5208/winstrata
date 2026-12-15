from pathlib import Path

source = Path("core/src/hybrid/mod.rs")
s = source.read_text(encoding="utf-8")
def once(before, after):
    global s
    assert s.count(before) == 1, before
    s = s.replace(before, after)

once("        file.write_all(&buf.bytes)?;\n        file.sync_all()?;", """        #[cfg(test)]
        if fault_stage("segment-partial") {
            file.write_all(&buf.bytes[..buf.bytes.len() / 2])?;
            block_for_parent("segment-partial");
        }
        file.write_all(&buf.bytes)?;
        #[cfg(test)]
        if fault_stage("segment-written") { block_for_parent("segment-written"); }
        file.sync_all()?;
        #[cfg(test)]
        if fault_stage("segment-synced") { block_for_parent("segment-synced"); }""")
once("    if let Err(error) = file.write_all(framed).and_then(|_| file.sync_all()) {", """    #[cfg(test)]
    if fault_stage("journal-partial") {
        file.write_all(&framed[..framed.len() / 2])?;
        block_for_parent("journal-partial");
    }
    if let Err(error) = file.write_all(framed).and_then(|_| {
        #[cfg(test)]
        if fault_stage("journal-written") { block_for_parent("journal-written"); }
        file.sync_all()
    }) {""")
once("        return Err(error);\n    }\n    Ok(())\n}\n\nfn segment_path(", """        return Err(error);
    }
    #[cfg(test)]
    if fault_stage("journal-synced") { block_for_parent("journal-synced"); }
    Ok(())
}

fn segment_path(""")
s += """
#[cfg(test)]
fn fault_stage(name: &str) -> bool {
    std::env::var("WS_TEST_POINT").as_deref() == Ok(name)
        && std::path::PathBuf::from(std::env::var_os("WS_TEST_TEMP").unwrap()).join("armed").exists()
}
#[cfg(test)]
fn block_for_parent(name: &str) -> ! {
    let root = std::path::PathBuf::from(std::env::var_os("WS_TEST_TEMP").unwrap());
    std::fs::write(root.join("ready"), name.as_bytes()).unwrap();
    std::thread::sleep(std::time::Duration::from_secs(45));
    panic!("parent did not stop the fixture child");
}
"""
source.write_text(s,encoding="utf-8")
tests=source.with_name("tests.rs")
tests.write_text(tests.read_text(encoding="utf-8")+"\n"+Path(".github/scripts/abrupt_exit.rs").read_text(encoding="utf-8"),encoding="utf-8")
