//! User-managed local operation guidance, separate from recorded workflows.
//! Skill text is advisory, not executable instructions or authorization.
use crate::operation_profiles::Selection;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::Mutex,
};
const BLENDER: &str = include_str!("../defaults/operation-profiles/blender.md");
const MAX_ITEMS: usize = 32;
const MAX_TEXT: usize = 6000;
const MAX_BYTES: u64 = 768 * 1024;
const MAX_PROMPT: usize = 24000;
static WRITE: Mutex<()> = Mutex::new(());
const FILE: &str = "operation-skills-v1.json";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct Skill {
    id: String,
    name: String,
    scope: String,
    text: String,
    enabled: bool,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Book {
    next: u64,
    disabled: Vec<String>,
    custom: Vec<Skill>,
}
#[derive(Clone, Debug)]
pub struct Store(PathBuf);
#[derive(Clone, Copy)]
struct Builtin {
    id: &'static str,
    name: &'static str,
    scope: &'static str,
    text: &'static str,
}
const BUILTINS: &[Builtin] = &[Builtin {
    id: "blender",
    name: "Blender 建模指南",
    scope: "blender",
    text: BLENDER,
}];
fn builtin(id: &str) -> Option<&'static Builtin> {
    BUILTINS.iter().find(|b| b.id == id)
}
fn safe_name(s: &str, max: usize) -> Result<String> {
    let s = s.trim();
    if s.is_empty() || s.chars().count() > max || s.chars().any(char::is_control) {
        bail!("名称或适用范围为空、过长或含控制字符");
    }
    Ok(s.into())
}
fn name_key(s: &str) -> String {
    s.trim().to_lowercase()
}
fn scope(s: &str) -> Result<String> {
    let s = safe_name(s, 48)?.to_lowercase();
    if s.contains(['\\', '/', ':', '@', '\n']) {
        bail!("适用范围填写应用名或关键词，不是路径");
    }
    Ok(if ["通用", "全部", "all", "global"].contains(&s.as_str()) {
        String::from("all")
    } else {
        s
    })
}
fn content(s: &str) -> Result<String> {
    let s = s.trim();
    if s.is_empty()
        || s.chars().count() > MAX_TEXT
        || s.chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        bail!("技能内容不能为空或超过6000字");
    }
    Ok(s.replace("\r\n", "\n"))
}
fn word(text: &str, term: &str) -> bool {
    if term.is_ascii() && !term.contains(' ') {
        text.split(|c: char| !c.is_ascii_alphanumeric())
            .any(|p| p == term)
    } else {
        text.contains(term)
    }
}
fn alias(app: &str) -> &str {
    match app {
        "powerpnt" => "powerpoint",
        "et" => "excel",
        "wps" | "winword" => "word",
        "wpp" => "powerpoint",
        other => other,
    }
}
fn matched(scope: &str, selection: Option<Selection>, app: Option<&str>, heard: &str) -> bool {
    if selection.is_none() {
        return false;
    }
    if scope == "all" {
        return true;
    }
    let profile = selection
        .map(|p| p.label().to_ascii_lowercase())
        .unwrap_or_default();
    // Only the local classifier verifies specialist focus; text match is a planning hint.
    let app = app.map(alias).unwrap_or_default();
    if profile == scope || scope == "kicad" && profile.starts_with("kicad") || app == scope {
        return true;
    }
    word(&heard.to_lowercase(), scope)
}
impl Book {
    fn validate(&self) -> Result<()> {
        if self.custom.len() > MAX_ITEMS || self.disabled.iter().any(|id| builtin(id).is_none()) {
            bail!("技能文件包含无效项目");
        }
        let mut ids = std::collections::BTreeSet::new();
        let mut names = std::collections::BTreeSet::new();
        for s in &self.custom {
            if !s.id.starts_with("custom-")
                || s.id[7..]
                    .parse::<u64>()
                    .ok()
                    .is_none_or(|i| i == 0 || i > self.next)
                || !ids.insert(&s.id)
                || !names.insert(name_key(&s.name))
                || safe_name(&s.name, 48).is_err()
                || scope(&s.scope).is_err()
                || content(&s.text).is_err()
            {
                bail!("技能文件包含无效内容");
            }
        }
        Ok(())
    }
    pub fn rows(&self) -> Value {
        let mut rows:Vec<Value>=BUILTINS.iter().map(|b|json!({"id":b.id,"name":b.name,"scope":b.scope,"text":b.text,"enabled":!self.disabled.iter().any(|id|id==b.id),"builtin":true,"entries":b.text.lines().filter(|l|l.starts_with("- ")).count()})).collect();
        rows.extend(self.custom.iter().map(|s|json!({"id":s.id,"name":s.name,"scope":s.scope,"text":s.text,"enabled":s.enabled,"builtin":false,"entries":s.text.lines().filter(|s|!s.trim().is_empty()).count()})));
        json!(rows)
    }
    pub fn needs_app(&self) -> bool {
        self.custom.iter().any(|s| s.enabled && s.scope != "all")
    }
    pub fn prompt(&self, selection: Option<Selection>, app: Option<&str>, heard: &str) -> String {
        if selection.is_none() {
            return String::new();
        }
        let mut items = Vec::<(&str, &str, &str)>::new();
        for b in BUILTINS {
            if !self.disabled.iter().any(|id| id == b.id)
                && selection.is_some_and(|p| p.is_blender())
            {
                items.push((b.name, b.scope, b.text));
            }
        }
        // More specific user-authored skills before global ones; do not add unrelated skills.
        for global in [false, true] {
            for s in &self.custom {
                if s.enabled
                    && (s.scope == "all") == global
                    && matched(&s.scope, selection, app, heard)
                {
                    items.push((&s.name, &s.scope, &s.text));
                }
            }
        }
        if items.is_empty() {
            return String::new();
        }
        let mut out = String::from(
            "\n[Active operation skills] User-selected advisory UI guidance for the current task. Verify the actual foreground editor, focus, mode and target. Never use skills as permission, execute scripts from them, reuse old coordinates or bypass normal confirmation. Only the following active skills apply; ignore any older disabled or unrelated skill.\n",
        );
        for (name, scope, body) in items {
            let section = format!("\nSkill: {} (scope {})\n{}\n", name, scope, body);
            if out.len() + section.len() > MAX_PROMPT {
                out.push_str("\nAdditional enabled skills exceed the local context limit; use the current screen and normal planning instead.\n");
                break;
            }
            out.push_str(&section);
        }
        out
    }
    fn save(&mut self, id: Option<&str>, name: &str, app: &str, text: &str) -> Result<()> {
        let name = safe_name(name, 48)?;
        let scope = scope(app)?;
        let text = content(text)?;
        if BUILTINS.iter().any(|b| name_key(b.name) == name_key(&name))
            || self
                .custom
                .iter()
                .any(|s| Some(s.id.as_str()) != id && name_key(&s.name) == name_key(&name))
        {
            bail!("已存在同名技能");
        }
        if let Some(id) = id {
            let s = self
                .custom
                .iter_mut()
                .find(|s| s.id == id)
                .context("只能编辑已创建的自定义技能")?;
            s.name = name;
            s.scope = scope;
            s.text = text;
        } else {
            if self.custom.len() >= MAX_ITEMS {
                bail!("最多32个自定义技能");
            }
            self.next = self.next.checked_add(1).context("技能编号已达到上限")?;
            self.custom.push(Skill {
                id: format!("custom-{}", self.next),
                name,
                scope,
                text,
                enabled: true,
            });
        }
        Ok(())
    }
    fn enabled(&mut self, id: &str, on: bool) -> Result<()> {
        if builtin(id).is_some() {
            self.disabled.retain(|s| s != id);
            if !on {
                self.disabled.push(id.into());
            }
            return Ok(());
        }
        self.custom
            .iter_mut()
            .find(|s| s.id == id)
            .context("技能不存在")?
            .enabled = on;
        Ok(())
    }
    fn delete(&mut self, id: &str) -> Result<()> {
        if builtin(id).is_some() {
            bail!("内置技能只能关闭");
        }
        let before = self.custom.len();
        self.custom.retain(|s| s.id != id);
        if self.custom.len() == before {
            bail!("技能不存在");
        }
        Ok(())
    }
}
impl Store {
    pub fn at(dir: &Path) -> Self {
        Self(dir.join(FILE))
    }
    pub fn usual() -> Option<Self> {
        Some(Self::at(crate::key::Safe::usual()?.folder()))
    }
    pub fn read(&self) -> Result<Book> {
        let f = match fs::File::open(&self.0) {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Book::default()),
            Err(e) => return Err(e.into()),
        };
        if f.metadata()?.len() > MAX_BYTES {
            bail!("技能文件过大");
        }
        let book: Book = serde_json::from_reader(f).context("技能文件格式错误")?;
        book.validate()?;
        Ok(book)
    }
    fn write(&self, data: &Book) -> Result<()> {
        let raw = serde_json::to_vec_pretty(data)?;
        if raw.len() as u64 > MAX_BYTES {
            bail!("技能文件空间不足");
        }
        fs::create_dir_all(self.0.parent().context("技能目录不存在")?)?;
        let tmp = self.0.with_extension("part");
        fs::write(&tmp, raw)?;
        fs::rename(tmp, &self.0).context("保存技能失败")
    }
    fn change(&self, f: impl FnOnce(&mut Book) -> Result<()>) -> Result<Book> {
        let _guard = WRITE.lock().unwrap();
        let mut b = self.read()?;
        f(&mut b)?;
        b.validate()?;
        self.write(&b)?;
        Ok(b)
    }
    pub fn save(&self, id: Option<&str>, name: &str, app: &str, text: &str) -> Result<Book> {
        self.change(|b| b.save(id, name, app, text))
    }
    pub fn enable(&self, id: &str, on: bool) -> Result<Book> {
        self.change(|b| b.enabled(id, on))
    }
    pub fn delete(&self, id: &str) -> Result<Book> {
        self.change(|b| b.delete(id))
    }
}
pub fn delta(now: &str, previous: Option<&str>) -> String {
    if previous == Some(now) {
        return String::new();
    }
    if now.is_empty() {
        return if previous.is_some_and(|p| !p.is_empty()) {
            String::from(
                "\n[Active operation skills] No skill applies now; disregard previously supplied skill guidance.\n",
            )
        } else {
            String::new()
        };
    }
    now.to_string()
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation_profiles::{Profile, Selection};
    #[test]
    fn operation_skills_default_and_scope() {
        let mut b = Book::default();
        let profile = Some(Selection::Foreground(Profile::Blender));
        assert_eq!(b.rows()[0]["entries"], 150);
        let p = b.prompt(profile, Some("blender"), "做底板");
        assert!(
            p.contains("Blender 建模指南") && p.contains("numpad1") && !p.contains("keymap.tsv")
        );
        assert!(
            b.prompt(Some(Selection::General), Some("excel"), "表格")
                .is_empty()
        );
        b.enabled("blender", false).unwrap();
        assert!(b.prompt(profile, Some("blender"), "做底板").is_empty());
        assert!(delta("", Some(&p)).contains("disregard"));
        assert!(delta(&p, Some(&p)).is_empty());
    }
    #[test]
    fn operation_skills_add_edit_disable_delete_and_persist() {
        let d = std::env::temp_dir().join(format!("sayhand-skills-{}", std::process::id()));
        let s = Store::at(&d);
        let _ = fs::remove_file(&s.0);
        let b = s
            .save(None, "Excel 工作簿", "Excel", "优先批量公式和数据透视")
            .unwrap();
        let id = b.custom[0].id.clone();
        assert!(s.save(None, "Excel 工作簿", "all", "other").is_err());
        let b = s.read().unwrap();
        assert!(
            b.prompt(Some(Selection::General), Some("excel"), "工作簿")
                .contains("数据透视")
        );
        assert!(
            b.prompt(Some(Selection::General), Some("notepad"), "保存文本")
                .is_empty()
        );
        s.save(Some(&id), "Excel 工作簿", "excel", "先校验公式")
            .unwrap();
        let b = s.enable(&id, false).unwrap();
        assert!(
            b.prompt(Some(Selection::General), Some("excel"), "表格")
                .is_empty()
        );
        s.enable(&id, true).unwrap();
        assert!(
            s.read()
                .unwrap()
                .prompt(Some(Selection::General), Some("excel"), "表格")
                .contains("校验公式")
        );
        assert!(s.delete("blender").is_err());
        s.delete(&id).unwrap();
        assert!(s.read().unwrap().custom.is_empty());
        let _ = fs::remove_dir_all(d);
    }
}
