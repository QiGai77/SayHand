//! User-specified independent visual jobs. Each worker reads only its own crop
//! of one immutable desktop frame; no worker can issue input actions.
use crate::{capture, config::Config, displays, frame, ledger::Ledger, overlay::{Overlay, Tip}, vision::Vision, work_lanes::{Key, Stage, MAX_WORKERS}};
use anyhow::{Context, Result, bail};
use futures_util::{stream::FuturesUnordered, StreamExt};
use serde::Deserialize;
use std::{path::Path, sync::Arc, time::{Duration, Instant}};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TaskFile {
    /// 1-based display number, same order as `sayhand check`.
    display: usize,
    jobs: Vec<ReadJob>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReadJob {
    name: String,
    /// Pixel rectangle relative to the selected display (not desktop origin).
    rect: [u32; 4],
    question: String,
}

fn validate(file: &TaskFile, width: u32, height: u32) -> Result<()> {
    if !(2..=MAX_WORKERS).contains(&file.jobs.len()) {
        bail!("并行任务数量须为 2–{MAX_WORKERS}");
    }
    for (i, job) in file.jobs.iter().enumerate() {
        let [x0, y0, x1, y1] = job.rect;
        if x1 <= x0 || y1 <= y0 || x1 > width || y1 > height || x1 - x0 < 16 || y1 - y0 < 16 {
            bail!("第 {} 个任务的矩形无效或超出显示器", i + 1);
        }
        if job.rect == [0, 0, width, height] {
            bail!("第 {} 个任务覆盖整块显示器，请仅选择需要分析的区域", i + 1);
        }
        if job.name.chars().any(char::is_control) || job.name.trim().is_empty() || job.name.chars().count() > 60 || job.question.trim().is_empty() || job.question.chars().count() > 2000 {
            bail!("第 {} 个任务需要名称和问题，名称最多 60 字，问题最多 2000 字", i + 1);
        }
    }
    Ok(())
}

// Bind the selection before potentially slow account authorization. snapshot()
// checks the same geometry and index both before and after the capture.
pub(crate) struct Selection {
    index: usize,
    display: displays::Display,
    jobs: Vec<ReadJob>,
}

pub(crate) fn load(path: &Path) -> Result<Selection> {
    use std::io::Read;
    let mut json = String::new();
    std::fs::File::open(path)?.take(65_537).read_to_string(&mut json)?;
    if json.len() > 65_536 { bail!("任务文件超过 64 KiB"); }
    let file: TaskFile = serde_json::from_str(&json).context("读取并行任务 JSON")?;
    let display = file.display.checked_sub(1).context("显示器编号从 1 开始")?;
    let all = displays::list();
    let d = all.get(display).context("找不到指定显示器")?;
    validate(&file, d.w, d.h)?;
    Ok(Selection { index: display, display: *d, jobs: file.jobs })
}

// Copy only the approved pixels before filtering. A resampling kernel must
// never have access to pixels just outside the requested rectangle.
fn crop_jpeg(source: &frame::Frame, [x0, y0, x1, y1]: [u32; 4], quality: u8) -> Result<Vec<u8>> {
    let (w, h) = (x1 - x0, y1 - y0);
    let scale = (1600.0 / w.max(h) as f64).min(1.0);
    let size = ((w as f64 * scale).round().max(1.0) as u32, (h as f64 * scale).round().max(1.0) as u32);
    let mut pixels = Vec::with_capacity(w as usize * h as usize * 4);
    for y in y0..y1 {
        let start = (y as usize * source.w as usize + x0 as usize) * 4;
        pixels.extend_from_slice(&source.bgra[start..start + w as usize * 4]);
    }
    frame::Frame::new(w, h, pixels).jpeg_in(quality, size)
}

pub(crate) async fn run(cfg: &Config, vision: Arc<Vision>, ledger: Ledger, file: Selection) -> Result<()> {
    let (index, d) = (file.index, file.display);

    // Reserve every request before capturing or sending any crop. No partially
    // started group when the remaining budget cannot pay for the whole group.
    let mut holds = Vec::new();
    for _ in &file.jobs {
        holds.push(ledger.hold(&vision.provider.model, &vision.provider.tier, 1).context("并行任务超过费用预算")?);
    }
    let frame = tokio::time::timeout(Duration::from_secs(5),
        tokio::task::spawn_blocking(move || capture::snapshot(d, index)))
        .await.context("桌面捕获超时")???;
    // Encode all selected crops before showing any overlays. No complete desktop
    // screenshot is uploaded or persisted by this command.
    let mut images = Vec::new();
    for job in &file.jobs {
        images.push(crop_jpeg(&frame, job.rect, cfg.screen.jpeg_quality)?);
    }
    drop(frame);

    let rest = Duration::from_secs_f64(cfg.mouse.rest_s);
    let mut tip = Tip::default();
    if let Some(neon) = cfg.mouse.neon() {
        match Overlay::start(Default::default(), cfg.mouse.size, rest, Some(neon)) {
            Ok(o) => tip = tip.with_workers(o),
            Err(e) => println!("指针不可用：{e:#}"),
        }
    }
    let mut pending = FuturesUnordered::new();
    let pool = crate::work_pool::Pool::new(MAX_WORKERS);
    let n = file.jobs.len();
    for (i, ((job, image), hold)) in file.jobs.into_iter().zip(images).zip(holds).enumerate() {
        let key = Key { flight: 0, sequence: i as u64, stage: Stage::Checking };
        let [x0, y0, x1, y1] = job.rect;
        let center = (d.x + (x0 + (x1 - x0) / 2) as i32, d.y + (y0 + (y1 - y0) / 2) as i32);
        tip.show_worker(key, center, &format!("分析：{}", job.name));
        let (v, pool) = (vision.clone(), pool.clone());
        pending.push(async move {
            let started = Instant::now();
            let answer = pool.run(v.inspect_crop(&image, &job.question, hold)).await;
            (key, i, job.name, started.elapsed(), answer)
        });
    }
    let mut errors = 0;
    // Observe completion in actual completion order. Failure in one worker does
    // not cancel or fabricate results for another.
    loop {
        tokio::select! {
            next = pending.next() => {
                let Some((key, i, name, elapsed, result)) = next else { break };
                tip.retain_workers(|k| k != key);
                match result {
                    Ok(text) => println!("[{}/{}] {} ({:.1}s)\n{}", i + 1, n, printable(&name), elapsed.as_secs_f64(), printable(&text)),
                    Err(e) => { errors += 1; eprintln!("[{}/{}] {} 失败：{}", i + 1, n, printable(&name), printable(&e.to_string())); }
                }
            }
            _ = tokio::signal::ctrl_c() => {
                tip.retain_workers(|_| false);
                bail!("用户取消，未完成的任务不会继续");
            }
        }
    }
    println!("完成 {}/{n} 项；本次费用 ${:.4}", n - errors, ledger.spent().0);
    if errors > 0 { bail!("{errors} 项未成功"); }
    Ok(())
}

fn printable(s: &str) -> String {
    s.chars().filter(|&c| !c.is_control() || c == '\n' || c == '\t').collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn group() -> TaskFile {
        TaskFile { display: 1, jobs: vec![
            ReadJob { name: "A".into(), rect: [0, 0, 20, 20], question: "Read A".into() },
            ReadJob { name: "B".into(), rect: [20, 0, 40, 20], question: "Read B".into() },
        ] }
    }
    #[test]
    fn model_output_cannot_write_terminal_control_sequences() {
        assert_eq!(printable("a\u{1b}[2J\u{7}b\n"), "a[2Jb\n");
    }
    #[test]
    fn scaled_crop_is_independent_of_surrounding_pixels() {
        let mut f = frame::Frame::new(3220, 40, vec![0; 3220 * 40 * 4]);
        let rect = [10, 4, 3210, 36];
        let jpeg = crop_jpeg(&f, rect, 90).unwrap();
        let decoded = frame::Frame::from_jpeg(&jpeg).unwrap();
        assert_eq!((decoded.w, decoded.h), (1600, 16));
        for (i, pixel) in f.bgra.chunks_exact_mut(4).enumerate() {
            if !(10..3210).contains(&(i % 3220)) || !(4..36).contains(&(i / 3220)) {
                pixel.fill(255);
            }
        }
        assert_eq!(crop_jpeg(&f, rect, 90).unwrap(), jpeg);
    }

    #[test]
    fn rejects_full_display_and_multiline_job_names() {
        let mut f = group();
        f.jobs[0].rect = [0, 0, 40, 20];
        assert!(validate(&f, 40, 20).is_err());
        let mut f = group();
        f.jobs[0].name = "A\nB".into();
        assert!(validate(&f, 40, 20).is_err());
    }

    #[test]
    fn rejects_outside_empty_and_oversized_groups() {
        let mut f = group();
        assert!(validate(&f, 40, 20).is_ok());
        assert!(validate(&f, 39, 20).is_err());
        f.jobs[0].question.clear();
        assert!(validate(&f, 40, 20).is_err());
        f.jobs.pop();
        assert!(validate(&f, 40, 20).is_err());
    }
}
