#![feature(proc_macro_hygiene)]

use smash::app::lua_bind::*;
use smash::app::sv_animcmd::*;
use smash::hash40;
use smash::lib::lua_const::*;
use smash::lua2cpp::L2CFighterCommon;
use smash::phx::{Hash40, Vector3f};
use smashline::*;

// Globale Zustände für Bayonetta
static mut CHARGE_FRAMES: i32 = 0;
static mut FREEZE_TIMER: i32 = 0;
static mut NAIR_PHASE_TIMER: i32 = 0;
static mut COUNTER_COOLDOWN: i32 = 0;

// Hilfsfunktion: Berechnet Slow-Dauer (mindestens 5 Sek. = 300 Frames + 3 Frames pro Gegner-%)
unsafe fn trigger_scaled_witch_time(boma: *mut smash::app::BattleObjectModuleAccessor) {
    if COUNTER_COOLDOWN > 0 {
        return;
    }
    COUNTER_COOLDOWN = 30; // Verhindert Mehrfach-Auslösung im selben Frame

    // Gegner-Prozentzahl auslesen (falls verfügbar)
    let mut enemy_percent: f32 = 0.0;
    let obj_id = AttackModule::get_attacker_id(boma, 0) as u32;
    if obj_id != 0x50000000 {
        let attacker_boma = smash::app::sv_battle_object::module_accessor(obj_id);
        if !attacker_boma.is_null() {
            enemy_percent = DamageModule::damage(attacker_boma, 0);
        }
    }

    // Basis: 300 Frames (5 Sek.) + 3 Frames pro Prozent des Gegners
    let extra_frames = (enemy_percent * 3.0) as i32;
    let total_frames = 300 + extra_frames;

    SlowModule::set_whole(boma, 10, total_frames);
    SoundModule::play_se(
        boma,
        Hash40::new("se_bayonetta_special_l02"),
        true,
        false,
        false,
        false,
        enSEType(0),
    );
}

// ============================================================================
// 1. FRAME-LOOP: Hitboxen, kein Endlag, unendlich Specials, Ausweich- & Nair-Zeitlupe
// ============================================================================
#[fighter_frame(agent = FIGHTER_KIND_BAYONETTA)]
fn bayonetta_god_frame(fighter: &mut L2CFighterCommon) {
    unsafe {
        let boma = fighter.module_accessor;
        let status_kind = StatusModule::status_kind(boma);
        let motion_frame = MotionModule::frame(boma);

        if COUNTER_COOLDOWN > 0 {
            COUNTER_COOLDOWN -= 1;
        }

        // Stärkere Attacken & um 35% vergrößerte Hitboxen
        AttackModule::set_power_mul_status(boma, 2.2);
        AttackModule::set_attack_scale(boma, 1.35, true);

        // Unendlich oft Side-B und Up-B in der Luft
        WorkModule::set_int(boma, 0, *FIGHTER_BAYONETTA_INSTANCE_WORK_ID_INT_SPECIAL_AIR_HI_COUNT);
        WorkModule::set_int(boma, 0, *FIGHTER_BAYONETTA_INSTANCE_WORK_ID_INT_SPECIAL_AIR_S_COUNT);
        WorkModule::off_flag(boma, *FIGHTER_BAYONETTA_INSTANCE_WORK_ID_FLAG_SPECIAL_AIR_HI_DISABLE);
        WorkModule::off_flag(boma, *FIGHTER_BAYONETTA_INSTANCE_WORK_ID_FLAG_SPECIAL_AIR_S_DISABLE);

        // Kein Endlag: Nach Treffer oder ab Frame 8 sofort abbrechbar (außer Nair-Phase & Down-B)
        let is_attacking = status_kind == *FIGHTER_STATUS_KIND_ATTACK
            || status_kind == *FIGHTER_STATUS_KIND_ATTACK_S3
            || status_kind == *FIGHTER_STATUS_KIND_ATTACK_HI3
            || status_kind == *FIGHTER_STATUS_KIND_ATTACK_LW3
            || status_kind == *FIGHTER_STATUS_KIND_ATTACK_S4
            || status_kind == *FIGHTER_STATUS_KIND_ATTACK_HI4
            || status_kind == *FIGHTER_STATUS_KIND_ATTACK_LW4
            || status_kind == *FIGHTER_STATUS_KIND_SPECIAL_N
            || status_kind == *FIGHTER_STATUS_KIND_SPECIAL_S
            || status_kind == *FIGHTER_STATUS_KIND_SPECIAL_HI;

        if is_attacking && (AttackModule::is_infliction_status(boma, *COLLISION_KIND_MASK_ALL) || motion_frame >= 8.0) {
            CancelModule::enable_cancel(boma);
        }

        // Hitboxen sofort aktivieren (ab Frame 1)
        if is_attacking && motion_frame < 2.0 {
            MotionModule::set_rate(boma, 3.0);
        } else if status_kind != *FIGHTER_STATUS_KIND_SPECIAL_LW {
            MotionModule::set_rate(boma, 1.0);
        }

        // ====================================================================
        // AUSWEICHROLLE / AIR-DODGE -> Automatische Witch Time (5s + % Bonus)
        // ====================================================================
        let is_dodging = status_kind == *FIGHTER_STATUS_KIND_ESCAPE
            || status_kind == *FIGHTER_STATUS_KIND_ESCAPE_F
            || status_kind == *FIGHTER_STATUS_KIND_ESCAPE_B
            || status_kind == *FIGHTER_STATUS_KIND_ESCAPE_AIR
            || status_kind == *FIGHTER_STATUS_KIND_ESCAPE_AIR_SLIDE;

        if is_dodging {
            // Macht die gesamte Ausweich-Animation durchlässig für gegnerische Angriffe
            HitModule::set_whole(boma, HitStatus(*HIT_STATUS_XLU), 0);

            // Wenn ein Gegner während der Rolle angreift/berührt -> Witch Time auslösen!
            if StopModule::is_damage(boma)
                || AttackModule::is_infliction(boma, *COLLISION_KIND_MASK_ALL)
                || CatchModule::is_catch(boma)
            {
                trigger_scaled_witch_time(boma);
            }
        }

        // ====================================================================
        // NEUTRAL AIR PHASEN-UNVERWUNDBARKEIT (2 Sekunden = 120 Frames)
        // ====================================================================
        if NAIR_PHASE_TIMER > 0 {
            NAIR_PHASE_TIMER -= 1;
            // Alle Schläge gehen komplett durch Bayonetta hindurch (Intangibility)
            HitModule::set_whole(boma, HitStatus(*HIT_STATUS_XLU), 0);

            // Wenn währenddessen ein Schlag durchgeht -> Gegner verlangsamen!
            if StopModule::is_damage(boma) || AttackModule::is_infliction(boma, *COLLISION_KIND_MASK_ALL) {
                trigger_scaled_witch_time(boma);
            }

            if NAIR_PHASE_TIMER == 0 && !is_dodging {
                HitModule::set_whole(boma, HitStatus(*HIT_STATUS_NORMAL), 0);
            }
        } else if !is_dodging {
            HitModule::set_whole(boma, HitStatus(*HIT_STATUS_NORMAL), 0);
        }

        // ====================================================================
        // FREEZE-TIMER (Stufe 3 von Unten-B: 30 Sekunden kompletter Freeze)
        // ====================================================================
        if FREEZE_TIMER > 0 {
            FREEZE_TIMER -= 1;
            AttackModule::set_reaction_mul(boma, 0.0);
            if FREEZE_TIMER == 0 {
                AttackModule::set_reaction_mul(boma, 1.5);
            }
        } else {
            AttackModule::set_reaction_mul(boma, 1.5);
        }
    }
}

// ============================================================================
// 2. NEUTRAL AIR (AttackAirN): Ersetzt Angriff durch 2 Sek. Phasen-Schild!
// ============================================================================
#[status_script(agent = "bayonetta", status = FIGHTER_STATUS_KIND_ATTACK_AIR, condition = LUA_SCRIPT_STATUS_FUNC_STATUS_MAIN)]
unsafe fn bayonetta_attack_air_main(fighter: &mut L2CFighterCommon) -> L2CValue {
    let boma = fighter.module_accessor;
    let stick_x = ControlModule::get_stick_x(boma).abs();
    let stick_y = ControlModule::get_stick_y(boma).abs();

    // Wenn der Stick neutral ist (Neutral Air!): 2 Sekunden Unverwundbarkeit aktivieren!
    if stick_x < 0.25 && stick_y < 0.25 {
        NAIR_PHASE_TIMER = 120; // 120 Frames = 2 Sekunden
        HitModule::set_whole(boma, HitStatus(*HIT_STATUS_XLU), 0);

        SoundModule::play_se(
            boma,
            Hash40::new("se_bayonetta_escape01"),
            true,
            false,
            false,
            false,
            enSEType(0),
        );

        // Kehrt sofort in den normalen Luftzustand zurück, während der 2s-Schutz aktiv bleibt!
        fighter.change_status(FIGHTER_STATUS_KIND_FALL.into(), false.into());
        return 0.into();
    }

    // Alle anderen Luft-Angriffe (Forward Air, Back Air, Up Air, Down Air) laufen normal!
    smashline::original_status(Main, fighter, *FIGHTER_STATUS_KIND_ATTACK_AIR)(fighter)
}

// ============================================================================
// 3. UNTEN-B (SpecialLw): Schweben + Aufladen (2s Slow / 30s Slow / 30s Freeze)
// ============================================================================
#[status_script(agent = "bayonetta", status = FIGHTER_STATUS_KIND_SPECIAL_LW, condition = LUA_SCRIPT_STATUS_FUNC_STATUS_MAIN)]
unsafe fn bayonetta_special_lw_main(fighter: &mut L2CFighterCommon) -> L2CValue {
    let boma = fighter.module_accessor;
    CHARGE_FRAMES = 0;

    MotionModule::change_motion(
        boma,
        Hash40::new("special_air_lw"),
        0.0,
        1.0,
        false,
        0.0,
        false,
        false,
    );

    KineticModule::unable_energy(boma, *FIGHTER_KINETIC_ENERGY_ID_GRAVITY);
    KineticModule::clear_speed_all(boma);

    fighter.sub_shift_status_main(L2CValue::Ptr(bayonetta_special_lw_loop as *const () as _))
}

unsafe extern "C" fn bayonetta_special_lw_loop(fighter: &mut L2CFighterCommon) -> L2CValue {
    let boma = fighter.module_accessor;

    if ControlModule::check_button_on(boma, *CONTROL_PAD_BUTTON_SPECIAL) {
        CHARGE_FRAMES += 1;
        KineticModule::clear_speed_all(boma);

        if CHARGE_FRAMES == 300 || CHARGE_FRAMES == 600 {
            SoundModule::play_se(
                boma,
                Hash40::new("se_bayonetta_special_l01"),
                true,
                false,
                false,
                false,
                enSEType(0),
            );
            EffectModule::req_follow(
                boma,
                Hash40::new("bayonetta_witchtime_flash"),
                Hash40::new("top"),
                &Vector3f { x: 0.0, y: 10.0, z: 0.0 },
                &Vector3f { x: 0.0, y: 0.0, z: 0.0 },
                1.5,
                true,
                0,
                0,
                0,
                0,
                0,
true,
true,
);
}
return 0.into();
}
if CHARGE_FRAMES >= 600 {
SlowModule::set_whole(boma, 30, 1800);
FREEZE_TIMER = 1800;
} else if CHARGE_FRAMES >= 300 {
SlowModule::set_whole(boma, 10, 1800);
FREEZE_TIMER = 0;
} else {
SlowModule::set_whole(boma, 8, 120);
FREEZE_TIMER = 0;
}
SoundModule::play_se(
boma,
Hash40::new("se_bayonetta_special_l02"),
true,
false,
false,
false,
enSEType(0),
);
KineticModule::enable_energy(boma, *FIGHTER_KINETIC_ENERGY_ID_GRAVITY);
if fighter.global_table[0x16].get_i32() == *SITUATION_KIND_GROUND {
fighter.change_status(FIGHTER_STATUS_KIND_WAIT.into(), false.into());
} else {
fighter.change_status(FIGHTER_STATUS_KIND_FALL.into(), false.into());
}
0.into()
}
#[skyline::main(name = "bayonetta_custom_god")]
pub fn main() {
smashline::install!(
bayonetta_god_frame,
bayonetta_attack_air_main,
bayonetta_special_lw_main
);
}
