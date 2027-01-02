//! Opt-in, real desktop benchmark. It measures the normal agent path, not a
//! second executor. Only names, durations, counters and a manual verdict are kept.
use serde::Serialize;
use serde_json::{Value, json};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

#[derive(Serialize)]
pub struct Case { pub id: usize, pub level: u8, pub app: &'static str, pub prompt: &'static str, pub check: &'static str }
pub const CASES: &[Case] = &[
    Case { id:1, level:1, app:"Notepad", prompt:"在记事本写出1至20的平方表。另存为桌面SayHand平方表测试.txt，不覆盖已有文件。", check:"20行数值正确，文件已保存" },
    Case { id:2, level:1, app:"Windows", prompt:"在桌面新建SayHand测试目录。建立硬件、固件、文档三个子目录并压缩，不覆盖已有文件。", check:"三目录和新压缩包均存在" },
    Case { id:3, level:2, app:"Excel", prompt:"在新工作簿录入5种元件的数量和单价。用公式计算总价并画柱状图。", check:"5行数据、公式及图表" },
    Case { id:4, level:2, app:"Excel", prompt:"在新工作簿生成0至360度、每15度采样的三相正弦数据。绘制相差120度的三条曲线。", check:"25个采样点、3条正确相位曲线" },
    Case { id:5, level:3, app:"PowerPoint", prompt:"新建三页无人机产品介绍PPT。包含封面、参数表和系统框图。", check:"三页内容、图表清晰" },
    Case { id:6, level:3, app:"Blender", prompt:"新建80×60×10mm底板。四角开直径6mm通孔，外角R5。", check:"尺寸、四孔、R5，单一实体" },
    Case { id:7, level:4, app:"Blender", prompt:"新建外径50mm、厚8mm法兰。中心孔直径20mm，40mm分度圆上均布6个直径4mm孔。", check:"厚度、同心、六孔分度正确" },
    Case { id:8, level:4, app:"KiCad", prompt:"新建AMS1117-3.3稳压电路。加入输入输出滤波并完成ERC检查。", check:"正确引脚及电容、ERC结果" },
    Case { id:9, level:5, app:"Blender", prompt:"新建120×80×12mm底座。两耳厚12mm、高56mm、净距36mm，开同轴直径20mm孔。", check:"尺寸正确、同轴、无非流形边" },
    Case { id:10, level:5, app:"KiCad", prompt:"新建RP2040 USB供电四键宏键盘。完成原理图、双层PCB布局布线和ERC及DRC检查。", check:"供电、四键、USB、布线及检查" },
    Case { id:11, level:3, app:"Excel", prompt:"新建库存分析工作簿。商品表含A至H八种商品，单价10至80，每种初始库存10；订单表24行，三批依次订购A至H，数量分别为1、2、3。用跨表查找取单价，以SUMIFS按商品汇总销量、金额与余量，余量小于5标红，再制作采购金额图表。", check:"24单；每种销量6、余量4；总采购额2160；8个预警" },
    Case { id:12, level:4, app:"Excel", prompt:"新建财务费用分析簿。四个月、三类费用、两个地区的全组合共24行，月序m、类序c、区序r均从1开始，金额=100m+10c+r。建立数据表和数据透视表，将月份作行、费用类作列、地区作筛选，绘制总额柱状图并核对。", check:"24行；月合计729、1329、1929、2529；总额6516；地区筛选可用" },
    Case { id:13, level:4, app:"Excel", prompt:"新建《三相交流电压分析.xlsx》，含原始数据、计算分析、波形图三张工作表。频率50Hz、相峰值325V设为可编辑参数，角度0至355度每5度采样并计算时间；用引用参数的公式生成Ua、Ub、Uc（相位0、−120、+120度）和Uab、Ubc、Uca。计算六路RMS、峰值与三相和，保留两位小数，制作相电压和线电压两张曲线图（标题、图例、坐标和单位），冻结表头并统一排版，保存至新的桌面测试目录。修改峰值时计算和曲线必须联动。", check:"72点；相电压229.81V；线电压398.04V；三相和约0；三表两图；参数联动" },
    Case { id:14, level:5, app:"Excel", prompt:"新建谐波分析工作簿。角度0至359度逐度采样，信号为100sinθ+10sin3θ+5sin5θ；用Excel公式和SUMPRODUCT计算1、3、5、7次正余弦投影及幅值，计算总RMS及THD，绘制时域波形与频谱柱状图。", check:"360点；幅值100、10、5、0；RMS71.15；THD11.18%；两幅图" },
    Case { id:15, level:5, app:"Excel", prompt:"新建可交互销售仪表板。30行ID从1到30，地区为MOD(ID-1,3)+1，商品为MOD(ID-1,5)+1，数量为MOD(ID-1,4)+1，单价为商品编号乘10。用表格公式算金额、数据透视表分类汇总、地区切片器、KPI和条件格式，制作独立仪表板。", check:"30行；总金额2190；三个地区、五商品；筛选联动、公式与图表" },
];
const MAX_ROWS: usize = 2000;
const MAX_HISTORY: usize = 30;
fn ms(d: Duration) -> u64 { d.as_millis().min(u64::MAX as u128) as u64 }

#[derive(Serialize)]
struct Request { id: u64, at_ms: u64, first_action_ms: Option<u64>, total_ms: Option<u64>, status: &'static str }
#[derive(Serialize)]
struct Step { id: usize, request: u64, action: String, dispatched_ms: u64, start_ms: Option<u64>, last_input_ms: Option<u64>, finished_ms: Option<u64>, screen_wait_ms: Option<u64>, status: &'static str }
#[derive(Serialize)]
struct Run { run_id: u64, case: usize, model: String, speed: &'static str, parallel: &'static str, parallel_choice_ms: Option<u64>, #[serde(skip)] task: u64, #[serde(skip)] start: Instant, total_ms: Option<u64>, status: &'static str, verdict: Option<bool>, interventions: u32, requests: Vec<Request>, steps: Vec<Step>, truncated: bool }
impl Run {
    fn new(run_id: u64, case: usize, task: u64, model: String, speed: &'static str) -> Self { Self { run_id, case, model, speed, parallel:"default", parallel_choice_ms:None, task, start: Instant::now(), total_ms: None, status:"running", verdict:None, interventions:0, requests:vec![], steps:vec![], truncated:false } }
    fn elapsed(&self, t: Instant) -> u64 { ms(t.saturating_duration_since(self.start)) }
}
#[derive(Default)]
struct Book { next: u64, runs: Vec<Run>, error: Option<&'static str> }
static ACTIVE: AtomicBool = AtomicBool::new(false);
static BOOK: Mutex<Book> = Mutex::new(Book { next: 0, runs: vec![], error:None });
impl Book {
    fn active(&mut self, task: u64) -> Option<&mut Run> { self.runs.last_mut().filter(|r| r.task == task && r.status == "running") }
    fn start(&mut self, case: usize, task: u64, model: String, speed: &'static str) -> bool {
        if self.runs.last().is_some_and(|r| r.status == "running") || !CASES.iter().any(|c| c.id == case) { return false; }
        self.error = None;
        if self.runs.len() == MAX_HISTORY { self.runs.remove(0); }
        self.next = self.next.saturating_add(1);
        self.runs.push(Run::new(self.next, case, task, model, speed)); true
    }
    fn finish(&mut self, task: u64, status: &'static str) {
        if let Some(r) = self.active(task) { r.total_ms = Some(r.elapsed(Instant::now())); r.status = status; }
    }
    fn snapshot(&self) -> Value {
        let runs: Vec<Value> = self.runs.iter().map(|r| {
            let mut v = serde_json::to_value(r).expect("serializable report");
            let mut responses:Vec<u64> = r.requests.iter().filter_map(|q| q.first_action_ms).collect();
            let mut steps:Vec<u64> = r.steps.iter().filter_map(|s| Some(s.finished_ms?.saturating_sub(s.dispatched_ms))).collect();
            let percentile=|a:&mut Vec<u64>, p:usize| -> Option<u64> { a.sort_unstable(); if a.is_empty(){None}else{Some(a[(a.len()-1)*p/100])} };
            let ok=r.steps.iter().filter(|s| s.status=="done").count();
            let response_mean = (!responses.is_empty()).then(|| responses.iter().sum::<u64>()/responses.len() as u64);
            let step_mean = (!steps.is_empty()).then(|| steps.iter().sum::<u64>()/steps.len() as u64);
            let wait_sum = r.steps.iter().filter_map(|s|s.screen_wait_ms).sum::<u64>();
            v["index"]=json!(r.run_id); v["elapsed_ms"]=json!(r.total_ms.unwrap_or_else(|| r.elapsed(Instant::now())));
            v["metrics"]=json!({"requests":r.requests.len(),"steps":r.steps.len(),"done_steps":ok,"first_response_ms":r.requests.iter().filter_map(|q| q.first_action_ms.map(|ms| q.at_ms+ms)).min(),"response_p50_ms":percentile(&mut responses,50),"response_p90_ms":percentile(&mut responses,90),"step_p50_ms":percentile(&mut steps,50),"step_p90_ms":percentile(&mut steps,90),"response_mean_ms":response_mean,"step_mean_ms":step_mean,"screen_wait_total_ms":wait_sum}); v
        }).collect();
        let verified=self.runs.iter().filter(|r|r.verdict.is_some()).count();
        let passed=self.runs.iter().filter(|r|r.verdict==Some(true)).count();
        json!({"schema":1,"cases":CASES,"runs":runs,"error":self.error,"verified":verified,"passed":passed})
    }
}
pub fn case(id: usize) -> Option<&'static Case> { CASES.iter().find(|c| c.id==id) }
pub fn start(id: usize, task: u64, model: String, speed: &'static str) -> bool { let started=BOOK.lock().unwrap().start(id,task,model,speed); if started {ACTIVE.store(true,Ordering::Relaxed);} started }
pub fn rejected(error: &'static str) { BOOK.lock().unwrap().error=Some(error); }
pub fn snapshot() -> Value { BOOK.lock().unwrap().snapshot() }
pub fn active() -> bool { ACTIVE.load(Ordering::Relaxed) }
pub fn verdict(index: usize, pass: bool) { if let Some(r)=BOOK.lock().unwrap().runs.iter_mut().find(|r|r.run_id==index as u64 && r.status!="running") {r.verdict=Some(pass);} }
pub fn finish(task: u64, status: &'static str) { if !active(){return;} let mut b=BOOK.lock().unwrap(); b.finish(task,status); if b.active(task).is_none() && !b.runs.last().is_some_and(|r|r.status=="running") {ACTIVE.store(false,Ordering::Relaxed);} }
pub fn parallel(task:u64,mode:&'static str,elapsed:Duration) {if !active(){return;}if let Some(r)=BOOK.lock().unwrap().active(task){r.parallel=mode;r.parallel_choice_ms=Some(ms(elapsed));}}
pub fn intervention(task: u64) {if !active(){return;} if let Some(r)=BOOK.lock().unwrap().active(task){r.interventions=r.interventions.saturating_add(1);} }
pub fn request(task: u64, id:u64) { if !active(){return;} if let Some(r)=BOOK.lock().unwrap().active(task) { if r.requests.len()>=MAX_ROWS {r.truncated=true;return;} let at_ms=r.elapsed(Instant::now()); r.requests.push(Request{id,at_ms,first_action_ms:None,total_ms:None,status:"pending"}); } }
pub fn response(task:u64,id:u64,first:bool,end:Option<&'static str>) { if !active(){return;} if let Some(r)=BOOK.lock().unwrap().active(task) { let now=r.elapsed(Instant::now()); if let Some(q)=r.requests.iter_mut().find(|q|q.id==id) { let d=now.saturating_sub(q.at_ms); if first {q.first_action_ms.get_or_insert(d);} if let Some(status)=end {q.total_ms=Some(d);q.status=status;} } } }
pub fn dispatched(task:u64,id:usize,request:u64,action:String) { if !active(){return;} if let Some(r)=BOOK.lock().unwrap().active(task) { if r.steps.len()>=MAX_ROWS {r.truncated=true;return;} let dispatched_ms=r.elapsed(Instant::now()); r.steps.push(Step{id,request,action,dispatched_ms,start_ms:None,last_input_ms:None,finished_ms:None,screen_wait_ms:None,status:"pending"}); } }
pub fn step(task:u64,id:usize,started:Option<Instant>,acted:Instant,wait:Option<Duration>,status:&'static str) { if !active(){return;} if let Some(r)=BOOK.lock().unwrap().active(task) {let (start,last,now)=(started.map(|s|r.elapsed(s)),started.map(|s|r.elapsed(acted.max(s))),r.elapsed(Instant::now())); if let Some(s)=r.steps.iter_mut().find(|s|s.id==id) {s.start_ms=start;s.last_input_ms=last;s.finished_ms=Some(now);s.screen_wait_ms=wait.map(ms);s.status=status;} } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn run_does_not_claim_success_and_is_task_bound() {let mut b=Book::default();assert!(b.start(6,44,"fixture".into(),"fast"));assert!(!b.start(7,45,"other".into(),"fast"));assert!(b.active(45).is_none());b.finish(45,"claimed_done");assert!(b.active(44).is_some());b.finish(44,"claimed_done");let j=b.snapshot();assert_eq!(j["runs"][0]["status"],"claimed_done");assert!(j["runs"][0]["verdict"].is_null());assert!(j["runs"][0]["metrics"]["response_p90_ms"].is_null());assert!(b.start(7,45,"other".into(),"slow"));}
    #[test] fn limits_and_unknown_cases() {let mut b=Book::default();assert!(!b.start(99,1,"m".into(),"fast"));for i in 0..(MAX_HISTORY+2) {assert!(b.start(1,i as u64,"m".into(),"fast"));b.finish(i as u64,"stopped");}assert_eq!(b.runs.len(),MAX_HISTORY);assert_eq!(b.runs.first().unwrap().task,2);assert_eq!(b.runs.first().unwrap().run_id,3);}
}
