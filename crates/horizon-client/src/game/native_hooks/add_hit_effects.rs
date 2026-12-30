use super::*;
use horizon_core::{geometry::Direction, position::BlockPos};

impl Game<'_> {
    /// Whether a block part drew the crumb of the face `face` being mined itself
    /// (`IClientBlockExtensions.addHitEffects`), so vanilla's stays out.
    pub(in crate::game) fn block_hit_effects_handled(
        &mut self,
        state: BlockStateId,
        pos: [i32; 3],
        face: [i32; 3],
    ) -> bool {
        let mut cancel = false;
        if mod_api::__private::has_scoped_hook(mod_api::HookId::AddHitEffects)
            && let Some(face) = Direction::ALL.into_iter().find(|d| d.normal() == face)
        {
            self.native_add_hit_effects(super::fire::AddHitEffectsCall {
                state,
                pos: BlockPos::new(pos[0], pos[1], pos[2]),
                face,
                cancel: &mut cancel,
            });
        }
        if !cancel
            && mod_api::__private::listened(mod_api::HookId::BlockHitParticles)
            && let Some(face) = Direction::ALL.into_iter().find(|d| d.normal() == face)
        {
            self.native_block_hit_particles(super::fire::BlockHitParticlesCall {
                state,
                pos: BlockPos::new(pos[0], pos[1], pos[2]),
                face,
                cancel: &mut cancel,
            });
        }
        cancel
    }

    /// Whether a block part drew a broken block's burst itself
    /// (`IClientBlockExtensions.addDestroyEffects`), so vanilla's stays out.
    pub(in crate::game) fn block_destroy_effects_handled(
        &mut self,
        state: BlockStateId,
        pos: [i32; 3],
    ) -> bool {
        let mut cancel = false;
        if mod_api::__private::has_scoped_hook(mod_api::HookId::AddDestroyEffects) {
            self.native_add_destroy_effects(super::fire::AddDestroyEffectsCall {
                state,
                pos: BlockPos::new(pos[0], pos[1], pos[2]),
                cancel: &mut cancel,
            });
        }
        if !cancel && mod_api::__private::listened(mod_api::HookId::BlockDestroyParticles) {
            self.native_block_destroy_particles(super::fire::BlockDestroyParticlesCall {
                state,
                pos: BlockPos::new(pos[0], pos[1], pos[2]),
                cancel: &mut cancel,
            });
        }
        cancel
    }

    /// Any block's crumb, for the mods that listen (`addBreakingBlockEffect`).
    pub(in crate::game) fn native_block_hit_particles(
        &mut self,
        call: super::fire::BlockHitParticlesCall<'_>,
    ) {
        self.fire_block_hit_particles(call);
    }

    /// Any block's burst, for the mods that listen (`addDestroyBlockEffect`).
    pub(in crate::game) fn native_block_destroy_particles(
        &mut self,
        call: super::fire::BlockDestroyParticlesCall<'_>,
    ) {
        self.fire_block_destroy_particles(call);
    }

    pub(in crate::game) fn native_add_hit_effects(
        &mut self,
        call: super::fire::AddHitEffectsCall<'_>,
    ) {
        self.fire_add_hit_effects(call);
    }

    pub(in crate::game) fn native_add_destroy_effects(
        &mut self,
        call: super::fire::AddDestroyEffectsCall<'_>,
    ) {
        self.fire_add_destroy_effects(call);
    }
}
