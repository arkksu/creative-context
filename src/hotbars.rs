//! Saved rows are encoded with Horizon's own Hotbar codec by the tick mixin.
//! Keep raw game types out of the public mod API and out of shared state.
use std::{
    path::{Path, PathBuf},
    sync::{LazyLock, Mutex},
};

#[derive(Default, Debug, Clone, Copy)]
pub enum Edit {
    #[default]
    Preview,
    Select(usize),
    Move(usize, usize),
    Clear,
}
#[derive(Default)]
pub struct Bank {
    pub icons: Vec<Option<(String, u32)>>,
    pub active: usize,
    pub first: usize,
    pub edit: Option<Edit>,
    pub error: bool,
    world: String,
}
pub static BANK: LazyLock<Mutex<Bank>> = LazyLock::new(Default::default);
impl Bank {
    pub fn select(&mut self, delta: isize) {
        let at = match self.edit {
            Some(Edit::Select(n)) => n,
            _ => self.active,
        };
        self.edit = Some(Edit::Select(
            at.saturating_add_signed(delta).min(usize::MAX - 9),
        ));
    }
    pub fn index(&self, cell: usize) -> usize {
        let row = cell / 9;
        let bank = if row == 8 {
            self.active
        } else {
            self.first + row + usize::from(self.first + row >= self.active)
        };
        bank * 9 + cell % 9
    }
}
fn root(base: &Path, world: &str) -> PathBuf {
    use std::hash::{Hash, Hasher};
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    world.hash(&mut hash);
    base.join(format!("creative-context-{:016x}", hash.finish()))
}
fn page(dir: &Path, n: usize) -> PathBuf {
    dir.join(format!("{}.nbt", n / 9))
}
type Rows<T> = Vec<Vec<Option<T>>>;

pub fn refresh<T: Clone>(
    base: &Path,
    world: &str,
    live: &mut [Option<T>],
    load: impl Fn(&Path) -> Rows<T>,
    save: impl Fn(&Path, &[Vec<Option<T>>]) -> bool,
    icon: impl Fn(&T) -> (String, u32),
) -> bool {
    let mut b = BANK.lock().unwrap();
    if b.edit.is_none() || live.len() != 9 {
        return false;
    }
    let dir = root(base, world);
    if b.world != world {
        let active = std::fs::read_to_string(dir.join("active"))
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(0)
            .min(usize::MAX / 9 - 9);
        *b = Bank {
            world: world.to_owned(),
            active,
            edit: Some(Edit::Preview),
            ..Bank::default()
        };
    }
    let edit = b.edit.take().unwrap();
    let mut active = b.active;
    let mut rows = load(&page(&dir, active));
    rows[active % 9].clone_from_slice(live);
    let mut changed = false;
    let mut apply = || -> std::io::Result<()> {
        if matches!(edit, Edit::Preview) {
            return Ok(());
        }
        std::fs::create_dir_all(&dir)?;
        let write = |n, rows: &Rows<T>| -> std::io::Result<()> {
            let tmp = dir.join("pending.nbt");
            if !save(&tmp, rows) {
                return Err(std::io::Error::other("hotbar save failed"));
            }
            std::fs::rename(tmp, page(&dir, n))
        };
        match edit {
            Edit::Select(n) if n != active && n < usize::MAX / 9 - 9 => {
                write(active, &rows)?;
                if n / 9 != active / 9 {
                    rows = load(&page(&dir, n));
                }
                std::fs::write(dir.join("active.tmp"), n.to_string())?;
                std::fs::rename(dir.join("active.tmp"), dir.join("active"))?;
                active = n;
                changed = true;
            }
            Edit::Move(a, c) if a / 81 == active / 9 && c / 81 == active / 9 => {
                let tmp = rows[a / 9 % 9][a % 9].take();
                rows[a / 9 % 9][a % 9] = rows[c / 9 % 9][c % 9].take();
                rows[c / 9 % 9][c % 9] = tmp;
                write(active, &rows)?;
                changed = a / 9 == active || c / 9 == active;
            }
            Edit::Clear => {
                rows[active % 9].fill(None);
                write(active, &rows)?;
                changed = true;
            }
            _ => {}
        }
        Ok(())
    };
    b.error = apply().is_err();
    if b.error {
        b.edit = Some(Edit::Preview);
        return false;
    }
    if changed {
        live.clone_from_slice(&rows[active % 9]);
    }
    b.active = active;
    b.first = active / 9 * 9;
    b.icons = rows
        .iter()
        .flatten()
        .map(|s| s.as_ref().map(&icon))
        .collect();
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nine_rows_cover_one_page_exactly() {
        for n in 0..27 {
            let b = Bank {
                active: n,
                first: n / 9 * 9,
                ..Default::default()
            };
            let mut cells: Vec<_> = (0..81).map(|i| b.index(i)).collect();
            assert_eq!(cells[72], n * 9);
            cells.sort();
            assert_eq!(cells, (n / 9 * 81..n / 9 * 81 + 81).collect::<Vec<_>>());
        }
    }

    #[test]
    fn pages_drag_clear_and_failed_save() {
        let base = std::env::temp_dir().join(format!(
            "cc-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut row = [None; 9];
        row[2] = Some(17u8);
        let run = |edit: Edit, row: &mut [Option<u8>], fail: bool| {
            BANK.lock().unwrap().edit = Some(edit);
            refresh(
                &base,
                "example",
                row,
                |path| {
                    let data = std::fs::read(path).unwrap_or_else(|_| vec![0; 81]);
                    data.chunks(9)
                        .map(|v| v.iter().map(|&i| (i != 0).then_some(i)).collect())
                        .collect()
                },
                |path, rows| {
                    let bytes: Vec<_> = rows.iter().flatten().map(|s| s.unwrap_or(0)).collect();
                    !fail && std::fs::write(path, bytes).is_ok()
                },
                |v| (v.to_string(), 1),
            )
        };
        assert!(!run(Edit::Preview, &mut row, false));
        assert!(run(Edit::Select(9), &mut row, false));
        assert_eq!(row, [None; 9]);
        row[1] = Some(42);
        assert!(run(Edit::Select(0), &mut row, false));
        assert_eq!(row[2], Some(17));
        assert!(!run(Edit::Clear, &mut row, true));
        assert_eq!(row[2], Some(17));
        assert!(run(Edit::Move(2, 11), &mut row, false));
        assert_eq!(row[2], None);
        assert!(run(Edit::Select(1), &mut row, false));
        assert_eq!(row[2], Some(17));
        assert!(run(Edit::Clear, &mut row, false));
        assert_eq!(row, [None; 9]);
        assert!(run(Edit::Select(9), &mut row, false));
        assert_eq!(row[1], Some(42));
        assert_ne!(root(&base, "world:a"), root(&base, "server:a"));
        std::fs::remove_dir_all(base).unwrap();
    }
}
