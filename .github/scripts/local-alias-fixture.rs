
#[cfg(all(windows, test))]
#[test]
fn real_short_names() {
    use std::{env,fs,process::Command};
    let root = PathBuf::from(env::var_os("LOCALAPPDATA").unwrap()).join("Temp")
        .join(format!("ws-alias-validation-{}",std::process::id()));
    fs::create_dir(&root).unwrap();
    let paths = ["WinStrata observer first.exe", "WinStrata observer second.exe"].map(|name| root.join(name));
    let mut aliases = Vec::new();
    for (index,path) in paths.iter().enumerate() {
        fs::copy(env::current_exe().unwrap(),path).unwrap();
        let r = Command::new("python").args(["-c",r#"
import ctypes,sys,os
b=ctypes.create_unicode_buffer(32768)
n=ctypes.windll.kernel32.GetShortPathNameW(sys.argv[1],b,len(b))
assert 0 < n < len(b)
sys.stdout.write(os.path.basename(b.value))
"#]).arg(path).output().unwrap();
        assert!(r.status.success());
        let alias=root.join(String::from_utf8(r.stdout).unwrap().trim());
        assert_ne!(alias.file_name(),path.file_name(), "NTFS short name required");
        assert_eq!(fs::canonicalize(&alias).unwrap(),fs::canonicalize(path).unwrap());
        aliases.push((index,alias));
    }
    let mut selection=Selection { paths: paths.to_vec(), aliases, siblings:false, caller:"strata.dependency".into() };
    for _ in 0..2 {
        for (index,p) in &selection.aliases {
            assert!(observed_key(&selection,p)==key(&selection.paths[*index]), "verified NTFS alias {index} mapped to a different target");
        }
        selection.aliases.reverse();
    }
    println!("ALIAS_PASS 2 distinct long files, their real NTFS short names, same parent, both orders");
}
