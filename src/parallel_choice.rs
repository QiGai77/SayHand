//! Task-scoped parallel preparation policy. No worker can own desktop input;
//! even when enabled, the existing one-executor queue is the sole input owner.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Default,
    Serial,
    Parallel,
    Cooperative,
}

impl Mode {
    pub fn requests(self, configured: usize) -> usize {
        match self { Self::Default=>configured, Self::Serial|Self::Cooperative=>1, Self::Parallel=>configured.clamp(2,4) }
    }
    pub fn checks(self) -> usize {
        if matches!(self,Self::Serial|Self::Cooperative) {1} else {crate::work_lanes::MAX_WORKERS}
    }
    pub fn name(self) -> &'static str {
        match self {Self::Default=>"default",Self::Serial=>"serial",Self::Parallel=>"parallel",Self::Cooperative=>"cooperative"}
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Offer { No, Serial, Ask }

pub fn wants_cooperation(words:&str)->bool {
    let s=words.to_lowercase();
    ["三智能体","三个智能体","三角色","three agents","three-role"].iter().any(|w|s.contains(w))
}

/// A mode answer is not a change to the underlying task instruction.
pub fn choice_reply(words: &str) -> bool {
    let s=words.trim().trim_matches(['。','！','!','.','，',',']).to_lowercase();
    crate::phrases::is_confirm(&s) || ["不要","不用","不","取消","串行","顺序执行","继续串行","不要并行","no","serial","no parallel"].contains(&s.as_str())
}

/// A conservative local heuristic; it needs no second inference and doesn't
/// inspect unrelated programs. Ask once, only before a complete new task.
pub fn offer(words: &str) -> Offer {
    let s=words.to_lowercase();
    if ["不要并行","不并行","禁用并行","串行操作","顺序执行","no parallel","serial only"].iter().any(|k|s.contains(k)) {return Offer::Serial;}
    let independent=["同时","并行","分别","多个窗口","多任务","parallel","simultaneously","separate windows","independent tasks"].iter().any(|k|s.contains(k));
    let actions=["新建","创建","设计","绘制","生成","计算","统计","制作","整理","分析","保存","检查","排版","模型","公式","布局","透视","create","design","calculate","build","generate","plot","format","save","verify","sheet"].iter().filter(|k|s.contains(**k)).count();
    let long=words.chars().count()>=65 && actions>=3;
    if wants_cooperation(words) || (independent && actions>=1) || long {Offer::Ask} else {Offer::No}
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn parallel_choice_classifies_compound_tasks_without_extra_request() {
        assert_eq!(offer("打开计算器"),Offer::No);
        assert_eq!(offer("同时生成两个Excel工作表并保存"),Offer::Ask);
        assert_eq!(offer("新建Excel三相交流电压分析工作簿，生成72组数据，计算三组线电压与有效值，绘制两张图表，统一排版并保存到新的文件夹。还要检查每组数据与公式。"),Offer::Ask);
        assert_eq!(offer("分别创建两个文件，不要并行"),Offer::Serial);
        assert_eq!(Mode::Parallel.requests(1),2);
        assert_eq!(Mode::Parallel.requests(20),4);
        assert_eq!(Mode::Serial.checks(),1);
        assert_eq!(Mode::Parallel.checks(),4);
        assert_eq!(Mode::Cooperative.requests(4),1);
        assert_eq!(Mode::Cooperative.checks(),1);
        assert_eq!(offer("使用三个智能体完成任务"),Offer::Ask);
    }
}
