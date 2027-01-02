//! Small on-device command completion. Never asks the model, reads other programs,
//! or saves drafts. History keeps only identifiers of allowlisted command phrases
//! and a recent app category, not the text the user enters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Topic {
    #[default]
    General,
    Excel,
    Blender,
    KiCad,
    Word,
    PowerPoint,
    Browser,
    Files,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    Credentials,
    Quota,
    Busy,
    Network,
    Service,
    Timeout,
    Microphone,
    Unfit,
    Lost,
    Budget,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Idle,
    Running,
    WaitingUser,
    WaitingUnknown,
    Confirm,
    VoiceDisconnected,
    Stopped,
    Error(Failure),
}

#[derive(Clone, Copy)]
struct Phrase {
    topic: Topic,
    zh: &'static str,
    en: &'static str,
}

const PHRASES: &[Phrase] = &[
    Phrase { topic: Topic::General, zh: "继续刚才的任务，先检查当前状态", en: "Continue the previous task, checking its current state first" },
    Phrase { topic: Topic::General, zh: "重新检查刚才的操作结果", en: "Check the result of the previous action again" },
    Phrase { topic: Topic::General, zh: "暂停当前操作，让我确认一下", en: "Pause the current task so I can review it" },
    Phrase { topic: Topic::General, zh: "为什么刚才停下来了？先告诉我原因", en: "Why did the task stop? Tell me what happened first" },
    Phrase { topic: Topic::General, zh: "先检查屏幕上有没有错误提示", en: "Check the screen for an error message first" },
    Phrase { topic: Topic::General, zh: "告诉我接下来打算怎么做", en: "Tell me what you plan to do next" },
    Phrase { topic: Topic::General, zh: "然后检查一下结果", en: "Then check the result" },
    Phrase { topic: Topic::General, zh: "打开设置，看看当前配置", en: "Open settings and check the current configuration" },
    Phrase { topic: Topic::Excel, zh: "打开 Excel，新建一个空白工作簿", en: "Open Excel and create a blank workbook" },
    Phrase { topic: Topic::Excel, zh: "在 Excel 中检查公式和计算结果", en: "In Excel, check formulas and calculation results" },
    Phrase { topic: Topic::Excel, zh: "在 Excel 中整理表格格式", en: "In Excel, format the table" },
    Phrase { topic: Topic::Excel, zh: "在 Excel 中根据数据创建图表", en: "In Excel, create a chart from the data" },
    Phrase { topic: Topic::Excel, zh: "继续处理刚才的表格，先检查公式", en: "Continue working on the table, checking formulas first" },
    Phrase { topic: Topic::Blender, zh: "打开 Blender，先检查当前场景", en: "Open Blender and check the current scene first" },
    Phrase { topic: Topic::Blender, zh: "在 Blender 中检查模型尺寸和拓扑", en: "In Blender, check the model dimensions and topology" },
    Phrase { topic: Topic::Blender, zh: "在 Blender 中切换到正视图", en: "In Blender, switch to front view" },
    Phrase { topic: Topic::Blender, zh: "继续刚才的建模，先检查模型状态", en: "Continue modeling, checking the model state first" },
    Phrase { topic: Topic::KiCad, zh: "打开 KiCad，先检查当前工程", en: "Open KiCad and check the current project first" },
    Phrase { topic: Topic::KiCad, zh: "在 KiCad 中检查原理图和引脚连接", en: "In KiCad, check the schematic and pin connections" },
    Phrase { topic: Topic::KiCad, zh: "在 KiCad 中运行 ERC 检查", en: "In KiCad, run an ERC check" },
    Phrase { topic: Topic::KiCad, zh: "在 KiCad 中运行 DRC 检查", en: "In KiCad, run a DRC check" },
    Phrase { topic: Topic::KiCad, zh: "继续刚才的 PCB 设计，先检查布局布线", en: "Continue the PCB design, checking placement and routing first" },
    Phrase { topic: Topic::Word, zh: "打开 Word，新建一个空白文档", en: "Open Word and create a blank document" },
    Phrase { topic: Topic::Word, zh: "在 Word 中检查排版", en: "In Word, check the formatting" },
    Phrase { topic: Topic::Word, zh: "继续处理刚才的文档，先检查格式", en: "Continue working on the document, checking formatting first" },
    Phrase { topic: Topic::PowerPoint, zh: "打开 PowerPoint，检查幻灯片布局", en: "Open PowerPoint and check the slide layout" },
    Phrase { topic: Topic::PowerPoint, zh: "继续刚才的幻灯片，检查文字和对齐", en: "Continue working on the slides, checking text and alignment" },
    Phrase { topic: Topic::Browser, zh: "打开浏览器，先查看当前页面", en: "Open the browser and check the current page first" },
    Phrase { topic: Topic::Browser, zh: "继续刚才的网页操作，先确认页面状态", en: "Continue in the browser, checking the current page first" },
    Phrase { topic: Topic::Files, zh: "打开文件资源管理器，查看当前文件夹", en: "Open File Explorer and inspect the current folder" },
    Phrase { topic: Topic::Files, zh: "检查文件是否保存成功", en: "Check whether the file was saved successfully" },
];

impl Phrase {
    fn words(self, english: bool) -> &'static str {
        if english { self.en } else { self.zh }
    }
}

fn contains_any(haystack: &str, needles: &[&str]) -> bool {
    needles.iter().any(|word| haystack.contains(word))
}

// For the purposes of completion, do not retain or offer an addition to likely
// credentials or a long pasted payload. Never inspect a screen / another field.
fn private(text: &str) -> bool {
    if text.len() > 512 || text.contains(['\n', '\r', '\t']) { return true; }
    let low = text.to_ascii_lowercase();
    contains_any(&low, &["password", "passcode", "api key", "apikey", "api_key", "secret", "token", "cookie", "authorization:", "bearer ", "sk-", "ghp_", "sessionkey", "session key", "session_key", "密码", "口令", "密钥", "令牌", "验证码", "身份证", "银行卡"])
}

pub fn topic_of(text: &str) -> Topic {
    let low = text.to_ascii_lowercase();
    if contains_any(&low, &["excel", "wps表格", "电子表格", "工作簿", "公式", "表格", "workbook", "spreadsheet"]) { Topic::Excel }
    else if contains_any(&low, &["blender", "建模", "拓扑", "mesh", "modeling"]) { Topic::Blender }
    else if contains_any(&low, &["kicad", "pcb", "原理图", "布线", "schematic", " drc", " erc"]) { Topic::KiCad }
    else if contains_any(&low, &["powerpoint", "ppt", "幻灯片", "slides"]) { Topic::PowerPoint }
    else if contains_any(&low, &["word", "文档", "排版", "document"]) { Topic::Word }
    else if contains_any(&low, &["浏览器", "网页", "browser", "web page"]) { Topic::Browser }
    else if contains_any(&low, &["文件夹", "资源管理器", "file explorer", "folder"]) { Topic::Files }
    else { Topic::General }
}

/// Only an array of four indices into PHRASES and one app category; no path,
/// arbitrary command, draft, or private value can be recovered from this.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct History {
    pub topic: Topic,
    recent: [Option<usize>; 4],
}

fn suffix<'a>(draft: &str, phrase: &'a str) -> Option<&'a str> {
    if let Some(prefix) = phrase.get(..draft.len()) && prefix.eq_ignore_ascii_case(draft) {
        let remainder = &phrase[draft.len()..];
        if !remainder.is_empty() { return Some(remainder); }
    }
    // Chinese users commonly omit the space between the command and an
    // English application name. The rest of the phrase must still match.
    if draft.chars().any(|c| matches!(c as u32, 0x3400..=0x9FFF)) {
        let mut chars = phrase.char_indices().peekable();
        for d in draft.chars() {
            if d != ' ' && chars.peek().is_some_and(|(_, c)| *c == ' ') { chars.next(); }
            let (_, p) = chars.next()?;
            if !p.eq_ignore_ascii_case(&d) { return None; }
        }
        return chars.peek().map(|(at, _)| &phrase[*at..]);
    }
    None
}

impl History {
    /// Task titles only contribute a recognized category, never a phrase.
    pub fn observe_topic(&mut self, text: &str) {
        if !private(text) {
            let topic = topic_of(text);
            if topic != Topic::General { self.topic = topic; }
        }
    }
    pub fn record(&mut self, submitted: &str) {
        if private(submitted) { return; }
        self.observe_topic(submitted);
        let canonical = PHRASES.iter().enumerate().filter_map(|(n, p)| {
            [p.zh, p.en].into_iter().filter(|phrase| {
                submitted.get(..phrase.len()).is_some_and(|s| s.eq_ignore_ascii_case(phrase))
            }).map(|phrase| (n, phrase.len())).max_by_key(|p| p.1)
        }).max_by_key(|p| p.1);
        if let Some((n, _)) = canonical {
            let mut recent = [None; 4];
            recent[0] = Some(n);
            for (to, from) in recent[1..].iter_mut().zip(self.recent.into_iter().filter(|x| *x != Some(n))) { *to = from; }
            self.recent = recent;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Context {
    pub enabled: bool,
    pub english: bool,
    pub history: History,
    pub status: Status,
}

impl Default for Context {
    fn default() -> Self { Self { enabled: true, english: false, history: History::default(), status: Status::Idle } }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Prediction {
    /// Only new characters; never rewrites the draft and always requires Tab.
    pub append: Option<String>,
    pub note: String,
}

impl Failure {
    fn label(self, english: bool) -> &'static str {
        let (zh, en) = match self {
            Self::Credentials => ("账号认证失败，需检查设置", "authentication failed; check settings"),
            Self::Quota => ("用量或余额限制，需检查账户", "usage or balance limit; check the account"),
            Self::Busy => ("模型服务繁忙，可稍后重试", "model service is busy; try later"),
            Self::Network => ("网络未连接，需检查网络", "network is offline; check connectivity"),
            Self::Service => ("服务连接失败，需检查连接", "service connection failed; check connectivity"),
            Self::Timeout => ("模型响应超时，可检查服务", "model response timed out; check the service"),
            Self::Microphone => ("麦克风异常，需检查输入设备", "microphone problem; check the audio device"),
            Self::Unfit => ("服务不支持当前操作或地区，需检查配置", "service or region is unsupported; check settings"),
            Self::Lost => ("任务未完成，具体原因需检查", "task did not finish; its cause needs checking"),
            Self::Budget => ("已达到费用上限", "spending limit reached"),
        };
        if english { en } else { zh }
    }
}

impl Status {
    /// Only facts supplied by the agent/bar and the standard Trouble codes.
    /// A stop without an error is not presented as a diagnosed fault.
    fn note(self, english: bool) -> String {
        let words = match self {
            Self::Idle | Self::Running => return String::new(),
            Self::WaitingUser => ("观察到：正在等待你的操作。", "Observed: waiting for your input."),
            Self::WaitingUnknown => ("观察到：任务暂未继续，具体原因未提供。", "Observed: task is waiting; its reason is not reported."),
            Self::Confirm => ("观察到：仍需确认，请查看确认提示。", "Observed: confirmation is pending; review the confirmation prompt."),
            Self::VoiceDisconnected => ("观察到：语音连接中断，等待重连。", "Observed: voice connection interrupted; waiting to reconnect."),
            Self::Stopped => ("观察到：操作已停止；不知道你为什么停下。", "Observed: the task stopped; your reason is unknown."),
            Self::Error(error) => return format!("{}{}{}", if english { "Observed: " } else { "观察到：" }, error.label(english), if english { "." } else { "。" }),
        };
        if english { words.1 } else { words.0 }.into()
    }

    fn next(self, english: bool) -> Option<&'static str> {
        let (zh, en) = match self {
            Self::Confirm | Self::Idle | Self::Running => return None,
            Self::WaitingUser => ("告诉我现在需要我做什么", "Tell me what input you need from me"),
            Self::WaitingUnknown | Self::Stopped => ("为什么刚才停下来了？先告诉我原因", "Why did the task stop? Tell me what happened first"),
            Self::VoiceDisconnected => ("先说明语音连接状态", "Explain the voice connection status first"),
            Self::Error(error) => match error {
                Failure::Credentials => ("检查模型连接设置，不要显示密钥", "Check model connection settings without displaying credentials"),
                Failure::Quota | Failure::Budget => ("说明当前用量限制和可选操作", "Explain the current usage limit and options"),
                Failure::Busy | Failure::Timeout => ("先检查模型响应状态", "Check the model response status first"),
                Failure::Network | Failure::Service => ("先检查网络和模型服务连接", "Check the network and model service connection first"),
                Failure::Microphone => ("先检查麦克风输入状态", "Check the microphone input state first"),
                Failure::Unfit => ("先检查模型配置和支持能力", "Check model configuration and capabilities first"),
                Failure::Lost => ("检查当前状态，说明任务未完成的原因", "Check the current state and explain why the task did not finish"),
            },
        };
        Some(if english { en } else { zh })
    }
}

impl Context {
    pub fn predict(self, draft: &str, at_end: bool, composing: bool) -> Prediction {
        if !self.enabled || composing || !at_end || private(draft) { return Prediction::default(); }
        let mut note = self.status.note(self.english);
        if self.status == Status::Confirm { return Prediction { note, append: None }; }
        let topic = match topic_of(draft) { Topic::General => self.history.topic, topic => topic };
        let language = if draft.is_empty() { self.english } else { !draft.chars().any(|c| matches!(c as u32, 0x3400..=0x9FFF)) };
        let next = self.status.next(language);

        let mut append = next.and_then(|phrase| suffix(draft, phrase));
        if append.is_none() && !draft.is_empty() {
            // Prefer the exact canonical commands the user submitted in this
            // session, then templates for the app/task they are working on.
            append = self.history.recent.into_iter().flatten().filter_map(|n| {
                let phrase = PHRASES[n];
                suffix(draft, phrase.words(language))
            }).next();
            append = append.or_else(|| PHRASES.iter().copied().filter(|p| p.topic == topic && topic != Topic::General).find_map(|p| suffix(draft, p.words(language))));
            // Avoid aggressive guesses after a single general character.
            if draft.chars().count() >= 2 {
                append = append.or_else(|| PHRASES.iter().copied().find_map(|p| suffix(draft, p.words(language))));
            }
            if append.is_none() {
                append = if draft.ends_with("然后") || draft.ends_with("并") { Some("检查一下结果") }
                    else if draft.ends_with("然后 ") { Some("检查一下结果") }
                    else if draft.to_ascii_lowercase().ends_with(" and ") || draft.to_ascii_lowercase().ends_with(" then ") { Some("check the result") }
                    else { None };
            }
        }
        // The empty input can suggest a contextual follow-up; it does not
        // repeat a previous submission or offer a command without context.
        if append.is_none() && draft.is_empty() && topic != Topic::General && self.status != Status::Running {
            append = PHRASES.iter().copied().filter(|p| p.topic == topic).map(|p| p.words(language)).find(|s| s.starts_with("继续") || s.starts_with("Continue"));
        }
        let append = append.map(str::to_owned);
        if let Some(next) = &append {
            let suggested = format!("{}{next}", if self.english { "Tab or click to accept: " } else { "Tab 或点击采纳：" });
            note = if note.is_empty() { suggested } else { format!("{suggested}\n{note}") };
        }
        Prediction { append, note }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn completion_is_prefix_based_and_local() {
        let c = Context::default();
        assert_eq!(c.predict("打开 Excel", true, false).append.as_deref(), Some("，新建一个空白工作簿"));
        assert_eq!(c.predict("打开excel", true, false).append.as_deref(), Some("，新建一个空白工作簿"));
        assert_eq!(c.predict("Open blender", true, false).append.as_deref(), Some(" and check the current scene first"));
        assert_eq!(c.predict("做完这个然后", true, false).append.as_deref(), Some("检查一下结果"));
        assert!(c.predict("打开 Excel，新建一个空白工作簿", true, false).append.is_none());
        assert!(c.predict("", true, false).append.is_none());
    }
    #[test]
    fn earlier_safe_command_is_preferred_without_storing_arbitrary_values() {
        let mut history = History::default();
        history.record("在 KiCad 中运行 DRC 检查");
        let c = Context { history, ..Context::default() };
        assert_eq!(c.predict("在 KiCad 中运行 ", true, false).append.as_deref(), Some("DRC 检查"));
        assert!(c.predict("", true, false).append.unwrap().contains("PCB"));
        let before = history;
        history.record("打开 Excel 输入 API key abc");
        assert_eq!(before, history);
        history.record("在 Word 中排版 我的私有文件");
        assert_eq!(history.topic, Topic::Word);
        assert_eq!(history.recent, before.recent);
    }
    #[test]
    fn errors_are_observed_not_guessed_and_never_approve() {
        let mut c = Context { status: Status::Error(Failure::Timeout), ..Context::default() };
        let p = c.predict("", true, false);
        assert!(p.note.contains("观察到：模型响应超时"));
        assert_eq!(p.append.as_deref(), Some("先检查模型响应状态"));
        c.status = Status::Stopped;
        assert!(c.predict("", true, false).note.contains("不知道"));
        c.status = Status::Confirm;
        let p = c.predict("继续", true, false);
        assert!(p.append.is_none() && p.note.contains("仍需确认"));
    }
    #[test]
    fn edits_composition_credentials_and_opt_out_suppress_suggestions() {
        let mut c = Context::default();
        assert_eq!(c.predict("打开 Excel", false, false), Prediction::default());
        assert_eq!(c.predict("打开 Excel", true, true), Prediction::default());
        assert_eq!(c.predict("给你我的密钥 sk-123", true, false), Prediction::default());
        c.enabled = false;
        assert_eq!(c.predict("打开 Excel", true, false), Prediction::default());
    }
}
