// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

const RC: &str = "res/brename.rc";

fn sync_version(rc: &str, version: &str) -> String {
    let mut n = version.split(['.', '-', '+']).take(3).map(|p| p.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>();
    n.resize(3, 0);
    let numeric = format!("{},{},{},0", n[0], n[1], n[2]);
    rc.split_inclusive('\n')
        .map(|line| {
            let body = line.trim_end_matches(['\r', '\n']);
            let end = &line[body.len()..];
            let indent = &body[..body.len() - body.trim_start().len()];
            let t = body.trim_start();
            let new = if t.starts_with("FILEVERSION ") {
                format!("{indent}FILEVERSION {numeric}")
            } else if t.starts_with("PRODUCTVERSION ") {
                format!("{indent}PRODUCTVERSION {numeric}")
            } else if t.starts_with("VALUE \"FileVersion\",") {
                format!("{indent}VALUE \"FileVersion\", \"{version}\"")
            } else if t.starts_with("VALUE \"ProductVersion\",") {
                format!("{indent}VALUE \"ProductVersion\", \"{version}\"")
            } else {
                body.to_string()
            };
            format!("{new}{end}")
        })
        .collect()
}

fn main() {
    println!("cargo:rerun-if-changed={RC}");
    println!("cargo:rerun-if-changed=res/brename.ico");
    println!("cargo:rerun-if-changed=res/update.ico");
    println!("cargo:rerun-if-changed=res/brename.manifest");
    println!("cargo:rerun-if-changed=Cargo.toml");
    let version = std::env::var("CARGO_PKG_VERSION").expect("CARGO_PKG_VERSION");
    let rc = std::fs::read_to_string(RC).expect(RC);
    let synced = sync_version(&rc, &version);
    if synced != rc {
        std::fs::write(RC, &synced).expect(RC);
        println!("cargo:warning={RC}: version set to {version} from Cargo.toml");
    }
    embed_resource::compile(RC, embed_resource::NONE).manifest_optional().expect(RC);
}
