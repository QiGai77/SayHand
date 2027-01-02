//! Small, bundled UI playbooks selected locally, never executable macros.
//! A change of app replaces the previous playbook on a stateful connection.
//! No window title, full executable path, coordinates or user text is returned.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Profile {
    Windows,
    Blender,
    KiCad,
    Schematic,
    Pcb,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Selection {
    General,
    Foreground(Profile),
    Requested(Profile),
}

const WINDOWS: &str = include_str!("../defaults/operation-profiles/windows.md");
const BLENDER: &str = "Verify Object Mode and Edit Mode, viewport focus (Blender shortcuts depend on the actual mouse area), selection, units and exact dimensions. For modal transforms use separate hotkeys, e.g. S, X, type a plain decimal 0.04, Enter; verified Blender receives native numeric keys, not Unicode paste. Use signed decimal literals without units or expressions. Example: default 2 m cube to 80 mm X needs a scale factor of 0.04, not 80. Inspect the N panel Dimensions after the first axis and each complete geometry stage before dependent edits; input delivery or no screen change is not proof of success. On mismatch cancel the modal operation if still active, inspect focus/mode/units, then retry once using a visible numeric field. Never repeat a failed sequence blindly or claim an administrator problem without explicit permission-denied feedback. Check non-manifold geometry when required. The optional Blender modeling skill supplies its shortcut list.";
const KICAD: &str = include_str!("../defaults/operation-profiles/kicad.md");
const SCHEMATIC: &str = include_str!("../defaults/operation-profiles/schematic.md");
const PCB: &str = include_str!("../defaults/operation-profiles/pcb.md");

impl Profile {
    pub fn name(self) -> &'static str {
        match self {
            Self::Windows => "Windows",
            Self::Blender => "Blender",
            Self::KiCad => "KiCad",
            Self::Schematic => "KiCad Schematic Editor",
            Self::Pcb => "KiCad PCB Editor",
        }
    }

    fn guide(self) -> &'static str {
        match self {
            Self::Windows => "",
            Self::Blender => BLENDER,
            Self::KiCad => KICAD,
            Self::Schematic => SCHEMATIC,
            Self::Pcb => PCB,
        }
    }
}

/// Exact basename only; a document named blender.exe.txt or a window title
/// mentioning KiCad cannot select a specialist. The path stays local.
pub fn from_process(path: &str) -> Option<Profile> {
    let name = path.rsplit(['\\', '/']).next().unwrap_or_default();
    match name.to_ascii_lowercase().as_str() {
        "blender.exe" => Some(Profile::Blender),
        "kicad.exe" => Some(Profile::KiCad),
        "eeschema.exe" => Some(Profile::Schematic),
        "pcbnew.exe" => Some(Profile::Pcb),
        _ => None,
    }
}

/// Some KiCad editors are hosted by the project manager process. Interpret only
/// recognized title suffixes under that process, without sending the title.
pub fn refine_window(profile: Profile, title: &str) -> Profile {
    if profile != Profile::KiCad { return profile; }
    let t = title.trim().to_ascii_lowercase();
    if ["pcb editor", "pcb 编辑器", "pcb编辑器"].iter().any(|s| t.ends_with(s)) {
        Profile::Pcb
    } else if ["schematic editor", "原理图编辑器", "原理图 编辑器"].iter().any(|s| t.ends_with(s)) {
        Profile::Schematic
    } else {
        profile
    }
}

/// Do not mistake an arbitrary filename or a partial ASCII word for an app.
fn word(text: &str, wanted: &str) -> bool {
    text.split(|c: char| !c.is_ascii_alphanumeric()).any(|s| s == wanted)
}

/// Intent is only a provisional planning hint, never proof of window focus.
/// Multiple mentioned apps are ambiguous; wait for the actual foreground app.
pub fn requested(text: &str) -> Option<Profile> {
    let s = text.to_ascii_lowercase();
    let blender = word(&s, "blender") || s.contains(".blend");
    let ki = word(&s, "kicad") || s.contains(".kicad_");
    if blender && ki { return None; }
    if blender { return Some(Profile::Blender); }
    if ki {
        let sch = s.contains("原理图") || word(&s, "schematic") || s.contains(".kicad_sch");
        let pcb = s.contains("画板") || s.contains("布线") || word(&s, "pcb") || s.contains(".kicad_pcb");
        return Some(match (sch, pcb) {
            (true, false) => Profile::Schematic,
            (false, true) => Profile::Pcb,
            _ => Profile::KiCad,
        });
    }
    None
}

pub fn select(enabled: bool, front: Option<Profile>, heard: &str) -> Option<Selection> {
    if !enabled { return None; }
    Some(if let Some(p) = front {
        Selection::Foreground(p)
    } else if let Some(p) = requested(heard) {
        Selection::Requested(p)
    } else {
        Selection::General
    })
}

impl Selection {
    pub fn label(self) -> &'static str {
        match self {
            Self::General => Profile::Windows.name(),
            Self::Foreground(p) | Self::Requested(p) => p.name(),
        }
    }

    pub fn is_blender(self) -> bool { matches!(self,Self::Foreground(Profile::Blender)|Self::Requested(Profile::Blender)) }

    pub fn source(self) -> &'static str {
        match self {
            Self::General => "general",
            Self::Foreground(_) => "foreground",
            Self::Requested(_) => "user_intent",
        }
    }

    /// Only a real identified engineer's application can pin a batch to a
    /// window. Provisional intent cannot change native input behavior.
    pub fn pinned_window(self, front: u64) -> Option<u64> {
        (matches!(self, Self::Foreground(Profile::Blender | Profile::KiCad | Profile::Schematic | Profile::Pcb))
            && front != 0 && front != u64::MAX).then_some(front)
    }

    fn prompt(self) -> String {
        let (scope, guide) = match self {
            Self::General => ("No specialist foreground app verified. Disregard prior app-specific shortcuts unless you verify the relevant application.", ""),
            Self::Foreground(p) => ("The foreground executable was recognized locally. Verify the visible editor, focused panel, dialog, mode and relevant target before using an app shortcut.", p.guide()),
            Self::Requested(p) => ("Only the user's words suggest this app; it is NOT verified as foreground. Use its guidance for planning only until the visible application, focus and mode match.", p.guide()),
        };
        format!("\n[Built-in UI playbook: {}] {}\n{}\n{}\n", self.label(), scope, WINDOWS.trim(), guide.trim())
    }
}

/// Send once per stateful context/profile change, or every independent request.
/// Distinguish disabled after a prior guide from disabled at the first request.
pub fn delta(current: Option<Selection>, previous: Option<Selection>, fresh: bool) -> String {
    match current {
        Some(s) if fresh || current != previous => s.prompt(),
        None if previous.is_some() => "\n[Built-in UI playbook disabled] Ignore all previous built-in playbooks.\n".into(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn operation_profiles_exact_processes_only() {
        assert_eq!(from_process(r"C:\Program Files\Blender Foundation\Blender\BLENDER.EXE"), Some(Profile::Blender));
        assert_eq!(from_process(r"C:\KiCad\bin\eeschema.exe"), Some(Profile::Schematic));
        assert_eq!(from_process(r"C:\KiCad\bin\pcbnew.exe"), Some(Profile::Pcb));
        assert_eq!(from_process("kicad.exe"), Some(Profile::KiCad));
        assert_eq!(refine_window(Profile::KiCad, "project — KiCad PCB Editor"), Profile::Pcb);
        assert_eq!(refine_window(Profile::KiCad, "工程 - KiCad 原理图编辑器"), Profile::Schematic);
        assert_eq!(refine_window(Profile::KiCad, "PCB Editor.txt — KiCad"), Profile::KiCad);
        assert_eq!(refine_window(Profile::Blender, "KiCad PCB Editor"), Profile::Blender);
        for s in ["notblender.exe", "blender.exe.txt", "kicad-cli.exe", "chrome.exe", "", "KiCad project"] {
            assert_eq!(from_process(s), None, "{s}");
        }
    }

    #[test]
    fn operation_profiles_intent_is_not_foreground() {
        assert_eq!(select(true, None, "用 Blender 建个底座"), Some(Selection::Requested(Profile::Blender)));
        assert_eq!(select(true, None, "KiCad 画板"), Some(Selection::Requested(Profile::Pcb)));
        assert_eq!(requested("用KiCad画原理图"), Some(Profile::Schematic));
        assert_eq!(requested("Blender and KiCad"), None);
        assert_eq!(requested("myblender KICAD2"), None);
        assert_eq!(requested("在浏览器查 PCB"), None);
        assert_eq!(select(true, Some(Profile::Pcb), "Blender"), Some(Selection::Foreground(Profile::Pcb)));
        assert_eq!(select(false, Some(Profile::Blender), "Blender"), None);
        assert_eq!(select(true, None, "打开设置"), Some(Selection::General));
        assert_eq!(Selection::Foreground(Profile::Pcb).pinned_window(41), Some(41));
        assert_eq!(Selection::Requested(Profile::Pcb).pinned_window(41), None);
        assert_eq!(Selection::Foreground(Profile::Pcb).pinned_window(0), None);
        assert_eq!(Selection::Foreground(Profile::Pcb).pinned_window(u64::MAX), None);
        assert_eq!(Selection::General.pinned_window(41), None);
    }

    #[test]
    fn operation_profiles_delta_app_switch_and_reconnect() {
        let a = Some(Selection::Requested(Profile::Blender));
        let b = Some(Selection::Foreground(Profile::Blender));
        let c = Some(Selection::Foreground(Profile::Pcb));
        let d = Some(Selection::General);
        let first = delta(a, None, true);
        assert!(first.contains("NOT verified as foreground"));
        assert!(first.contains("Object Mode") && !first.contains("Edge.Cuts"));
        assert!(delta(a, a, false).is_empty());
        assert!(delta(b, a, false).contains("foreground executable was recognized"));
        assert!(delta(c, b, false).contains("Edge.Cuts"));
        assert!(!delta(c, b, false).contains("Object Mode"));
        assert!(delta(c, c, true).contains("Edge.Cuts"));
        assert!(delta(d, c, false).contains("Disregard prior"));
        assert!(delta(None, c, false).contains("disabled"));
        assert!(delta(None, c, true).contains("disabled"));
        assert!(delta(None, None, true).is_empty());
    }

    #[test]
    fn operation_profiles_bounded_and_safety_checks_present() {
        for p in [Profile::Windows, Profile::Blender, Profile::KiCad, Profile::Schematic, Profile::Pcb] {
            let text = Selection::Foreground(p).prompt();
            assert!(text.len() < 5500, "{}: {}", p.name(), text.len());
            assert!(text.contains("confirmation"));
            assert!(text.contains("first item"));
            assert!(text.contains("fresh screenshot"));
            assert!(!text.contains("C:\\Users\\"));
        }
        assert!(PCB.contains("DRC") && PCB.contains("return path") && PCB.contains("unconnected"));
        assert!(SCHEMATIC.contains("ERC") && SCHEMATIC.contains("pin"));
        assert!(BLENDER.contains("non-manifold") && BLENDER.contains("dimensions"));
        assert!(KICAD.contains("Schematic Editor") && KICAD.contains("PCB Editor"));
    }
}
