use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

use anyhow::{anyhow, Context};
use void_core::settings::Settings;

#[derive(Debug, Clone)]
pub struct InterfaceLayout {
    by_name: HashMap<String, InterfaceEntry>,
}

#[derive(Debug, Clone)]
struct InterfaceEntry {
    id: i32,
    fixed_parent: i32,
    resize_parent: i32,
    permanent: bool,
}

#[derive(Debug, Clone)]
struct TypeParent {
    fixed_parent: i32,
    resize_parent: i32,
    permanent: bool,
}

impl InterfaceLayout {
    pub fn load(settings: &Settings, repo_root: &Path) -> anyhow::Result<Self> {
        let data_dir = repo_root.join(settings.get_string("storage.data", "./data/"));
        let dirs_txt = data_dir.join("dirs.txt");
        let dirs_raw = fs::read_to_string(&dirs_txt)
            .with_context(|| format!("read {}", dirs_txt.display()))?;
        let dirs = dirs_raw
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>();

        let mut ifaces_files = Vec::new();
        for dir in &dirs {
            let root = data_dir.join(dir);
            walk_collect(&root, &mut ifaces_files, |p| {
                p.file_name()
                    .and_then(|s| s.to_str())
                    .is_some_and(|n| n.ends_with(".ifaces.toml"))
            })?;
        }

        let interfaces_types_name =
            settings.get_string("definitions.interfaces.types", "interface_types.toml");
        let dir_refs = dirs.to_vec();
        let types_path = find_by_suffix(&data_dir, &dir_refs, &interfaces_types_name)?
            .ok_or_else(|| anyhow!("unable to find {}", interfaces_types_name))?;

        let mut ids: HashMap<String, i32> = HashMap::new();
        let mut interface_type: HashMap<String, String> = HashMap::new();
        for path in ifaces_files {
            let raw =
                fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
            let value = raw
                .parse::<toml::Value>()
                .with_context(|| format!("parse {}", path.display()))?;
            let Some(table) = value.as_table() else {
                continue;
            };
            for (section, v) in table {
                if section.contains('.') {
                    continue; // component definition
                }
                let Some(st) = v.as_table() else {
                    continue;
                };
                let id = st.get("id").and_then(|v| v.as_integer()).map(|v| v as i32);
                if id.is_none() {
                    continue;
                }
                let id = id.unwrap();
                if ids.insert(section.clone(), id).is_some() {
                    return Err(anyhow!("duplicate interface string id {section:?}"));
                }
                if let Some(ty) = st.get("type").and_then(|v| v.as_str()) {
                    interface_type.insert(section.clone(), ty.to_string());
                }
            }
        }

        let fixed_default = *ids
            .get("toplevel")
            .ok_or_else(|| anyhow!("missing ifaces id for \"toplevel\""))?;
        let resize_default = *ids
            .get("toplevel_full")
            .ok_or_else(|| anyhow!("missing ifaces id for \"toplevel_full\""))?;

        let raw = fs::read_to_string(&types_path)
            .with_context(|| format!("read {}", types_path.display()))?;
        let value = raw
            .parse::<toml::Value>()
            .with_context(|| format!("parse {}", types_path.display()))?;
        let Some(types_table) = value.as_table() else {
            return Err(anyhow!(
                "invalid interface types file {}",
                types_path.display()
            ));
        };

        let mut type_parent: HashMap<String, TypeParent> = HashMap::new();
        for (ty, v) in types_table {
            let Some(st) = v.as_table() else {
                continue;
            };

            let mut parent_fixed = fixed_default;
            let mut parent_resize = resize_default;

            if let Some(parent_name) = st.get("parent").and_then(|v| v.as_str()) {
                let parent_id = *ids.get(parent_name).ok_or_else(|| {
                    anyhow!("unknown parent interface {parent_name:?} for type {ty:?}")
                })?;
                parent_fixed = parent_id;
                parent_resize = parent_id;
            }

            let mut index_fixed: Option<i32> = None;
            let mut index_resize: Option<i32> = None;
            if let Some(index) = st.get("index").and_then(|v| v.as_integer()) {
                index_fixed = Some(index as i32);
                index_resize = Some(index as i32);
            }
            if let Some(index) = st.get("fixedIndex").and_then(|v| v.as_integer()) {
                index_fixed = Some(index as i32);
            }
            if let Some(index) = st.get("resizeIndex").and_then(|v| v.as_integer()) {
                index_resize = Some(index as i32);
            }

            let index_fixed =
                index_fixed.ok_or_else(|| anyhow!("missing fixedIndex/index for type {ty:?}"))?;
            let index_resize =
                index_resize.ok_or_else(|| anyhow!("missing resizeIndex/index for type {ty:?}"))?;

            let mut permanent = true;
            if let Some(p) = st.get("permanent").and_then(|v| v.as_bool()) {
                permanent = p;
            }

            let fixed_parent = if parent_fixed == -1 {
                -1
            } else {
                pack(parent_fixed, index_fixed)
            };
            let resize_parent = if parent_resize == -1 {
                -1
            } else {
                pack(parent_resize, index_resize)
            };

            type_parent.insert(
                ty.clone(),
                TypeParent {
                    fixed_parent,
                    resize_parent,
                    permanent,
                },
            );
        }

        let mut by_name: HashMap<String, InterfaceEntry> = HashMap::new();
        for (name, id) in ids {
            let ty = interface_type
                .get(&name)
                .map(String::as_str)
                .unwrap_or("main_screen");
            let parent = type_parent.get(ty);
            let (fixed_parent, resize_parent, permanent) = if let Some(p) = parent {
                (p.fixed_parent, p.resize_parent, p.permanent)
            } else {
                (-1, -1, true)
            };
            by_name.insert(
                name,
                InterfaceEntry {
                    id,
                    fixed_parent,
                    resize_parent,
                    permanent,
                },
            );
        }

        Ok(Self { by_name })
    }

    pub fn gameframe_root(&self, display_mode: u8) -> anyhow::Result<i32> {
        let resizable = display_mode >= 2;
        let name = if resizable {
            "toplevel_full"
        } else {
            "toplevel"
        };
        self.by_name
            .get(name)
            .map(|e| e.id)
            .ok_or_else(|| anyhow!("missing {name} interface id"))
    }

    pub fn gameframe_sequence(&self, display_mode: u8) -> anyhow::Result<Vec<GameframeOpen>> {
        let resizable = display_mode >= 2;
        let list = [
            "chat_box",
            "chat_background",
            "filter_buttons",
            "private_chat",
            "health_orb",
            "prayer_orb",
            "energy_orb",
            "summoning_orb",
            "combat_styles",
            "task_system",
            "task_popup",
            "stats",
            "quest_journals",
            "inventory",
            "worn_equipment",
            "prayer_list",
            "modern_spellbook",
            "friends_list",
            "ignore_list",
            "clan_chat",
            "options",
            "emotes",
            "music_player",
            "notes",
            "area_status_icon",
        ];

        let mut out = Vec::new();
        for name in list {
            let Some(e) = self.by_name.get(name) else {
                continue;
            };
            let parent = if resizable {
                e.resize_parent
            } else {
                e.fixed_parent
            };
            out.push(GameframeOpen {
                name: name.to_string(),
                id: e.id,
                parent,
                permanent: e.permanent,
            });
        }
        Ok(out)
    }
}

#[derive(Debug, Clone)]
pub struct GameframeOpen {
    pub name: String,
    pub id: i32,
    pub parent: i32,
    pub permanent: bool,
}

fn pack(id: i32, component: i32) -> i32 {
    (id << 16) | (component & 0xffff)
}

fn walk_collect(
    root: &Path,
    out: &mut Vec<PathBuf>,
    accept: impl Fn(&Path) -> bool,
) -> anyhow::Result<()> {
    let rd = match fs::read_dir(root) {
        Ok(v) => v,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e).with_context(|| format!("read_dir {}", root.display())),
    };
    for entry in rd {
        let entry = entry.with_context(|| format!("read_dir entry {}", root.display()))?;
        let path = entry.path();
        let ty = entry
            .file_type()
            .with_context(|| format!("file_type {}", path.display()))?;
        if ty.is_dir() {
            walk_collect(&path, out, &accept)?;
        } else if ty.is_file() && accept(&path) {
            out.push(path);
        }
    }
    Ok(())
}

fn find_by_suffix(data_dir: &Path, dirs: &[&str], suffix: &str) -> anyhow::Result<Option<PathBuf>> {
    for dir in dirs {
        let root = data_dir.join(dir);
        let mut found = None;
        let _ = fs::read_dir(&root);
        let mut stack = vec![root];
        while let Some(p) = stack.pop() {
            let rd = match fs::read_dir(&p) {
                Ok(v) => v,
                Err(_) => continue,
            };
            for entry in rd {
                let entry = match entry {
                    Ok(e) => e,
                    Err(_) => continue,
                };
                let path = entry.path();
                let ft = match entry.file_type() {
                    Ok(ft) => ft,
                    Err(_) => continue,
                };
                if ft.is_dir() {
                    stack.push(path);
                } else if ft.is_file() {
                    if let Some(s) = path.to_str() {
                        if s.ends_with(suffix) {
                            found = Some(path);
                            break;
                        }
                    }
                }
            }
            if found.is_some() {
                break;
            }
        }
        if found.is_some() {
            return Ok(found);
        }
    }
    Ok(None)
}
