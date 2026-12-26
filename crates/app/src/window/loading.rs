//! Starts map loads and swaps in the finished session.

use redlink_engine::SkillLevel;
use web_time::Instant;
#[cfg(not(target_arch = "wasm32"))]
use winit::event_loop::{ActiveEventLoop, ControlFlow};

use super::{WindowLoop, platform_error};
use crate::AppError;
use crate::startup::Startup;
use crate::timing::StartupPhases;

#[cfg(not(target_arch = "wasm32"))]
use super::{StartupMessage, StartupResult};
#[cfg(not(target_arch = "wasm32"))]
use std::time::Duration;
#[cfg(not(target_arch = "wasm32"))]
use tracing::{info, warn};

#[cfg(target_arch = "wasm32")]
use std::{rc::Rc, sync::Arc};

#[cfg(target_arch = "wasm32")]
impl WindowLoop {
    pub(super) fn start_campaign_transition(
        &mut self,
        transition: crate::session::CampaignTransition,
    ) -> Result<(), AppError> {
        let Some(session) = self.session.as_mut() else { return Ok(()) };
        if transition.show_loading_message {
            session.session.show_map_loading_message(transition.map);
        }
        session.begin_campaign_loading();
        session.carried_did_secret = transition.did_secret;
        let mut phases = StartupPhases::new(Instant::now());
        let startup = crate::startup::load_campaign_scene(
            transition,
            &mut phases,
            &mut |_| {},
        )?;
        session.finish_loading(
            Some(Startup::Level(Box::new(startup))),
            self.flags,
            &mut phases,
        )?;
        session.window.request_redraw();
        Ok(())
    }
}

/// A short load can switch directly to its destination. A developer
/// minimum explicitly asks to see the artwork, even on a fast load.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn artwork_wait(
    start: Instant,
    now: Instant,
    minimum_seconds: u16,
    ready: bool,
) -> Option<ControlFlow> {
    let deadline = start + Duration::from_millis(150);
    if minimum_seconds == 0 && now < deadline {
        Some(ControlFlow::WaitUntil(deadline))
    } else if !ready {
        Some(ControlFlow::Wait)
    } else {
        None
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl WindowLoop {
    pub(super) fn start_campaign_transition(
        &mut self,
        transition: crate::session::CampaignTransition,
    ) -> Result<(), AppError> {
        let Some(sender) = self.load_sender.as_ref().cloned() else {
            return Ok(());
        };
        let Some(proxy) = self.proxy.as_ref().cloned() else {
            return Ok(());
        };
        let Some(session) = self.session.as_mut() else { return Ok(()) };
        if transition.show_loading_message {
            session.session.show_map_loading_message(transition.map);
        }
        session.begin_campaign_loading();
        session.carried_did_secret = transition.did_secret;
        session.window.request_redraw();
        info!(map = %transition.map.as_str(), "starting campaign map load");
        let mut phases = StartupPhases::new(Instant::now());
        let status_sender = sender.clone();
        let status_proxy = proxy.clone();
        std::thread::Builder::new()
            .name("redlink-campaign-map".to_owned())
            .spawn(move || {
                let mut emit_status = |status| {
                    info!(stage = status, "campaign map loading stage");
                    let _ = status_sender.send(StartupMessage::Status(status));
                    let _ = status_proxy.send_event(());
                };
                let result = crate::startup::load_campaign_scene(
                    transition,
                    &mut phases,
                    &mut emit_status,
                )
                .map(|startup| {
                    Box::new((Some(Startup::Level(Box::new(startup))), phases))
                })
                .map_err(Box::new);
                let _ = sender.send(StartupMessage::Finished(result));
                let _ = proxy.send_event(());
            })
            .map_err(|error| {
                platform_error("start the campaign map loader", error)
            })?;
        Ok(())
    }

    /// Do not upload or present a loading frame while the worker may
    /// finish quickly. A result event wakes the loop before the deadline
    /// and drops the pending art with its loading screen.
    pub(super) fn wait_for_loading_art(
        &mut self,
        event_loop: &ActiveEventLoop,
    ) -> bool {
        let Some(session) = self.session.as_mut() else { return false };
        let Some(loading) = session.loading.as_mut() else { return false };
        if loading.composed() {
            return false;
        }
        let Some(start) = session.loading_started_at else { return false };
        if let Some(wait) = artwork_wait(
            start,
            Instant::now(),
            self.loading_screen_min_seconds,
            loading.pending.is_some(),
        ) {
            // A completed load held by the developer minimum has its own timer.
            if self.pending_load_result.is_some() {
                return false;
            }
            event_loop.set_control_flow(wait);
            return true;
        }
        let Some(art) = loading.pending.take() else { return false };
        if let Err(error) = loading.set_composition(&mut session.renderer, art)
        {
            if session.loading_for_new_game {
                warn!(%error, "could not update the new-game loading screen");
                session.cancel_new_game_loading();
            } else {
                self.error = Some(error);
                event_loop.exit();
            }
            return true;
        }
        false
    }

    pub(super) fn defer_load_result(
        &mut self,
        result: StartupResult,
    ) -> Result<(), StartupResult> {
        if result.is_err() || self.loading_screen_min_seconds == 0 {
            return Err(result);
        }
        let Some(started_at) = self
            .session
            .as_ref()
            .and_then(|session| session.loading_started_at)
        else {
            return Err(result);
        };
        let minimum =
            Duration::from_secs(u64::from(self.loading_screen_min_seconds));
        let deadline = started_at + minimum;
        if deadline <= Instant::now() {
            return Err(result);
        }
        self.pending_load_result = Some((deadline, result));
        if let Some(session) = self.session.as_ref() {
            session.window.request_redraw();
        }
        Ok(())
    }

    pub(super) fn finish_load_result(
        &mut self,
        event_loop: &ActiveEventLoop,
        result: StartupResult,
    ) {
        match result {
            Ok(startup) => {
                let (startup, mut phases) = *startup;
                if let Some(session) = self.session.as_mut()
                    && let Err(error) =
                        session.finish_loading(startup, self.flags, &mut phases)
                {
                    if session.loading_for_new_game {
                        warn!(%error, "could not finish loading the selected new game");
                        session.cancel_loading(&error);
                        return;
                    }
                    self.error = Some(error);
                    event_loop.exit();
                    return;
                }
            }
            Err(error) => {
                if let Some(session) = self.session.as_mut()
                    && session.loading_for_new_game
                {
                    warn!(%error, "could not start the selected game");
                    session.cancel_loading(&error);
                    return;
                }
                self.error = Some(*error);
                event_loop.exit();
                return;
            }
        }
        if let Some(session) = self.session.as_ref() {
            session.window.request_redraw();
        }
    }

    pub(super) fn start_loader(&mut self, mut phases: StartupPhases) {
        let Some(loader) = self.loader.take() else {
            return;
        };
        let Some(sender) = self.load_sender.as_ref().cloned() else {
            return;
        };
        let Some(proxy) = self.proxy.as_ref().cloned() else {
            return;
        };
        let artwork_sender = sender.clone();
        let artwork_proxy = proxy.clone();
        let result = std::thread::Builder::new()
            .name("redlink-startup".to_owned())
            .spawn(move || {
                let mut emit_composition = |composition| {
                    let _ = artwork_sender
                        .send(StartupMessage::Composition(composition));
                    let _ = artwork_proxy.send_event(());
                };
                let mut emit_status = |status| {
                    info!(stage = status, "startup loading stage");
                    let _ = artwork_sender.send(StartupMessage::Status(status));
                    let _ = artwork_proxy.send_event(());
                };
                let result = loader(
                    &mut phases,
                    &mut emit_composition,
                    &mut emit_status,
                )
                .map(|startup| Box::new((startup, phases)))
                .map_err(Box::new);
                let _ = sender.send(StartupMessage::Finished(result));
                let _ = proxy.send_event(());
            });
        if let Err(error) = result {
            self.error =
                Some(platform_error("start the WAD loading worker", error));
        }
    }

    pub(super) fn start_new_game_loader(
        &mut self,
        episode: Option<u8>,
        skill: SkillLevel,
    ) -> Result<(), AppError> {
        let Some(mut request) = self.new_game_request.clone() else {
            return Ok(());
        };
        request.warp = crate::startup::new_game_warp(episode);
        request.skill = Some(skill.number());
        request.load_game = None;
        let Some(sender) = self.load_sender.as_ref().cloned() else {
            return Ok(());
        };
        let Some(proxy) = self.proxy.as_ref().cloned() else {
            return Ok(());
        };
        let Some(session) = self.session.as_mut() else {
            return Ok(());
        };
        let composed = session.begin_loading(episode)?;
        let mut phases = StartupPhases::new(Instant::now());
        let artwork_sender = sender.clone();
        let artwork_proxy = proxy.clone();
        std::thread::Builder::new()
            .name("redlink-new-game".to_owned())
            .spawn(move || {
                let mut emit_composition = |composition| {
                    if composed {
                        return;
                    }
                    let _ = artwork_sender
                        .send(StartupMessage::Composition(composition));
                    let _ = artwork_proxy.send_event(());
                };
                let mut emit_status = |status| {
                    info!(stage = status, "startup loading stage");
                    let _ = artwork_sender.send(StartupMessage::Status(status));
                    let _ = artwork_proxy.send_event(());
                };
                let result = crate::startup::load_startup_scene(
                    &request,
                    &mut phases,
                    &mut emit_composition,
                    &mut emit_status,
                )
                .map(|startup| Box::new((startup, phases)))
                .map_err(Box::new);
                let _ = sender.send(StartupMessage::Finished(result));
                let _ = proxy.send_event(());
            })
            .map_err(|error| {
                platform_error("start the new-game loader", error)
            })?;
        Ok(())
    }
}

#[cfg(target_arch = "wasm32")]
impl WindowLoop {
    pub(super) fn start_new_game_loader(
        &mut self,
        episode: Option<u8>,
        skill: SkillLevel,
    ) -> Result<(), AppError> {
        let proxy = self.proxy.as_ref().cloned().ok_or_else(|| {
            platform_error(
                "schedule the new-game load",
                "event loop proxy is unavailable",
            )
        })?;
        let Some(session) = self.session.as_mut() else {
            return Err(platform_error(
                "start the new game",
                "window session is unavailable",
            ));
        };
        session.begin_loading(episode)?;
        session.window.request_redraw();

        let resources = Arc::clone(&self.resources);
        let result_cell = Rc::clone(&self.new_game_result);
        wasm_bindgen_futures::spawn_local(async move {
            // Let the browser present the loading screen before map decoding
            // runs on its single UI thread.
            crate::web::next_animation_frame().await;
            crate::web::next_animation_frame().await;
            let mut phases = StartupPhases::new(Instant::now());
            let result = crate::startup::load_new_game_from_resources(
                &resources,
                episode,
                skill,
                &mut phases,
            )
            .map(|startup| (startup, phases));
            *result_cell.borrow_mut() = Some(result);
            let _ = proxy.send_event(());
        });
        Ok(())
    }
}
