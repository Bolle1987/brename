// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

use crate::lang::t;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Show {
    Both,
    Standard,
    Extended,
    Never,
}

impl Show {
    pub fn label(self) -> &'static str {
        match self {
            Show::Both => t("Beide", "Both"),
            Show::Standard => t("Nur Standard", "Standard only"),
            Show::Extended => t("Nur erweitert", "Extended only"),
            Show::Never => t("Keine", "None"),
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Show::Both => "both",
            Show::Standard => "standard",
            Show::Extended => "extended",
            Show::Never => "none",
        }
    }

    pub fn from_key(k: &str) -> Option<Show> {
        [Show::Both, Show::Standard, Show::Extended, Show::Never].into_iter().find(|s| s.key() == k)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Area {
    Files,
    Edit,
    Number,
    Cleanup,
    Case,
    List,
}

impl Area {
    pub const ALL: [Area; 6] = [Area::Files, Area::Edit, Area::Number, Area::Cleanup, Area::Case, Area::List];

    /// Saved in the settings.
    pub fn key(self) -> &'static str {
        match self {
            Area::Files => "files",
            Area::Edit => "edit",
            Area::Number => "number",
            Area::Cleanup => "cleanup",
            Area::Case => "case",
            Area::List => "list",
        }
    }

    pub fn from_key(k: &str) -> Option<Area> {
        Area::ALL.into_iter().find(|a| a.key() == k)
    }

    pub fn title(self) -> &'static str {
        match self {
            Area::Files => t("Ordner und Dateien", "Folders and files"),
            Area::Edit => t("Ersetzen, Einfügen, Tauschen", "Replace, insert, swap"),
            Area::Number => t("Nummer", "Number"),
            Area::Cleanup => t("Aufräumen", "Clean up"),
            Area::Case => t("Groß-/Kleinschreibung", "Upper and lower case"),
            Area::List => t("Liste und Start", "List and start"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Function {
    Folder,
    Target,
    Mask,
    Subfolders,
    Hide,
    Separator,
    OnlyMarked,
    Replace,
    ReplaceOptions,
    Insert,
    InsertOptions,
    Swap,
    Pad,
    Number,
    NumberFormat,
    NumberText,
    Existing,
    Spaces,
    KillChars,
    Hex,
    Case,
    CaseNames,
    SortBy,
    SortPattern,
    Preview,
    Check,
    Restrictions,
    ListView,
    Jump,
    SkipProblems,
    Placeholders,
}

pub struct FunctionDef {
    pub f: Function,
    pub area: Area,
    pub key: &'static str,
    pub title: (&'static str, &'static str),
    pub desc: (&'static str, &'static str),
    pub default: Show,
}

const fn def_entry(f: Function, area: Area, key: &'static str, title: (&'static str, &'static str), desc: (&'static str, &'static str), default: Show) -> FunctionDef {
    FunctionDef { f, area, key, title, desc, default }
}

const NO_DESC: (&str, &str) = ("", "");

pub const DEFS: [FunctionDef; 31] = [
    def_entry(Function::Folder, Area::Files, "folder", ("Ordner, Durchsuchen und Ordnerbaum", "Folder, browse and folder tree"), NO_DESC, Show::Both),
    def_entry(Function::Target, Area::Files, "target", ("Name, Erweiterung, Ganzer Name", "Name, extension, whole name"), ("Was umbenannt wird.", "What gets renamed."), Show::Both),
    def_entry(Function::Mask, Area::Files, "mask", ("Dateimaske", "File mask"), NO_DESC, Show::Extended),
    def_entry(Function::Subfolders, Area::Files, "subfolders", ("Unterordner und Ebenen", "Subfolders and levels"), NO_DESC, Show::Extended),
    def_entry(Function::Hide, Area::Files, "hide", ("Ausblenden, wenn Name oder Erweiterung enthält", "Hide if name or extension contains"), NO_DESC, Show::Extended),
    def_entry(
        Function::Separator,
        Area::Files,
        "separator",
        ("Trenner zwischen Name und Erweiterung", "Separator between name and extension"),
        ("Zeichen, Vorkommen, Groß/klein, oder an Position.", "Characters, occurrence, case, or at a position."),
        Show::Extended,
    ),
    def_entry(Function::OnlyMarked, Area::Files, "only-marked", ("Nur Dateien, die gerade mit \"X\" markiert sind", "Only files currently marked \"X\""), NO_DESC, Show::Extended),
    def_entry(Function::Replace, Area::Edit, "replace", ("Ersetzen", "Replace"), ("Suchtext und Ersatz.", "Search text and replacement."), Show::Both),
    def_entry(
        Function::ReplaceOptions,
        Area::Edit,
        "replace-options",
        ("Ersetzen: Optionen", "Replace: options"),
        (
            "Vorkommen, nur einmal, ganzes Wort, Groß/klein, Schreibweise behalten, überlagern, gegenseitig, trimmen.",
            "Occurrence, only once, whole word, case, keep case, overlay, both ways, trim.",
        ),
        Show::Extended,
    ),
    def_entry(Function::Insert, Area::Edit, "insert", ("Einfügen", "Insert"), ("Text und Position.", "Text and position."), Show::Both),
    def_entry(
        Function::InsertOptions,
        Area::Edit,
        "insert-options",
        ("Einfügen: Optionen", "Insert: options"),
        ("Auffüllen mit, überlagern, Schreibweise behalten.", "Fill with, overlay, keep case."),
        Show::Extended,
    ),
    def_entry(Function::Swap, Area::Edit, "swap", ("Teile tauschen", "Swap parts"), NO_DESC, Show::Extended),
    def_entry(Function::Pad, Area::Number, "pad", ("Vorhandene Zahl auf Stellenzahl auffüllen", "Pad the number in the name"), NO_DESC, Show::Both),
    def_entry(
        Function::Number,
        Area::Number,
        "number",
        ("Nummer einsetzen (\"$\")", "Insert a number (\"$\")"),
        ("Start, Schritt, je Ordner neu.", "Start, step, again in every folder."),
        Show::Extended,
    ),
    def_entry(Function::NumberFormat, Area::Number, "number-format", ("Zahlensystem und Auffüllzeichen", "Number system and fill character"), NO_DESC, Show::Extended),
    def_entry(Function::NumberText, Area::Number, "number-text", ("Text davor und danach, Tausender", "Text before and after, thousands"), NO_DESC, Show::Extended),
    def_entry(Function::Existing, Area::Number, "existing", ("Vorhandene Zahl ersetzen oder umrechnen", "Replace or calculate the number in the name"), NO_DESC, Show::Extended),
    def_entry(
        Function::Spaces,
        Area::Cleanup,
        "spaces",
        ("\"_\", Leerzeichen, Akzente", "\"_\", spaces, accents"),
        (
            "\"_\" ersetzen, \"_\" zu Leerzeichen, unnötige und doppelte Leerzeichen, Akzente und typografische Apostrophe zu '.",
            "Replace \"_\", \"_\" to space, unneeded and double spaces, accents and curly apostrophes to '.",
        ),
        Show::Extended,
    ),
    def_entry(Function::KillChars, Area::Cleanup, "kill-chars", ("Nummer am Anfang weg, Zeichen löschen", "Number at the start, delete characters"), NO_DESC, Show::Extended),
    def_entry(Function::Hex, Area::Cleanup, "hex", ("Hex% und zurück", "Hex% and back"), ("Zeichen als %xx schreiben und wieder lesen.", "Characters written as %xx and read back."), Show::Extended),
    def_entry(Function::Case, Area::Case, "case", ("Erst… dann", "First… then"), NO_DESC, Show::Both),
    def_entry(Function::CaseNames, Area::Case, "case-names", ("Namen richtig schreiben", "Write names right"), ("DJ, McDonald, Mr., L.A.", "DJ, McDonald, Mr., L.A."), Show::Extended),
    def_entry(Function::SortBy, Area::List, "sort-by", ("Sortieren nach", "Sort by"), NO_DESC, Show::Both),
    def_entry(Function::SortPattern, Area::List, "sort-pattern", ("Sortiermuster, natürlich, \"X\" nach oben", "Sort pattern, natural, \"X\" to the top"), NO_DESC, Show::Extended),
    def_entry(Function::Preview, Area::List, "preview", ("Sofortvorschau und Aktualisieren", "Instant preview and refresh"), NO_DESC, Show::Both),
    def_entry(Function::Check, Area::List, "check", ("Sofort prüfen", "Check instantly"), NO_DESC, Show::Both),
    def_entry(
        Function::Restrictions,
        Area::List,
        "restrictions",
        ("Beschränkungen…", "Restrictions…"),
        ("Längen, Trenner und Zeichen, auch nach Vorlagen anderer Dateisysteme.", "Lengths, separator and characters, also after presets of other file systems."),
        Show::Extended,
    ),
    def_entry(Function::ListView, Area::List, "list-view", ("Ansicht und Spalten zurücksetzen", "View and reset columns"), NO_DESC, Show::Extended),
    def_entry(Function::Jump, Area::List, "jump", ("Zur vorigen und nächsten Markierung springen", "Jump to the previous and next mark"), NO_DESC, Show::Extended),
    def_entry(Function::SkipProblems, Area::List, "skip-problems", ("Konflikte überspringen", "Skip conflicts"), NO_DESC, Show::Extended),
    def_entry(Function::Placeholders, Area::List, "placeholders", ("Platzhalter-Menü (Rechtsklick in Textfelder)", "Placeholder menu (right click in text fields)"), NO_DESC, Show::Extended),
];

pub const LIST_BAR: [Function; 7] = [Function::SortBy, Function::SortPattern, Function::Preview, Function::Check, Function::Restrictions, Function::ListView, Function::Jump];

pub fn def(f: Function) -> &'static FunctionDef {
    DEFS.iter().find(|d| d.f == f).expect("every function has a definition")
}

#[derive(Clone, Default)]
pub struct Views {
    pub set: HashMap<Function, Show>,
}

impl Views {
    pub fn from_config(m: &std::collections::BTreeMap<String, String>) -> Views {
        Views { set: DEFS.iter().filter_map(|d| m.get(d.key).and_then(|v| Show::from_key(v)).map(|s| (d.f, s))).collect() }
    }

    pub fn to_config(&self) -> std::collections::BTreeMap<String, String> {
        DEFS.iter().filter_map(|d| self.set.get(&d.f).filter(|s| **s != d.default).map(|s| (d.key.to_string(), s.key().to_string()))).collect()
    }

    pub fn get(&self, f: Function) -> Show {
        self.set.get(&f).copied().unwrap_or(def(f).default)
    }

    pub fn shows(&self, f: Function, extended: bool) -> bool {
        match self.get(f) {
            Show::Both => true,
            Show::Standard => !extended,
            Show::Extended => extended,
            Show::Never => false,
        }
    }

    /// Only from the current view; the other view keeps the functions.
    pub fn hide(&mut self, a: Area, extended: bool) {
        for d in DEFS.iter().filter(|d| d.area == a) {
            let now = self.get(d.f);
            let left = match (extended, now) {
                (true, Show::Both) => Show::Standard,
                (true, Show::Extended) => Show::Never,
                (false, Show::Both) => Show::Extended,
                (false, Show::Standard) => Show::Never,
                (_, s) => s,
            };
            self.set.insert(d.f, left);
        }
    }

    pub fn area(&self, a: Area, extended: bool) -> bool {
        DEFS.iter().any(|d| d.area == a && self.shows(d.f, extended))
    }
}
