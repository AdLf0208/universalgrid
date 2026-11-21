//! Universal Grid for Horizon — first port, the wireless grid.
//!
//! One flat SDK package (mod API 0.2): the two items, their models, textures and
//! locales are the `assets/` and `data/` here, and the behaviour is the one
//! `impl Hooks` below. The rules themselves live in [`runtime`] with no game
//! access; [`support`] is the glue.
//!
//! What the item does is what the jar is for: bind it to a placed Refined
//! Storage grid, then use it from any distance to open that grid's 54-slot
//! network view and withdraw from or deposit into the network, at Refined
//! Storage's own wireless-grid costs. The universal grid-type selector is a
//! recorded gap, not a silent omission: see `notes.md`.
mod runtime;
mod support;

use mod_api::{
    self, ComponentTypesEvent, Flow, Hooks, HostSide, LevelTickPostEvent, MenuClickedEvent,
    MenuClosedEvent, RegisterCommandsEvent, Registrar, RegistrationContext, RightClickBlockEvent,
    RunModCommandEvent, ServerHost,
};

/// The mod holds no state of its own: the open views live in [`support`].
#[derive(Default)]
struct Mod;

#[mod_api::horizon_mod]
impl Hooks for Mod {
    /// Declare the two items, their Parts and the item energy capability.
    fn register(&self, registrar: &mut dyn Registrar, _context: &RegistrationContext) {
        support::register(registrar);
    }

    /// The two component types the items carry: the bound grid and the buffer.
    fn component_types(&self, _context: &RegistrationContext, event: &mut ComponentTypesEvent<'_>) {
        support::register_component_types(event);
    }

    /// Using the item on a Refined Storage grid binds it.
    fn right_click_block(&self, host: HostSide<'_>, event: &mut RightClickBlockEvent<'_>) -> Flow {
        support::on_right_click_block(host, event)
    }

    /// A click in the open grid view: withdraw from or deposit into the network.
    fn menu_clicked(&self, host: &mut dyn ServerHost, event: &mut MenuClickedEvent) {
        support::on_menu_clicked(host, event);
    }

    /// The view closed: forget it.
    fn menu_closed(&self, host: &mut dyn ServerHost, event: &mut MenuClosedEvent) {
        support::on_menu_closed(host, event);
    }

    /// Keep an open view in step with the network it looks at.
    fn level_tick_post(&self, host: HostSide<'_>, event: &mut LevelTickPostEvent) {
        support::on_level_tick_post(host, event);
    }

    /// `/universalgrid info|bind|charge`.
    fn register_commands(&self, _host: &mut dyn ServerHost, event: &mut RegisterCommandsEvent<'_>) {
        support::on_register_commands(event);
    }

    /// The bodies of `/universalgrid info|bind|charge`.
    fn run_mod_command(
        &self,
        host: &mut dyn ServerHost,
        event: &mut RunModCommandEvent<'_>,
    ) -> Flow {
        support::on_run_mod_command(host, event)
    }
}
