//! Opt-in, real desktop benchmark. It measures the normal agent path, not a
//! second executor. Only names, durations, counters and a manual verdict are kept.
//! A suite is an opt-in queue of the same built-in cases. Completion is a model
//! claim, never a measured correctness result; the next case starts only when
//! the agent has fully settled.
use serde::Serialize;
use serde_json::{Value, json};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use std::path::PathBuf;
#[path="operation_benchmark/verify.rs"]
mod verify;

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
const CASE_SETTLE: Duration = Duration::from_millis(400);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope { All, Excel, Standard }
impl Scope {
    pub fn from_name(name: &str) -> Option<Self> {
        match name { "all" => Some(Self::All), "excel" => Some(Self::Excel), "standard" => Some(Self::Standard), _ => None }
    }
    fn name(self) -> &'static str { match self { Self::All => "all", Self::Excel => "excel", Self::Standard => "standard" } }
    fn order(self) -> Vec<usize> {
        let mut cases: Vec<_> = CASES.iter().filter(|c| match self {Self::All=>true,Self::Excel=>c.app=="Excel",Self::Standard=>matches!(c.id,1..=3)}).collect();
        cases.sort_by_key(|c| (c.level, c.id));
        cases.iter().map(|c| c.id).collect()
    }
}
fn case_limit(id: usize) -> Duration {
    // The harder cases need time to genuinely build their artifact. These
    // are wall-clock ceilings, not target performance or success criteria.
    Duration::from_secs(match case(id).map(|c| c.level) {
        Some(1) => 120, Some(2) => 180, Some(3) => 300, Some(4) => 600, _ => 900,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SuitePoll { Idle, Start(usize), Completed, Stop(&'static str) }

struct Suite {
    id: u64,
    scope: Scope,
    root: PathBuf,
    order: Vec<usize>,
    run_ids: Vec<u64>,
    start: Instant,
    ready_after: Instant,
    total_ms: Option<u64>,
    status: &'static str,
    reason: Option<&'static str>,
}
impl Suite {
    fn new(id: u64, scope: Scope, root: PathBuf) -> Self {
        let now=Instant::now();
        Self { id, scope, root, order: scope.order(), run_ids: vec![], start: now, ready_after:now+CASE_SETTLE, total_ms: None, status: "running", reason: None }
    }
    fn finish(&mut self, status: &'static str, reason: Option<&'static str>) {
        if self.status != "running" { return; }
        self.status = status;
        self.reason = reason;
        self.total_ms = Some(ms(self.start.elapsed()));
    }
}

fn ms(d: Duration) -> u64 { d.as_millis().min(u64::MAX as u128) as u64 }

#[derive(Serialize)]
struct Request { id: u64, at_ms: u64, first_action_ms: Option<u64>, total_ms: Option<u64>, status: &'static str }
#[derive(Serialize)]
struct Step { id: usize, request: u64, action: String, dispatched_ms: u64, start_ms: Option<u64>, last_input_ms: Option<u64>, finished_ms: Option<u64>, screen_wait_ms: Option<u64>, status: &'static str }
#[derive(Default,Serialize)]
struct AdvisorMetrics { launched:u32, returned:u32, accepted:u32, used:u32, response_total_ms:u64, response_max_ms:u64 }
impl AdvisorMetrics {
    fn launch(&mut self){self.launched=self.launched.saturating_add(1);}
    fn returned(&mut self,elapsed:Duration,accepted:bool){
        let duration=ms(elapsed);
        self.returned=self.returned.saturating_add(1);
        self.accepted=self.accepted.saturating_add(u32::from(accepted));
        self.response_total_ms=self.response_total_ms.saturating_add(duration);
        self.response_max_ms=self.response_max_ms.max(duration);
    }
    fn used(&mut self){self.used=self.used.saturating_add(1);}
}
#[derive(Serialize)]
struct Run { run_id: u64, case: usize, model: String, speed: &'static str, parallel: &'static str, parallel_choice_ms: Option<u64>, suite_id: Option<u64>, artifact_dir: Option<PathBuf>, assessment: Option<verify::Assessment>, #[serde(skip)] claimed: Option<Instant>, #[serde(skip)] task: u64, #[serde(skip)] start: Instant, total_ms: Option<u64>, status: &'static str, verdict: Option<bool>, interventions: u32, advisors: [AdvisorMetrics;2], requests: Vec<Request>, steps: Vec<Step>, truncated: bool }
impl Run {
    fn new(run_id: u64, case: usize, task: u64, model: String, speed: &'static str) -> Self { Self { run_id, case, model, speed, parallel:"default", parallel_choice_ms:None, suite_id:None, artifact_dir:None, assessment:None, claimed:None, task, start: Instant::now(), total_ms: None, status:"running", verdict:None, interventions:0, advisors:Default::default(), requests:vec![], steps:vec![], truncated:false } }
    fn elapsed(&self, t: Instant) -> u64 { ms(t.saturating_duration_since(self.start)) }
}
#[derive(Default)]
struct Book { next: u64, runs: Vec<Run>, error: Option<&'static str>, next_suite: u64, suite: Option<Suite> }
static ACTIVE: AtomicBool = AtomicBool::new(false);
static SUITE_ACTIVE: AtomicBool = AtomicBool::new(false);
static BOOK: Mutex<Book> = Mutex::new(Book { next: 0, runs: vec![], error:None, next_suite:0, suite:None });
impl Book {
    fn active(&mut self, task: u64) -> Option<&mut Run> { self.runs.last_mut().filter(|r| r.task == task && r.status == "running") }
    fn is_running(&self) -> bool { self.runs.last().is_some_and(|r| r.status == "running") }
    fn suite_active(&self) -> bool { self.suite.as_ref().is_some_and(|s| s.status == "running") }
    fn start_suite(&mut self, scope: Scope) -> bool {
        if self.is_running() || self.suite_active() { return false; }
        self.next_suite = self.next_suite.saturating_add(1);
        let Ok(root)=verify::new_suite_dir(self.next_suite) else { self.error=Some("artifact_dir"); return false; };
        self.error = None;
        self.suite = Some(Suite::new(self.next_suite, scope, root));
        true
    }
    fn start(&mut self, case: usize, task: u64, model: String, speed: &'static str) -> bool {
        self.start_case(case, task, model, speed, false)
    }
    fn start_case(&mut self, case: usize, task: u64, model: String, speed: &'static str, suite: bool) -> bool {
        if self.is_running() || self.suite_active() != suite || !CASES.iter().any(|c| c.id == case) { return false; }
        if suite && self.suite.as_ref().and_then(|s| s.order.get(s.run_ids.len())) != Some(&case) { return false; }
        let artifact_dir=if suite {
            let Some(s)=self.suite.as_ref() else { return false; };
            let Ok(dir)=verify::case_dir(&s.root,case) else { self.error=Some("artifact_dir"); return false; };
            Some(dir)
        } else { None };
        self.error = None;
        if self.runs.len() == MAX_HISTORY { self.runs.remove(0); }
        self.next = self.next.saturating_add(1);
        let mut run = Run::new(self.next, case, task, model, speed);
        if suite {
            let s = self.suite.as_mut().expect("active suite");
            run.suite_id = Some(s.id);
            run.artifact_dir = artifact_dir;
            run.parallel = "serial";
            s.run_ids.push(run.run_id);
        }
        self.runs.push(run);
        true
    }
    fn finish_run(r: &mut Run, status: &'static str) {
        r.total_ms = Some(r.elapsed(Instant::now()));
        r.status = status;
    }
    fn finish(&mut self, task: u64, status: &'static str) {
        let Some(r) = self.active(task) else { return; };
        if r.suite_id.is_some() && status == "claimed_done" {
            // The final model event or screen step may not have settled yet.
            r.claimed.get_or_insert_with(Instant::now);
            return;
        }
        let suite_case = r.suite_id.is_some();
        Self::finish_run(r, status);
        if suite_case {
            self.cancel_suite(status);
        }
    }
    fn cancel_suite(&mut self, reason: &'static str) -> bool {
        let Some(s) = self.suite.as_mut().filter(|s| s.status == "running") else { return false; };
        if let Some(r) = self.runs.last_mut().filter(|r| r.suite_id == Some(s.id) && r.status == "running") {
            Self::finish_run(r, reason);
        }
        s.finish("stopped", Some(reason));
        true
    }
    fn poll_suite(&mut self, task: u64, idle: bool, now: Instant) -> SuitePoll {
        if !self.suite_active() { return SuitePoll::Idle; }
        let mut stop = None;
        let mut settled=false;
        if self.is_running() {
            if let Some(r) = self.active(task) {
                if r.truncated { stop = Some("limit_reached"); }
                else if now.saturating_duration_since(r.start) >= case_limit(r.case) { stop = Some("timeout"); }
                else if idle && r.claimed.is_some_and(|t| now.saturating_duration_since(t) >= CASE_SETTLE) {
                    // All built-in cases require actual desktop operations. A
                    // text-only claim is insufficient even to advance the queue.
                    if !r.steps.iter().any(|s| s.status == "done") { stop = Some("no_actions"); }
                    else {
                        Self::finish_run(r, "claimed_done");
                        if let Some(dir)=r.artifact_dir.as_ref() {
                            r.assessment=Some(verify::assess(r.case,dir));
                        }
                        settled=true;
                    }
                }
            } else { stop = Some("interrupted"); }
        }
        if let Some(reason) = stop {
            self.cancel_suite(reason);
            return SuitePoll::Stop(reason);
        }
        if self.is_running() {return SuitePoll::Idle;}
        let s = self.suite.as_mut().expect("active suite");
        if s.run_ids.len()==s.order.len() {s.finish("completed",None);return SuitePoll::Completed;}
        // Always yield back to the event loop after verification. A queued
        // Stop or human input must be delivered before the next model request.
        if settled {s.ready_after=now+CASE_SETTLE;return SuitePoll::Idle;}
        if now<s.ready_after{return SuitePoll::Idle;}
        if !idle {
            if now.saturating_duration_since(s.ready_after)>Duration::from_secs(5){
                self.cancel_suite("interrupted");return SuitePoll::Stop("interrupted");
            }
            return SuitePoll::Idle;
        }
        SuitePoll::Start(s.order[s.run_ids.len()])
    }
    fn suite_snapshot(&self) -> Option<Value> {
        let s = self.suite.as_ref()?;
        let entries: Vec<Value> = s.order.iter().enumerate().map(|(i, id)| {
            let r = s.run_ids.get(i).and_then(|rid| self.runs.iter().find(|r| r.run_id == *rid));
            json!({"case":id, "run_id":s.run_ids.get(i), "status":r.map(|r| r.status).unwrap_or(if s.run_ids.get(i).is_some() { "record_evicted" } else if s.status=="running" { "pending" } else { "not_run" }), "verdict":r.and_then(|r| r.verdict), "assessment":r.and_then(|r|r.assessment.as_ref()), "total_ms":r.and_then(|r| r.total_ms), "limit_ms":ms(case_limit(*id))})
        }).collect();
        let completed = entries.iter().filter(|e| e["status"] == "claimed_done").count();
        let verified = entries.iter().filter(|e| !e["verdict"].is_null()).count();
        let passed = entries.iter().filter(|e| e["verdict"] == true).count();
        let current = entries.iter().find(|e| e["status"] == "running").map(|e| &e["case"]);
        let assessments:Vec<_>=s.run_ids.iter().filter_map(|rid|self.runs.iter().find(|r|r.run_id==*rid)?.assessment.as_ref()).collect();
        let auto_pass=assessments.iter().filter(|a|a.status=="pass").count();
        let auto_fail=assessments.iter().filter(|a|a.status=="fail").count();
        let auto_pending=assessments.iter().filter(|a|a.status=="needs_validation").count();
        let passed_points:usize=assessments.iter().map(|a|a.passed).sum();
        let failed_points:usize=assessments.iter().map(|a|a.failed).sum();
        let assessed_points:usize=assessments.iter().map(|a|a.total).sum();
        let planned_points:usize=s.order.iter().map(|id|verify::criteria_count(*id)).sum();
        let unverified_points=planned_points.saturating_sub(passed_points+failed_points);
        Some(json!({"id":s.id,"scope":s.scope.name(),"artifact_dir":s.root,"status":s.status,"reason":s.reason,"elapsed_ms":s.total_ms.unwrap_or_else(|| ms(s.start.elapsed())),"total":s.order.len(),"completed":completed,"verified":verified,"passed":passed,"current_case":current,"auto_pass":auto_pass,"auto_fail":auto_fail,"auto_pending":auto_pending,"score":{"passed":passed_points,"failed":failed_points,"unverified":unverified_points,"total":planned_points,"assessed":assessed_points,"not_run":planned_points.saturating_sub(assessed_points)},"entries":entries}))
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
            v["advisor_metrics"]=json!({"planner":&r.advisors[0],"reviewer":&r.advisors[1]});
            v["metrics"]=json!({"requests":r.requests.len(),"steps":r.steps.len(),"done_steps":ok,"first_response_ms":r.requests.iter().filter_map(|q| q.first_action_ms.map(|ms| q.at_ms+ms)).min(),"response_p50_ms":percentile(&mut responses,50),"response_p90_ms":percentile(&mut responses,90),"step_p50_ms":percentile(&mut steps,50),"step_p90_ms":percentile(&mut steps,90),"response_mean_ms":response_mean,"step_mean_ms":step_mean,"screen_wait_total_ms":wait_sum}); v
        }).collect();
        let verified=self.runs.iter().filter(|r|r.verdict.is_some()).count();
        let passed=self.runs.iter().filter(|r|r.verdict==Some(true)).count();
        json!({"schema":2,"cases":CASES,"runs":runs,"suite":self.suite_snapshot(),"error":self.error,"verified":verified,"passed":passed})
    }
}
pub fn case(id: usize) -> Option<&'static Case> { CASES.iter().find(|c| c.id==id) }
fn sync_active(b: &Book) {
    ACTIVE.store(b.is_running(), Ordering::Relaxed);
    SUITE_ACTIVE.store(b.suite_active(), Ordering::Relaxed);
}
pub fn start(id: usize, task: u64, model: String, speed: &'static str) -> bool {
    let mut b=BOOK.lock().unwrap();
    let started=b.start(id,task,model,speed);
    sync_active(&b);
    started
}
pub fn start_suite(scope: Scope) -> bool {
    let mut b=BOOK.lock().unwrap();
    let started=b.start_suite(scope);
    sync_active(&b);
    started
}
pub fn start_suite_case(id: usize, task: u64, model: String, speed: &'static str) -> bool {
    let mut b=BOOK.lock().unwrap();
    let started=b.start_case(id,task,model,speed,true);
    sync_active(&b);
    started
}
pub fn suite_active() -> bool { SUITE_ACTIVE.load(Ordering::Relaxed) }
pub fn suite_instructions(task:u64)->Option<String>{
    if !suite_active() {return None;}
    let mut b=BOOK.lock().unwrap();
    let r=b.active(task)?;
    Some(verify::instructions(r.case,r.artifact_dir.as_ref()?))
}
pub fn suite_run(task: u64) -> bool {
    if !suite_active() { return false; }
    BOOK.lock().unwrap().active(task).is_some_and(|r| r.suite_id.is_some())
}
pub fn cancel_suite(reason: &'static str) -> bool {
    if !suite_active() { return false; }
    let mut b=BOOK.lock().unwrap();
    let canceled=b.cancel_suite(reason);
    sync_active(&b);
    canceled
}
pub fn poll_suite(task:u64,idle:bool,now:Instant) -> SuitePoll {
    if !suite_active() { return SuitePoll::Idle; }
    let mut b=BOOK.lock().unwrap();
    let next=b.poll_suite(task,idle,now);
    sync_active(&b);
    next
}
pub fn rejected(error: &'static str) { BOOK.lock().unwrap().error=Some(error); }
pub fn snapshot() -> Value { BOOK.lock().unwrap().snapshot() }
pub fn active() -> bool { ACTIVE.load(Ordering::Relaxed) }
pub fn verdict(index: usize, pass: bool) { if let Some(r)=BOOK.lock().unwrap().runs.iter_mut().find(|r|r.run_id==index as u64 && r.status!="running") {r.verdict=Some(pass);} }
pub fn finish(task: u64, status: &'static str) {
    if !active(){return;}
    let mut b=BOOK.lock().unwrap(); b.finish(task,status); sync_active(&b);
}
fn advisor_with(task:u64,role:&str,visit:impl FnOnce(&mut AdvisorMetrics)) {
    if !active(){return;}
    let idx=match role {"planner"=>0,"reviewer"=>1,_=>return};
    if let Some(r)=BOOK.lock().unwrap().active(task){visit(&mut r.advisors[idx]);}
}
pub fn advisor_started(task:u64,role:&str){advisor_with(task,role,AdvisorMetrics::launch);}
pub fn advisor_returned(task:u64,role:&str,elapsed:Duration,accepted:bool){advisor_with(task,role,|m|m.returned(elapsed,accepted));}
pub fn advisor_used(task:u64,role:&str){advisor_with(task,role,AdvisorMetrics::used);}
pub fn parallel(task:u64,mode:&'static str,elapsed:Duration) {if !active(){return;}if let Some(r)=BOOK.lock().unwrap().active(task){r.parallel=mode;r.parallel_choice_ms=Some(ms(elapsed));}}
pub fn intervention(task: u64) {if !active(){return;} if let Some(r)=BOOK.lock().unwrap().active(task){r.interventions=r.interventions.saturating_add(1);} }
pub fn request(task: u64, id:u64) { if !active(){return;} if let Some(r)=BOOK.lock().unwrap().active(task) { if r.requests.len()>=MAX_ROWS {r.truncated=true;return;} let at_ms=r.elapsed(Instant::now()); r.requests.push(Request{id,at_ms,first_action_ms:None,total_ms:None,status:"pending"}); } }
pub fn response(task:u64,id:u64,first:bool,end:Option<&'static str>) { if !active(){return;} if let Some(r)=BOOK.lock().unwrap().active(task) { let now=r.elapsed(Instant::now()); if let Some(q)=r.requests.iter_mut().find(|q|q.id==id) { let d=now.saturating_sub(q.at_ms); if first {q.first_action_ms.get_or_insert(d);} if let Some(status)=end {q.total_ms=Some(d);q.status=status;} } } }
pub fn dispatched(task:u64,id:usize,request:u64,action:String) { if !active(){return;} if let Some(r)=BOOK.lock().unwrap().active(task) { if r.steps.len()>=MAX_ROWS {r.truncated=true;return;} let dispatched_ms=r.elapsed(Instant::now()); r.steps.push(Step{id,request,action,dispatched_ms,start_ms:None,last_input_ms:None,finished_ms:None,screen_wait_ms:None,status:"pending"}); } }
pub fn step(task:u64,id:usize,started:Option<Instant>,acted:Instant,wait:Option<Duration>,status:&'static str) { if !active(){return;} if let Some(r)=BOOK.lock().unwrap().active(task) {let (start,last,now)=(started.map(|s|r.elapsed(s)),started.map(|s|r.elapsed(acted.max(s))),r.elapsed(Instant::now())); if let Some(s)=r.steps.iter_mut().find(|s|s.id==id) {s.start_ms=start;s.last_input_ms=last;s.finished_ms=Some(now);s.screen_wait_ms=wait.map(ms);s.status=status;} } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn advisor_metrics_are_separate_from_execution_and_verdict(){
        let mut b=Book::default();assert!(b.start(3,77,"fixture".into(),"fast"));
        let r=b.active(77).unwrap();
        r.advisors[0].launch();r.advisors[0].returned(Duration::from_millis(300),true);r.advisors[0].used();
        r.advisors[1].launch();r.advisors[1].returned(Duration::from_millis(550),false);
        let j=b.snapshot();
        let r=&j["runs"][0];
        assert_eq!(r["advisor_metrics"]["planner"]["used"],1);
        assert_eq!(r["advisor_metrics"]["reviewer"]["accepted"],0);
        assert_eq!(r["advisor_metrics"]["reviewer"]["response_total_ms"],550);
        assert_eq!(r["metrics"]["requests"],0);
        assert!(r["verdict"].is_null());
    }

    #[test] fn run_does_not_claim_success_and_is_task_bound() {let mut b=Book::default();assert!(b.start(6,44,"fixture".into(),"fast"));assert!(!b.start(7,45,"other".into(),"fast"));assert!(b.active(45).is_none());b.finish(45,"claimed_done");assert!(b.active(44).is_some());b.finish(44,"claimed_done");let j=b.snapshot();assert_eq!(j["runs"][0]["status"],"claimed_done");assert!(j["runs"][0]["verdict"].is_null());assert!(j["runs"][0]["metrics"]["response_p90_ms"].is_null());assert!(b.start(7,45,"other".into(),"slow"));}
    #[test] fn limits_and_unknown_cases() {let mut b=Book::default();assert!(!b.start(99,1,"m".into(),"fast"));for i in 0..(MAX_HISTORY+2) {assert!(b.start(1,i as u64,"m".into(),"fast"));b.finish(i as u64,"stopped");}assert_eq!(b.runs.len(),MAX_HISTORY);assert_eq!(b.runs.first().unwrap().task,2);assert_eq!(b.runs.first().unwrap().run_id,3);}
    fn add_done_step(r:&mut Run) {
        r.steps.push(Step{id:1,request:1,action:"click".into(),dispatched_ms:0,start_ms:Some(0),last_input_ms:Some(1),finished_ms:Some(1),screen_wait_ms:Some(0),status:"done"});
    }
    #[test] fn standard_queue_orders_cases_waits_for_end_and_scores_actual_artifact() {
        assert_eq!(Scope::Standard.order(),vec![1,2,3]);
        assert_eq!(Scope::Excel.order(),vec![3,4,11,12,13,14,15]);
        assert_eq!(Scope::All.order().len(),15);
        let mut b=Book::default();
        assert!(b.start_suite(Scope::Standard));
        let root=b.suite.as_ref().unwrap().root.clone();
        assert!(!b.start_suite(Scope::All));
        assert_eq!(b.poll_suite(40,true,Instant::now()+CASE_SETTLE),SuitePoll::Start(1));
        assert!(!b.start_case(2,41,"m".into(),"fast",true));
        assert!(b.start_case(1,41,"m".into(),"fast",true));
        assert!(!b.start(2,42,"m".into(),"fast"));
        let r=b.active(41).unwrap();add_done_step(r);
        std::fs::write(r.artifact_dir.as_ref().unwrap().join("square.txt"),(1..=20).map(|i|format!("{i},{}\n",i*i)).collect::<String>()).unwrap();
        b.finish(41,"claimed_done");
        assert_eq!(b.poll_suite(41,false,Instant::now()+CASE_SETTLE),SuitePoll::Idle);
        let ready=Instant::now()+CASE_SETTLE;
        assert_eq!(b.poll_suite(41,true,ready),SuitePoll::Idle);
        assert_eq!(b.poll_suite(41,true,ready+CASE_SETTLE),SuitePoll::Start(2));
        let report=b.snapshot();assert_eq!(report["runs"][0]["assessment"]["status"],"pass");
        assert!(report["runs"][0]["verdict"].is_null(),"automatic scoring is separate from manual verdict");
        assert_eq!(report["suite"]["score"]["passed"],3);
        assert_eq!(report["suite"]["score"]["total"],11);
        assert_eq!(report["suite"]["score"]["unverified"],8);
        assert!(b.start_case(2,42,"m".into(),"fast",true));add_done_step(b.active(42).unwrap());
        b.finish(42,"claimed_done");
        let ready=Instant::now()+CASE_SETTLE;
        assert_eq!(b.poll_suite(42,true,ready),SuitePoll::Idle);
        assert_eq!(b.poll_suite(42,true,ready+CASE_SETTLE),SuitePoll::Start(3));
        assert_eq!(b.snapshot()["runs"][1]["assessment"]["status"],"fail","claimed done without an output file is not a pass");
        assert!(b.start_case(3,43,"m".into(),"fast",true));add_done_step(b.active(43).unwrap());
        b.finish(43,"claimed_done");
        assert_eq!(b.poll_suite(43,true,Instant::now()+CASE_SETTLE),SuitePoll::Completed);
        let report=b.snapshot();assert_eq!(report["suite"]["completed"],3);assert_eq!(report["suite"]["auto_fail"],2);
        assert_eq!(report["suite"]["status"],"completed");assert_eq!(report["suite"]["auto_pass"],1);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test] fn suite_stops_on_cancel_timeout_no_actions_and_wrong_task() {
        for reason in ["approval_required","interrupted","timeout","no_actions","wrong_task"] {
            let mut b=Book::default();assert!(b.start_suite(Scope::Standard));
            let root=b.suite.as_ref().unwrap().root.clone();assert!(b.start_case(1,41,"m".into(),"fast",true));
            match reason {
                "approval_required"|"interrupted"=>assert!(b.cancel_suite(reason)),
                "timeout"=>assert_eq!(b.poll_suite(41,false,Instant::now()+Duration::from_secs(121)),SuitePoll::Stop("timeout")),
                "no_actions"=>{b.finish(41,"claimed_done");assert_eq!(b.poll_suite(41,true,Instant::now()+CASE_SETTLE),SuitePoll::Stop("no_actions"));},
                _=>assert_eq!(b.poll_suite(99,true,Instant::now()),SuitePoll::Stop("interrupted")),
            }
            assert_eq!(b.poll_suite(41,true,Instant::now()+Duration::from_secs(600)),SuitePoll::Idle);
            let j=b.snapshot();assert_eq!(j["suite"]["status"],"stopped");assert_eq!(j["suite"]["entries"][1]["status"],"not_run");assert!(j["runs"][0]["verdict"].is_null());
            std::fs::remove_dir_all(root).unwrap();
        }
    }

}
