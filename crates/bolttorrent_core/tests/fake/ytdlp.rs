//! A made-up yt-dlp for `end_to_end/video.rs`, compiled there. It asks nobody: what it says and does stands in files of
//! the folder that BT_FAKE names. It understands only the options BoltTorrent gives it, and only as far as the tests go.

use std::{
    env, fs,
    io::Write as _,
    path::{Path, PathBuf},
    process::{Command, exit},
    thread::sleep,
    time::Duration,
};

fn main() {
    let home = PathBuf::from(env::var_os("BT_FAKE").expect("BT_FAKE"));
    let args: Vec<String> = env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "--beat") {
        // A program that one starts itself: it lives until somebody ends it.
        loop {
            add(&home.join("beat"), ".");
            sleep(Duration::from_millis(30));
        }
    }
    let word = |name: &str| fs::read_to_string(home.join(name)).unwrap_or_default();
    let proxies: Vec<String> = env::vars().filter(|(k, _)| k.to_lowercase().ends_with("_proxy")).map(|(k, v)| format!("{}={v}", k.to_lowercase())).collect();
    add(&home.join("asked"), &format!("{}\t{}\n", args.join("\u{1}"), proxies.join(" ")));
    Command::new(env::current_exe().unwrap()).arg("--beat").spawn().unwrap();
    if !word("error").is_empty() {
        eprintln!("WARNING: something\n{}", word("error"));
        exit(1);
    }
    if args.iter().any(|a| a == "--dump-single-json") {
        sleep(Duration::from_millis(word("slow").trim().parse().unwrap_or(0)));
        print!("{}", word("page"));
        exit(0);
    }
    let after = |name: &str| args[args.iter().position(|a| a == name).unwrap() + 1].clone();
    let ids: Vec<String> = after("--format").split('\'').skip(1).step_by(2).map(str::to_owned).collect();
    let size: usize = word("size").trim().parse().unwrap();
    let pace = args.iter().position(|a| a == "--limit-rate").map(|i| args[i + 1].parse::<usize>().unwrap());
    let pace = pace.or_else(|| word("pace").trim().parse().ok());
    let whole = ids.join("+");
    // A stream without ffmpeg: packets of MPEG-TS under the name of an MP4, as the real one leaves it.
    let parts = !word("parts").is_empty();
    for id in &ids {
        let name = if ids.len() > 1 { format!("video.{whole}.f{id}.mp4") } else { format!("video.{whole}.mp4") };
        if Path::new(&name).exists() {
            continue;
        }
        let part = format!("{name}.part");
        let mut file = fs::OpenOptions::new().create(true).append(true).open(&part).unwrap();
        let mut have = file.metadata().unwrap().len() as usize;
        add(&home.join("from"), &format!("{id} {have}\n"));
        while have < size {
            let n = (64 << 10).min(size - have);
            // Each byte says where it belongs: a file that was glued wrongly shows.
            file.write_all(&(have..have + n).map(|i| if i % 188 == 0 && parts { 0x47 } else { (i / 1000 % 251) as u8 }).collect::<Vec<u8>>()).unwrap();
            have += n;
            println!("bt227|{size}|NA|{id}");
            if let Some(pace) = pace {
                sleep(Duration::from_secs_f64(n as f64 / pace as f64));
            }
        }
        drop(file);
        fs::rename(&part, &name).unwrap();
    }
    if ids.len() > 1 {
        let parts: Vec<String> = ids.iter().map(|id| format!("video.{whole}.f{id}.mp4")).collect();
        let all: Vec<u8> = parts.iter().flat_map(|p| fs::read(p).unwrap()).collect();
        fs::write(format!("video.{whole}.mkv"), all).unwrap();
        for p in parts {
            fs::remove_file(p).unwrap();
        }
    }
    if !word("other").is_empty() {
        fs::write(word("other").trim(), "x").unwrap();
    }
}

fn add(file: &Path, text: &str) {
    fs::OpenOptions::new().create(true).append(true).open(file).unwrap().write_all(text.as_bytes()).unwrap();
}
