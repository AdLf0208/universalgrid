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
//! Storage's own wireless-grid costs. The grid-type selector is a documented
//! partial: the switch key opens it, the wireless entry opens, and the other
//! two entries name the parent items this pack does not ship. See `notes.md`.
mod runtime;
mod support;

use mod_api::{
    self, ClientTickPostEvent, ComponentTypesEvent, Flow, Hooks, HostSide, LevelTickPostEvent,
    MenuClickedEvent, MenuClosedEvent, RegisterCommandsEvent, Registrar, RegistrationContext,
    RightClickBlockEvent, RunModCommandEvent, ScreenMouseButtonPressedPreEvent,
    ScreenRenderPostEvent, ServerHost,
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

    /// The item model property the carried models select on: active when the
    /// stack is bound, inactive otherwise.
    fn item_model_property(
        &self,
        _host: &dyn mod_api::ClientHost,
        event: &mut mod_api::ItemModelPropertyEvent<'_>,
    ) {
        support::on_item_model_property(event);
    }

    /// Both items are listed in the parent's creative tab.
    fn build_creative_mode_tab_contents(
        &self,
        _host: &mut dyn mod_api::ClientHost,
        event: &mut mod_api::BuildCreativeModeTabContentsEvent<'_>,
    ) {
        support::on_build_creative_mode_tab_contents(event);
    }

    /// The open key's press, on the client: it asks the server to open the
    /// held grid's view (the stack is the server's). The switch key opens this
    /// mod's own type selector there, and sends a recorded choice.
    fn client_tick_post(
        &self,
        host: &mut dyn mod_api::ClientHost,
        _event: &mut ClientTickPostEvent,
    ) {
        support::on_client_tick_post(host);
    }

    /// The selector's entries, drawn over this mod's own screen.
    fn screen_render_post(
        &self,
        host: &dyn mod_api::ClientHost,
        event: &mut ScreenRenderPostEvent<'_>,
    ) {
        support::on_screen_render_post(host, event);
    }

    /// A click on the selector records the entry it hit.
    fn screen_mouse_button_pressed_pre(
        &self,
        host: &dyn mod_api::ClientHost,
        event: &mut ScreenMouseButtonPressedPreEvent<'_>,
    ) -> Flow {
        support::on_screen_mouse_button_pressed_pre(host, event)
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
