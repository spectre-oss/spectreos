use std::collections::HashSet;

use crate::AppId;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) enum HomeApp {
    Builtin(AppId),
    Desktop(String),
    Folder(Vec<HomeApp>),
}

pub(super) type HomeCell = (usize, usize, HomeApp);

pub(super) type Dock = [Option<HomeApp>; 5];

pub(super) fn default_dock() -> Dock {
    [
        AppId::Phone,
        AppId::Messaging,
        AppId::Contacts,
        AppId::Browser,
        AppId::Camera,
    ]
    .map(|app| Some(HomeApp::Builtin(app)))
}

pub(super) struct HomeLayout {
    pub(super) grid: (usize, usize),
    pub(super) cells: Vec<HomeCell>,
    pub(super) pages: Vec<usize>,
    pub(super) dock: Dock,
}

impl HomeLayout {
    fn parse(contents: &str) -> Option<Self> {
        let mut lines = contents.lines();
        let [version, columns, rows] = lines
            .next()?
            .split('\t')
            .collect::<Vec<_>>()
            .try_into()
            .ok()?;
        if !matches!(version, "1" | "2") {
            return None;
        }
        let grid = (columns.parse::<usize>().ok()?, rows.parse::<usize>().ok()?);
        if !(2..=5).contains(&grid.0) || !(2..=6).contains(&grid.1) {
            return None;
        }

        let mut app_ids = HashSet::new();
        let mut occupied = HashSet::new();
        let mut layout = Self {
            grid,
            cells: Vec::new(),
            pages: Vec::new(),
            dock: if version == "1" {
                default_dock()
            } else {
                Default::default()
            },
        };
        for line in lines {
            let mut fields = line.split('\t');
            let first = fields.next()?;
            if first == "dock" && version == "2" {
                let slot = layout.dock.get_mut(fields.next()?.parse::<usize>().ok()?)?;
                if slot.is_some() {
                    return None;
                }
                *slot = Self::parse_shortcut(fields.next()?, fields.next()?)?;
                if fields.next().is_some() {
                    return None;
                }
                continue;
            }
            let (page, col, row) = (
                first.parse::<usize>().ok()?,
                fields.next()?.parse::<usize>().ok()?,
                fields.next()?.parse::<usize>().ok()?,
            );
            if page > u16::MAX as usize || col >= grid.0 || row >= grid.1 {
                return None;
            }
            let kind = fields.next()?;
            let mut members = Vec::new();
            if kind == "folder" {
                while let Some(kind) = fields.next() {
                    if let Some(app) = Self::parse_shortcut(kind, fields.next()?)? {
                        members.push(app);
                    }
                }
            } else {
                if let Some(app) = Self::parse_shortcut(kind, fields.next()?)? {
                    members.push(app);
                }
                if fields.next().is_some() {
                    return None;
                }
            }
            if members.is_empty() {
                continue;
            }
            if members.len() > 9
                || !members.iter().all(|app| app_ids.insert(app.clone()))
                || !occupied.insert((page, col, row))
            {
                return None;
            }
            let app = if members.len() == 1 {
                members.pop()?
            } else {
                HomeApp::Folder(members)
            };
            layout.cells.push((col, row, app));
            layout.pages.push(page);
        }
        Some(layout)
    }

    fn parse_shortcut(kind: &str, id: &str) -> Option<Option<HomeApp>> {
        match kind {
            "builtin" => Some(
                AppId::ALL
                    .iter()
                    .copied()
                    .find(|app| app.package() == id)
                    .map(HomeApp::Builtin),
            ),
            "desktop" if !id.is_empty() => Some(Some(HomeApp::Desktop(id.into()))),
            _ => None,
        }
    }

    fn encode(grid: (usize, usize), cells: &[HomeCell], pages: &[usize], dock: &Dock) -> String {
        use std::fmt::Write;

        let mut text = format!("2\t{}\t{}\n", grid.0, grid.1);
        for ((col, row, app), page) in cells.iter().zip(pages) {
            let mut line = format!("{page}\t{col}\t{row}");
            let members = match app {
                HomeApp::Folder(members) => {
                    line.push_str("\tfolder");
                    members.as_slice()
                }
                _ => std::slice::from_ref(app),
            };
            for member in members {
                let (kind, id) = match member {
                    HomeApp::Builtin(app) => ("builtin", app.package()),
                    HomeApp::Desktop(id) => ("desktop", id.as_str()),
                    HomeApp::Folder(_) => continue,
                };
                if !id.contains(['\t', '\n', '\r']) {
                    let _ = write!(line, "\t{kind}\t{id}");
                }
            }
            if line.matches('\t').count() >= 4 {
                let _ = writeln!(text, "{line}");
            }
        }
        for (i, item) in dock.iter().enumerate() {
            match item {
                Some(HomeApp::Builtin(app)) => {
                    let _ = writeln!(text, "dock\t{i}\tbuiltin\t{}", app.package());
                }
                Some(HomeApp::Desktop(id)) if !id.contains(['\t', '\n', '\r']) => {
                    let _ = writeln!(text, "dock\t{i}\tdesktop\t{id}");
                }
                _ => {}
            }
        }
        text
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn load() -> Option<Self> {
        let path = crate::settings::xdg_config_home()?.join("wisp/home-layout");
        Self::parse(&std::fs::read_to_string(path).ok()?)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn save(
        grid: (usize, usize),
        cells: &[HomeCell],
        pages: &[usize],
        dock: &Dock,
    ) -> std::io::Result<()> {
        let directory = crate::settings::xdg_config_home()
            .ok_or(std::io::ErrorKind::NotFound)?
            .join("wisp");
        std::fs::create_dir_all(&directory)?;
        let pending = directory.join("home-layout.new");
        std::fs::write(&pending, Self::encode(grid, cells, pages, dock))?;
        std::fs::rename(pending, directory.join("home-layout"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_layout_persists_native_and_desktop_shortcuts_across_pages() {
        let cells = vec![
            (1, 4, HomeApp::Builtin(AppId::Clock)),
            (0, 2, HomeApp::Desktop("org.example.App.desktop".into())),
            (
                2,
                3,
                HomeApp::Folder(vec![
                    HomeApp::Builtin(AppId::Settings),
                    HomeApp::Desktop("org.example.Other.desktop".into()),
                ]),
            ),
        ];
        let mut dock = default_dock();
        dock[0] = None;
        dock[1] = Some(HomeApp::Builtin(AppId::Gallery));
        let encoded = HomeLayout::encode((5, 6), &cells, &[0, 2, 2], &dock);
        let decoded = HomeLayout::parse(&encoded).unwrap();
        assert_eq!(decoded.grid, (5, 6));
        assert_eq!(decoded.pages, [0, 2, 2]);
        assert_eq!(decoded.cells, cells);
        assert_eq!(decoded.dock, dock);
    }

    #[test]
    fn home_layout_rejects_duplicate_slots_and_invalid_coordinates() {
        let first = "1\t5\t5\n0\t1\t4\tdesktop\tfirst.desktop\n";
        assert_eq!(HomeLayout::parse(first).unwrap().dock, default_dock());
        assert!(HomeLayout::parse(&format!("{first}0\t1\t4\tdesktop\tsecond.desktop\n")).is_none());
        assert!(HomeLayout::parse(&format!("{first}0\t1\t5\tdesktop\tsecond.desktop\n")).is_none());
    }
}
