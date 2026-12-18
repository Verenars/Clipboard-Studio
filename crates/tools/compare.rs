//! Compare optimized builds using the shared crates/presentation/workload.rs benchmark
//! and the private AppKit smoke test. Data rows are written to stdout in ns.
//! Pass the old and new test executables followed by both app executables.
//! For longer, UI-free runs pass --history or --queue and the test pair.
use std::{
    collections::BTreeMap,
    env,
    ffi::OsStr,
    io,
    process::{Command, Output},
};

type Samples = BTreeMap<String, Vec<[u64; 2]>>;

fn run(exe: &OsStr, args: &[&str]) -> io::Result<String> {
    let Output {
        status,
        stdout,
        stderr,
    } = Command::new(exe).args(args).output()?;
    if !status.success() {
        return Err(io::Error::other(format!(
            "{exe:?} {status} {} {}",
            String::from_utf8_lossy(&stdout),
            String::from_utf8_lossy(&stderr)
        )));
    }
    Ok(String::from_utf8_lossy(&stdout).into_owned())
}

#[derive(Clone, Copy, PartialEq)]
enum Suite {
    History,
    Queue,
    Ui,
}

fn parse(text: &str, kind: Suite) -> io::Result<BTreeMap<String, u64>> {
    let ui = kind == Suite::Ui;
    let mut results = BTreeMap::new();
    for line in text.lines() {
        if let Some((_, value)) = line.split_once("measure ")
            && !ui
        {
            let (key, count) = value
                .split_once(' ')
                .ok_or_else(|| io::Error::other("Ölçüm adı yok"))?;
            let ns = count.parse().map_err(io::Error::other)?;
            results.insert(key.to_owned(), ns);
        }
        if let Some((_, value)) = line.split_once("200 seçim güncellemesi ")
            && ui
        {
            let (ms, _) = value
                .split_once(" ms")
                .ok_or_else(|| io::Error::other("Arayüz süresi yok"))?;
            let ns = (ms.parse::<f64>().map_err(io::Error::other)? * 1e6).round() as u64;
            results.insert("ui_200".into(), ns);
        }
    }
    let expected = match kind {
        Suite::Ui => 1,
        Suite::History => 9,
        Suite::Queue => 4,
    };
    if results.len() != expected || results.values().any(|v| *v == 0) {
        return Err(io::Error::other("Eksik veya geçersiz ölçüm"));
    }
    Ok(results)
}

fn suite(paths: [&OsStr; 2], kind: Suite, repetitions: usize, out: &mut Samples) -> io::Result<()> {
    let args: &[&str] = if kind == Suite::Ui {
        &["--check-ui"]
    } else {
        &[
            "--exact",
            if kind == Suite::Queue {
                "workload::queue_workload"
            } else {
                "workload::history_workload"
            },
            "--ignored",
            "--nocapture",
            "--test-threads=1",
        ]
    };
    // An unrecorded warm-up precedes each suite. Alternate the run order.
    for i in 0..=repetitions {
        let mut pair = BTreeMap::<String, [u64; 2]>::new();
        for index in [i % 2, 1 - i % 2] {
            for (key, value) in parse(&run(paths[index], args)?, kind)? {
                pair.entry(key).or_default()[index] = value;
            }
        }
        for (key, row) in pair {
            if row.contains(&0) {
                return Err(io::Error::other("Farklı ölçüm kümeleri"));
            }
            if i > 0 {
                out.entry(key).or_default().push(row);
            }
        }
    }
    Ok(())
}

fn median(values: &[[u64; 2]], column: usize) -> u64 {
    let mut sorted = values.iter().map(|pair| pair[column]).collect::<Vec<_>>();
    sorted.sort_unstable();
    sorted[sorted.len() / 2]
}

fn main() -> io::Result<()> {
    let paths = env::args_os().skip(1).collect::<Vec<_>>();
    let mut out = Samples::new();
    match paths.as_slice() {
        [flag, before, after] if flag == "--history" => {
            suite([before, after], Suite::History, 101, &mut out)?
        }
        [flag, before, after] if flag == "--queue" => {
            suite([before, after], Suite::Queue, 51, &mut out)?
        }
        [before_test, after_test, before_app, after_app] => {
            suite([before_test, after_test], Suite::History, 11, &mut out)?;
            suite([before_app, after_app], Suite::Ui, 7, &mut out)?;
        }
        _ => {
            return Err(io::Error::other(
                "compare <eski-test> <yeni-test> <eski-app> <yeni-app> veya compare (--history|--queue) <eski-test> <yeni-test>",
            ));
        }
    }
    println!("workload,round,before_ns,after_ns");
    for (key, rows) in out {
        for (i, [old, new]) in rows.iter().enumerate() {
            println!("{key},{},{old},{new}", i + 1);
        }
        let old = median(&rows, 0) as f64 / 1e6;
        let new = median(&rows, 1) as f64 / 1e6;
        eprintln!(
            "{key:20} {old:9.4}  {new:9.4}  {:+.1}%",
            (new / old - 1.) * 100.
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_empty_reports_and_uses_the_middle_sample() -> io::Result<()> {
        assert!(parse("", Suite::History).is_err());
        assert_eq!(
            parse("200 seçim güncellemesi 1.2 ms", Suite::Ui)?.get("ui_200"),
            Some(&1_200_000)
        );
        assert_eq!(median(&[[1, 5], [10, 2], [4, 3]], 0), 4);
        Ok(())
    }
}
