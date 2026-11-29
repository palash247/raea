use super::*;

/// `raea mezz [--check] PATH...`: the sources under each PATH (followed through links, folders to four levels)
/// that want an optimized copy, made one at a time (or only listed, with --check). JSON: each source, what it is.
pub fn mezz(args: &[String]) -> R<String> {
    let check = args.iter().any(|a| a == "--check");
    let mut files = Vec::new();
    fn walk(p: &Path, depth: usize, out: &mut Vec<PathBuf>) {
        if p.is_dir() {
            if depth > 4 {
                return;
            }
            let Ok(rd) = std::fs::read_dir(p) else { return };
            let mut es: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'))).collect();
            es.sort();
            for e in es {
                walk(&e, depth + 1, out);
            }
        } else if matches!(p.extension().and_then(|x| x.to_str()).map(str::to_ascii_lowercase).as_deref(), Some("mp4" | "mov" | "m4v")) {
            out.push(p.to_path_buf());
        }
    }
    for a in args.iter().filter(|a| !a.starts_with("--")) {
        walk(Path::new(a), 0, &mut files);
    }
    let mut report = Vec::new();
    for f in files {
        let state = if raea_io_media::mezz::has(&f) {
            "ready".to_string()
        } else if !raea_io_media::mezz::probe(&f).is_some_and(|p| p.wants()) {
            "not needed".to_string()
        } else if check {
            "wanted".to_string()
        } else {
            let t = std::time::Instant::now();
            match raea_io_media::mezz::make(&f) {
                Ok(_) => format!("made in {:.1} s", t.elapsed().as_secs_f64()),
                Err(e) => format!("failed: {e}"),
            }
        };
        report.push(json!({"source": f, "copy": state}));
    }
    // range copies: an edit's frames (a folder's edit.tsx, or a .tsx named) show parts of long-GOP sources that have no
    // whole copy (1080p and under, or too long to copy whole): those parts, merged across gaps of up to 2 s and
    // padded by 1 s, get copies of their own (mezz::make_range)
    for a in args.iter().filter(|a| !a.starts_with("--")) {
        let p = Path::new(a);
        let tsx = if p.is_dir() { p.join("edit.tsx") } else { p.to_path_buf() };
        if tsx.extension().and_then(|x| x.to_str()) != Some("tsx") || !tsx.is_file() {
            continue;
        }
        let times = match raea_runtime_live::Live::open_baked(&tsx) {
            Ok(mut l) => l.video_times(),
            Err(e) => {
                report.push(json!({"edit": tsx, "ranges": format!("failed: {e}")}));
                continue;
            }
        };
        let mut by: std::collections::BTreeMap<PathBuf, Vec<f64>> = Default::default();
        for (file, t) in times {
            by.entry(file).or_default().push(t);
        }
        for (file, mut ts) in by {
            if raea_io_media::mezz::has(&file) || !raea_io_media::mezz::probe(&file).is_some_and(|p| p.long_gop()) {
                continue;
            }
            ts.sort_by(f64::total_cmp);
            let mut spans: Vec<(f64, f64)> = Vec::new();
            for t in ts {
                match spans.last_mut() {
                    Some(s) if t - s.1 <= 2.0 => s.1 = t,
                    _ => spans.push((t, t)),
                }
            }
            for (a, b) in spans {
                let (a, b) = ((a - 1.0).max(0.0), b + 1.0);
                let covered = raea_io_media::mezz::ranges(&file).iter().any(|r| r.start <= a + 1e-6 && r.end >= b - 1e-6);
                let state = if covered {
                    "ready".to_string()
                } else if check {
                    "wanted".to_string()
                } else {
                    let t = std::time::Instant::now();
                    match raea_io_media::mezz::make_range(&file, a, b) {
                        Ok(_) => format!("made in {:.1} s", t.elapsed().as_secs_f64()),
                        Err(e) => format!("failed: {e}"),
                    }
                };
                report.push(json!({"source": file, "range": [(a * 1000.0).round() / 1000.0, (b * 1000.0).round() / 1000.0], "copy": state}));
            }
        }
    }
    Ok(serde_json::to_string_pretty(&report).unwrap_or_default())
}



/// `raea goal`'s verbs (docs/goal.feature): the loop's runner, sdk/goal/src/run.ts, run here on raea's JavaScriptCore
/// with Node's core. `goal gates` (the record and critic gates the packs read) is apps/make's, and `goal next` this
/// binary's own (next()).
pub const GOAL_TS: &[&str] = &["check", "tasks", "seen", "judge"];

/// The goal verbs' usage, under the help's (usage.rs reads each verb's flags from it).
pub const GOAL_USAGE: &str = "raea goal check [FILE...] [--at edit|render|publish|done] [--goal NAME] [--only ID,...] [--manifest render.json] [--json]   (every rule each goal of brief.ts is held to at that moment: its kind's packs, its rules and its own checks; with no goal, the floor; every project is also held to `registered`, every raea file reached from brief.ts; review/goal.json; exit 1 on an error. The hook runs it at every save (edit) and stop (done), a render at its end, raea cloud at publish)
       raea goal tasks [DIR] [--json] | raea goal tasks [DIR] --apply EDITS.json|- | raea goal tasks [DIR] --put PUT.json|-   (the brief's plan as the brief's run gives it: open tasks by id, or all as JSON; --apply writes edits by task id back where each task is written, refusing one made by code; a project with no plan gets plan.ts, imported by brief.ts; --put {plan, base} writes the whole plan back only while the brief's is still base)
       raea goal seen FILE [\"what you see and would change\"] [--surprise \"SECONDS s: what it is\"]   (FILE's contact sheet beside it, to look at every frame; with words, what was seen of FILE as it is now)
       raea goal judge [--goal NAME] [--by claude|kimi]   (a goal's `says` rules judged by a fresh critic that only reads; review/judge/NAME.json)
       raea goal next [DIR]   (the two or three useful next steps for the project, from its brief, its goals, compositions, renders and checks)";

/// One of GOAL_TS's verbs (or `make place`): printed as it says, and the process exits with its code (1 on an
/// error-level finding, 2 when it couldn't run), so the hook and raea cloud read the outcome from the exit alone
pub fn goal_ts(args: &[String]) -> R<String> {
    let code = goal_run(args)?;
    std::process::exit(code)
}

/// The render moment (docs/goal.feature MK34): `raea goal check OUT --at render` on the video a render just wrote, its
/// findings printed after the render's, 1 on an error. Not for a render inside another (RAEA_RECORD=off: a review's
/// tiles, a quick check's stills) or one on raea cloud's farm (RAEA_GOAL_RENDER=0: the box that sent it runs it).
pub fn render_moment(args: &[String]) -> i32 {
    let off = |k: &str| std::env::var(k).is_ok_and(|v| v == "0" || v == "off");
    if args.first().map(String::as_str) != Some("render") || off("RAEA_GOAL_RENDER") || off("RAEA_RECORD") {
        return 0;
    }
    let flag = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let Some(out) = flag("-o").filter(|o| matches!(Path::new(o).extension().and_then(|e| e.to_str()), Some("mp4" | "mov" | "webm")) && Path::new(o).is_file()) else {
        return 0;
    };
    let mut a: Vec<String> = vec!["goal".into(), "check".into(), out, "--at".into(), "render".into()];
    if let Some(m) = flag("--manifest") {
        a.extend(["--manifest".into(), m]);
    }
    match goal_run(&a) {
        Ok(1) => {
            println!("fix every ERROR above, then render again");
            1
        }
        Ok(_) => 0,
        // no runner (an install without the SDK): the render stands, and says so
        Err(e) => {
            println!("raea goal check: {e}");
            0
        }
    }
}

/// `raea goal VERB ...` (and `raea make place`) run by sdk/goal/src/run.ts on raea's JavaScriptCore; its output
/// printed, its exit returned
fn goal_run(args: &[String]) -> Result<i32, String> {
    let script = raea_io_home::home().join("sdk/goal/src/run.ts");
    if !script.is_file() {
        return Err(format!("no goal runner at {}: reinstall raea (curl -fsSL https://raea.io/install | sh)", script.display()));
    }
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    // what doctor says of brief.ts's goals (core/brief keeps the types and their doctor): said before anything runs
    let doctor: Vec<String> = raea_app_make::brief_path(Path::new("."))
        .filter(|b| raea_app_make::has_goal(b))
        .and_then(|b| raea_app_make::read_goals(&b).ok())
        .filter(|gs| !gs.is_empty())
        .map(|gs| raea_core_brief::goal::doctor_all(&raea_core_brief::goal::Goals::Many(gs)))
        .unwrap_or_default();
    // SAFETY: set before the runner's thread starts, and nothing else here reads the environment meanwhile
    unsafe {
        if std::env::var_os("RAEA_REAL").is_none() {
            std::env::set_var("RAEA_REAL", &me);
        }
        std::env::set_var("RAEA_GOAL_DOCTOR", serde_json::to_string(&doctor).unwrap_or_default());
    }
    // `--apply -`: the edits on stdin, read here and handed to the run (it has no pipe of its own)
    let stdin = if args.windows(2).any(|w| (w[0] == "--apply" || w[0] == "--put") && w[1] == "-") { std::io::read_to_string(std::io::stdin()).unwrap_or_default() } else { String::new() };
    let r = raea_native::js::run_node(&script, &args[1..], stdin, std::time::Duration::from_secs(6 * 3600));
    print!("{}", r.stdout);
    eprint!("{}", r.stderr);
    Ok(r.exit)
}

/// The agent shell's own verbs (engine/cli/src/index.ts) this binary runs; the rest come one by one (docs/agent-surfaces.md)
pub const SHELL: &[&str] = &["init", "cut", "words", "frame", "component", "brand", "library", "show", "clothes", "bug"];

/// One of SHELL's verbs: @raea/cli's handler, run by engine/cli/src/native.ts on raea's JavaScriptCore with Node's core, so the
/// verb's one source is its TypeScript. native.ts answers the host's ops it needs, and runs this binary for the engine's verbs.
pub fn shell(args: &[String]) -> R<String> {
    let script = raea_io_home::home().join("engine/cli/src/native.ts");
    if !script.is_file() {
        return Err(format!("no agent shell at {}: reinstall raea (curl -fsSL https://raea.io/install | sh)", script.display()));
    }
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let argv: Vec<String> = std::iter::once(me.display().to_string()).chain(args.iter().cloned()).collect();
    let r = raea_native::js::run_node(&script, &argv, String::new(), std::time::Duration::from_secs(3600));
    if r.exit != 0 {
        return Err(format!("{}{}", r.stdout, r.stderr).trim().to_string());
    }
    eprint!("{}", r.stderr);
    Ok(r.stdout.trim_end().to_string())
}
