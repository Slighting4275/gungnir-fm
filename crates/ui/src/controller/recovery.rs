//! Recovery of a tab's initial location until its first usable listing.
use super::{Config, Controller, Event, Msg, Tab};
use crate::session;
use core_vfs::{BackendKind, ListSummary, VfsError, VfsRegistry, VfsResult, VfsUri};

/// The first usable listing completes startup. A typed path must never be
/// replaced by Home just because a filesystem is slow.
pub(super) enum Startup {
    Saved,
    Argument(std::path::PathBuf),
    Explicit,
}

impl Startup {
    pub(super) fn explicit(arg: &crate::session::LaunchArgument) -> Option<Self> {
        arg.location
            .to_local_path()
            .map(|path| Self::Argument(arg.relative.clone().unwrap_or(path)))
            .or_else(|| (arg.location.scheme() == core_vfs::Scheme::Gungnir).then_some(Self::Explicit))
    }

    pub(super) fn for_location(uri: &VfsUri, home: &VfsUri, registry: &core_vfs::VfsRegistry) -> Option<Self> {
        let local = uri.scheme() == core_vfs::Scheme::File
            || (uri.scheme() == core_vfs::Scheme::Gungnir
                && matches!(uri.authority(), "" | "localhost")
                && registry.resolve(uri).is_ok_and(|p| p.kind() == BackendKind::GungnirLive));
        (local && uri != home).then_some(Self::Saved)
    }
}

// Called on a blocking worker. Preserve relative symlink semantics and the
// file manager's case-insensitive filename lookup for desktop launchers.
fn resolve_argument(mut path: std::path::PathBuf, requested: VfsUri) -> VfsResult<(VfsUri, Option<String>)> {
    if path.is_relative() {
        path = std::fs::canonicalize(&path).unwrap_or_else(|_| std::path::PathBuf::from(requested.path()));
    }
    let location = VfsUri::from_local_path(&path)?;
    let Some(parent) = path.parent() else { return Ok((location, None)) };
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else { return Ok((location, None)) };
    let selected = match path.metadata() {
        Ok(meta) if meta.is_file() => Some(name.to_owned()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let wanted = name.to_lowercase();
            std::fs::read_dir(parent).ok().and_then(|mut entries| {
                entries.find_map(|entry| {
                    let actual = entry.ok()?.file_name().into_string().ok()?;
                    (actual.to_lowercase() == wanted).then_some(actual)
                })
            })
        }
        _ => None,
    };
    if selected.is_some() { Ok((VfsUri::from_local_path(parent)?, selected)) } else { Ok((location, None)) }
}

pub(super) fn initial_tabs(
    cfg: &Config,
    registry: &VfsRegistry,
    pane: usize,
    state: Option<&session::PaneTabsState>,
    default: &VfsUri,
    next_id: &mut u64,
) -> Vec<Tab> {
    let mut new_tab = |location, startup| {
        let mut tab = Tab::new(*next_id, location);
        *next_id += 1;
        tab.startup = startup;
        tab
    };
    if let Some(arg) = &cfg.explicit_locations[pane] {
        return vec![new_tab(arg.location.clone(), Startup::explicit(arg))];
    }
    let paths = state.map(|p| p.get_paths()).unwrap_or_default();
    if paths.is_empty() {
        return vec![new_tab(default.clone(), None)];
    }
    paths
        .into_iter()
        .map(|path| {
            let uri = session::saved_location(&path, &cfg.home);
            let startup = Startup::for_location(&uri, &cfg.home, registry);
            new_tab(uri, startup)
        })
        .collect()
}

impl Tab {
    pub(super) fn needs_load(&self) -> bool {
        !self.loading && (self.load_gen == 0 || self.startup.is_some())
    }

    fn awaiting_startup(&self, generation: u64) -> bool {
        self.loading && self.startup.is_some() && self.load_gen == generation
    }

    pub(super) fn first_listing(&mut self) {
        self.startup = None;
    }
}

impl Controller {
    /// Reserve exactly one generation for either argument resolution or enumeration.
    /// A failed provider lookup never reaches this transition.
    pub(super) fn begin_listing(&mut self, pane: usize, location: &VfsUri) -> bool {
        let t = self.panes[pane].tab_mut();
        if *location != t.location {
            t.startup = None;
        } else if t.startup.is_some() && t.loading {
            return false;
        }
        t.load_gen += 1;
        t.loading = true;
        if t.startup.is_some() {
            let tab = t.id;
            let generation = t.load_gen;
            let tx = self.tx.clone();
            tokio::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                let _ = tx.send(Msg::Ev(Event::StartupTimeout { tab, generation })).await;
            });
            if let Some(Startup::Argument(path)) = &t.startup {
                let path = path.clone();
                let location = location.clone();
                let tx = self.tx.clone();
                tokio::spawn(async move {
                    let result = tokio::task::spawn_blocking(move || resolve_argument(path, location))
                        .await
                        .unwrap_or_else(|e| Err(VfsError::Transport(e.to_string())));
                    let _ = tx.send(Msg::Ev(Event::ArgumentResolved { tab, generation, result })).await;
                });
                self.publish_rows(pane, Some(tab), Vec::new());
                self.push_pane(pane);
                self.push_status();
                return false;
            }
        }
        true
    }

    pub(super) fn finish_startup(&mut self, pane: usize, ti: usize, result: &VfsResult<ListSummary>) -> bool {
        let tab = &mut self.panes[pane].tabs[ti];
        if tab.startup.is_some()
            && let Err(error) = result
        {
            self.fail_startup(pane, ti, error);
            return true;
        }
        tab.first_listing();
        false
    }

    fn fail_startup(&mut self, pane: usize, ti: usize, error: &VfsError) {
        let active = self.panes[pane].active == ti;
        let t = &mut self.panes[pane].tabs[ti];
        t.stop_listing();
        if !active {
            // A hidden tab retries on selection. Never save Home over it.
            self.push_pane(pane);
            return;
        }
        let mut message = format!("{}: {error}", t.location);
        if matches!(t.startup.take(), Some(Startup::Saved))
            && !matches!(error, VfsError::Transport(_) | VfsError::Cancelled)
        {
            message.push_str(". Opened Home instead.");
            self.load(pane, self.cfg.home.clone(), false);
            self.push_places();
            self.trigger_save_session();
        } else {
            t.error.clone_from(&message);
            self.push_pane(pane);
        }
        eprintln!("gungnir-fm: {message}");
        self.say(message, true);
    }

    pub(super) fn on_startup_timeout(&mut self, tab: u64, generation: u64) {
        let Some((pane, ti)) = self.tab_position(tab) else { return };
        if self.panes[pane].tabs[ti].awaiting_startup(generation) {
            self.fail_startup(pane, ti, &VfsError::Timeout);
        }
    }

    pub(super) fn on_argument_resolved(
        &mut self,
        tab: u64,
        generation: u64,
        result: VfsResult<(VfsUri, Option<String>)>,
    ) {
        let Some((pane, ti)) = self.tab_position(tab) else { return };
        let active = self.panes[pane].active == ti;
        let t = &mut self.panes[pane].tabs[ti];
        if !t.awaiting_startup(generation) || !matches!(t.startup, Some(Startup::Argument(_))) {
            return;
        }
        let (location, selected) = match result {
            Ok(resolved) => resolved,
            Err(e) => return self.fail_startup(pane, ti, &e),
        };
        t.loading = false;
        t.startup = Some(Startup::Explicit);
        t.location = location.clone();
        if let Some(name) = selected {
            t.pending_select = Some(name.clone());
            t.selected = [name].into();
        }
        if active {
            self.load(pane, location, false);
            self.push_places();
        }
        self.trigger_save_session();
    }
}

#[cfg(test)]
mod startup_tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn stopping_a_hidden_restore_rejects_its_old_deadline_after_reselection() -> VfsResult<()> {
        let mut tab = Tab::new(1, VfsUri::parse("/saved")?);
        tab.startup = Some(Startup::Saved);
        tab.loading = true;
        tab.load_gen = 1;
        let old = tab.load_gen;
        tab.stop_listing();
        assert!(tab.needs_load());
        tab.loading = true;
        assert!(!tab.awaiting_startup(old));
        assert!(tab.awaiting_startup(tab.load_gen));
        tab.startup = None;
        assert!(!tab.awaiting_startup(tab.load_gen));
        Ok(())
    }

    #[test]
    fn saved_local_gungnir_paths_recover_only_with_the_live_provider() -> VfsResult<()> {
        let mut registry = VfsRegistry::new();
        let home = VfsUri::parse("/")?;
        registry.register(Arc::new(backends::MockGungnirBackend::default()));
        let local = VfsUri::parse("gungnir:///folder")?;
        assert!(Startup::for_location(&local, &home, &registry).is_none());
        registry.register_front(Arc::new(backends::GungnirVfsBackend::new("unused".into())));
        for authority in ["", "localhost"] {
            let uri = VfsUri::gungnir(authority, "/folder")?;
            assert!(matches!(Startup::for_location(&uri, &home, &registry), Some(Startup::Saved)));
            assert!(matches!(
                Startup::explicit(&crate::session::LaunchArgument::parse(&uri.to_uri_string())?),
                Some(Startup::Explicit)
            ));
        }
        Ok(())
    }
}
