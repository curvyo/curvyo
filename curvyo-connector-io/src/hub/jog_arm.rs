//! The arm of the connector's input hook, as the hub takes it: `ArmJog`, `DisarmJog`, `GetJogArm`,
//! the disarm when the hook's connection ends, and the hook's token (`specs/3q0n` S6-C3 to S6-C7,
//! ADR 2sak decisions 2, 5, 6).

use std::time::Instant;

use curvyo_connector_core::{
    ArmChange, ErrorCode, Event, HookDisarmCause, InputConfig, Message, Peer, arm_change,
};
use time::OffsetDateTime;

use super::locks::Origin;
use super::{Hub, Refused};
use crate::admin_log::AdminEvent;
use crate::connector::common::locked;
use crate::hooks::HookFolders;
use crate::token::Token;

fn error(code: ErrorCode, text: &str) -> Message {
    Message::Error {
        code,
        message: text.to_owned(),
    }
}

impl Hub {
    /// `ArmJog`, `DisarmJog` or `GetJogArm` from `peer`: the answer is `JogArm` or an `Error`.
    /// Every accepted call is one `admin.log` line.
    pub fn jog_arm(&self, change: ArmChange, peer: &Peer, origin: Origin, now: Instant) -> Message {
        let mut inner = self.lock();
        let role = self.role_of(peer);
        if let Err(code) = arm_change(change, role, origin.kind, origin.local) {
            return match code {
                ErrorCode::ArmLocalOnly => error(
                    code,
                    "The jog device is armed only at the connector's host: run `curvyoctl jog \
                     arm` there.",
                ),
                other => super::Refused::fixed(other).message(),
            };
        }
        self.turn(&mut inner, &[], now);
        let at = self.at(now);
        self.apply(&mut inner, Event::Clock(at), now, &mut Vec::new());
        let (event, log) = match change {
            ArmChange::Arm => (
                Some(Event::HookArm {
                    by: peer.name.clone(),
                }),
                AdminEvent::JogArmed,
            ),
            ArmChange::Disarm => (
                Some(Event::HookDisarm(HookDisarmCause::Command)),
                AdminEvent::JogDisarmed {
                    cause: HookDisarmCause::Command.word().to_owned(),
                },
            ),
            ArmChange::Status => (None, AdminEvent::JogArmStatus),
        };
        if let Some(event) = event {
            self.apply(&mut inner, event, now, &mut Vec::new());
        }
        self.common.append_admin(&peer.name, &log);
        inner.machine.jog_arm()
    }

    /// The input hook's connection ended (the device was unplugged or the program stopped): a jog
    /// it runs is cancelled with `0x85` and it is disarmed (S6-C5).
    pub fn hook_gone(&self, now: Instant) {
        let mut inner = self.lock();
        self.turn(&mut inner, &[], now);
        let event = Event::HookDisarm(HookDisarmCause::DeviceGone);
        self.apply(&mut inner, event, now, &mut Vec::new());
    }

    /// The configured input hook, when there is one.
    #[must_use]
    pub fn input_config(&self) -> Option<InputConfig> {
        self.lock().setup.as_ref()?.inputs.first().cloned()
    }

    /// Mints a fresh token for the input hook `input` (the old one stops working): the client
    /// `hook-<id>` is recorded with it, an owner unless its record says otherwise. The token is
    /// given to the hook on its stdin and never stored.
    #[must_use]
    pub fn mint_input_token(&self, input: &InputConfig) -> Option<String> {
        let token = Token::generate()?;
        let _one_at_a_time = self.common.access();
        self.common
            .clients
            .mint_hook(
                &input.id,
                &input.client_name(),
                &token.sha256_hex(),
                OffsetDateTime::now_utc(),
            )
            .ok()?;
        *locked(&self.hook) = Some(input.client_name());
        Some(token.to_hex().to_string())
    }

    /// Whether the input hook called `client` got its token for this machine.
    pub(crate) fn is_jogged_by(&self, client: &str) -> bool {
        locked(&self.hook).as_deref() == Some(client)
    }

    /// Removes the input hook's client: its token stops working at once.
    pub fn revoke_input(&self, input: &InputConfig) {
        let _one_at_a_time = self.common.access();
        let _ = self.common.clients.remove(&input.client_name());
    }

    /// The machine has the input hook `input` no more: its client goes with it, unless the
    /// configuration gives the hook to another machine, whose fresh token replaces this one.
    pub(super) fn forget_input(&self, input: &InputConfig) {
        *locked(&self.hook) = None;
        let elsewhere = self.common.config().is_some_and(|config| {
            let mut all = config.machines.iter().flat_map(|m| &m.inputs);
            all.any(|other| other.id == input.id)
        });
        if !elsewhere {
            self.revoke_input(input);
        }
    }

    /// The input hooks an `ApplyConfig` names, checked in the hook folders like add-ons.
    pub(super) fn check_input_hooks(
        folders: &HookFolders,
        inputs: &[InputConfig],
    ) -> Result<(), Refused> {
        for (index, input) in inputs.iter().enumerate() {
            if let Err(unusable) = folders.resolve(&input.hook) {
                return Err(Refused {
                    code: ErrorCode::InvalidConfig,
                    text: format!(
                        "inputs[{index}].hook: {} is not installed or not safe ({})",
                        input.hook,
                        unusable.cause()
                    ),
                });
            }
        }
        Ok(())
    }

    /// After an accepted configuration: an added input hook gets one `admin.log` line, a removed
    /// one loses its client (the hook's token stops working at once).
    pub(super) fn inputs_changed(&self, (old, new): (&[InputConfig], &[InputConfig]), by: &str) {
        for input in new.iter().filter(|i| !old.contains(i)) {
            let event = AdminEvent::InputHookAdded {
                id: input.id.clone(),
                client: input.client_name(),
            };
            self.common.append_admin(by, &event);
        }
        for input in old.iter().filter(|i| !new.iter().any(|n| n.id == i.id)) {
            self.forget_input(input);
        }
    }
}
