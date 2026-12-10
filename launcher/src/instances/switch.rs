use super::*;
use crate::loaders::Loader;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Plays {
    Horizon,
    Java {
        minecraft: String,
        loader: Option<Loader>,
    },
}

impl Plays {
    pub fn of(instance: &Instance) -> Plays {
        match &instance.java {
            None => Plays::Horizon,
            Some(j) => Plays::Java {
                minecraft: j.minecraft.clone(),
                loader: j.loader.clone(),
            },
        }
    }

    fn minecraft<'a>(&'a self, horizon: &'a str) -> &'a str {
        match self {
            Plays::Horizon => horizon,
            Plays::Java { minecraft, .. } => minecraft,
        }
    }

    fn mods_for(&self) -> Option<(&'static str, &'static str)> {
        match self {
            Plays::Horizon => Some(("horizon", "Horizon")),
            Plays::Java { loader, .. } => loader.as_ref().map(|l| (l.kind.id(), l.kind.name())),
        }
    }

    fn loads(&self, id: &str) -> bool {
        match (self, self.mods_for()) {
            (Plays::Horizon, _) => id == "horizon",
            (_, Some((own, _))) => own == id || (own == "quilt" && id == "fabric"),
            (_, None) => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unkept {
    Mods { count: usize, made_for: String },
    ModsVersion {
        count: usize,
        from: String,
        to: String,
    },
    Worlds {
        count: usize,
        from: String,
        to: String,
    },
}

pub fn unkept(instance: &Instance, to: &Plays, horizon: &str) -> Vec<Unkept> {
    let from = Plays::of(instance);
    let mut out = Vec::new();
    let (was, now) = (from.minecraft(horizon), to.minecraft(horizon));
    if let Some((id, name)) = from.mods_for() {
        let count = mod_files(&instance.home, id == "horizon");
        if count > 0 && !to.loads(id) {
            out.push(Unkept::Mods {
                count,
                made_for: name.into(),
            });
        } else if count > 0 && was != now {
            out.push(Unkept::ModsVersion {
                count,
                from: was.into(),
                to: now.into(),
            });
        }
    }
    let worlds = worlds_in(&instance.home);
    if worlds > 0 && was != now {
        out.push(Unkept::Worlds {
            count: worlds,
            from: was.into(),
            to: now.into(),
        });
    }
    out
}

fn mod_files(home: &Path, horizon: bool) -> usize {
    let count = |dir: &str, ext: &dyn Fn(&str) -> bool| {
        fs::read_dir(home.join(dir)).map_or(0, |d| {
            d.flatten()
                .filter(|e| e.path().is_file())
                .filter(|e| ext(&e.file_name().to_string_lossy()))
                .count()
        })
    };
    if horizon {
        count(crate::browser::java::MODS_DIR, &|n| n.ends_with(".hmod"))
            + count(crate::native_mods::INSTALLED, &|n| n.ends_with(".hmod"))
    } else {
        count("mods", &|n| {
            n.ends_with(".jar") || n.ends_with(".jar.disabled")
        })
    }
}

fn worlds_in(home: &Path) -> usize {
    fs::read_dir(home.join("saves")).map_or(0, |d| {
        d.flatten()
            .filter(|e| e.path().join("level.dat").is_file())
            .count()
    })
}

pub fn switch(query: &str, to: Plays) -> Result<Instance, String> {
    switch_in(&backend::game_home(), &backend::data_dir(), query, to)
}

pub(super) fn switch_in(
    game_home: &Path,
    data: &Path,
    query: &str,
    to: Plays,
) -> Result<Instance, String> {
    let instance = find_in(&list_in(game_home, data), query)?;
    if instance.kind != Kind::Own {
        return Err(format!("{} plays what it was made with.", instance.name));
    }
    edit_in(game_home, data, query, |m| match to {
        Plays::Horizon => {
            if let Some(java) = m.java.take() {
                m.java_kept = Some(java);
            }
        }
        Plays::Java { minecraft, loader } => {
            let mut java = m
                .java
                .take()
                .or_else(|| m.java_kept.take())
                .unwrap_or_default();
            java.minecraft = minecraft;
            java.loader = loader;
            m.java_kept = Some(java);
            m.java = None;
        }
    })
    }
        
