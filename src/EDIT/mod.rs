use {
    smash::{
        lua2cpp::*,
        phx::*,
        app::{sv_animcmd::*, lua_bind::*, *},
        lib::{lua_const::*, L2CValue, L2CAgent},
        hash40
    },
    smash_script::*,
    smashline::{*, Priority::*}
};

static mut LUIGI_DAIR_DIVING: [bool; 8] = [false; 8];
static mut LUIGI_DAIR_TIMER: [i32; 8] = [0; 8];

unsafe extern "C" fn luigi_frame(fighter: &mut L2CFighterCommon) {
    unsafe {
        let entry_id = WorkModule::get_int(fighter.module_accessor, *FIGHTER_INSTANCE_WORK_ID_INT_ENTRY_ID) as usize;
        if entry_id >= 8 {
            return;
        }
        let status_kind = StatusModule::status_kind(fighter.module_accessor);
        let motion_kind = MotionModule::motion_kind(fighter.module_accessor);
        let is_air = StatusModule::situation_kind(fighter.module_accessor) == *SITUATION_KIND_AIR;

        // --- 1. GARANTIERTE ULTRA-MISFIRE SIDE-B ---
        if status_kind == *FIGHTER_STATUS_KIND_SPECIAL_S
            || status_kind == *FIGHTER_LUIGI_STATUS_KIND_SPECIAL_S_CHARGE
            || status_kind == *FIGHTER_LUIGI_STATUS_KIND_SPECIAL_S_RAM
        {
            WorkModule::on_flag(fighter.module_accessor, *FIGHTER_LUIGI_STATUS_SPECIAL_S_WORK_INT_MISHIT_FLAG);
        }

        // --- 2. STURZFLUG-DOWN-AIR (Meteor + Abpraller bei Treffer) ---
        if status_kind == *FIGHTER_STATUS_KIND_ATTACK_AIR && motion_kind == hash40("attack_air_lw") {
            LUIGI_DAIR_DIVING[entry_id] = true;
            LUIGI_DAIR_TIMER[entry_id] += 1;

            if LUIGI_DAIR_TIMER[entry_id] >= 3 && is_air {
                KineticModule::clear_speed_all(fighter.module_accessor);
                KineticModule::add_speed(fighter.module_accessor, &Vector3f { x: 0.0, y: -3.4, z: 0.0 });

                if LUIGI_DAIR_TIMER[entry_id] % 2 == 0 {
                    macros::EFFECT(fighter, Hash40::new("sys_flame"), Hash40::new("top"), 0, 4, 0, 0, 0, 0, 1.1, 0, 0, 0, 0, 0, 0, true);
                }

                macros::ATTACK(fighter, 1, 0, Hash40::new("top"), 13.0, 270, 88, 0, 35, 7.0, 0.0, 4.0, 0.0, None, None, None, 1.1, 1.0, *ATTACK_SETOFF_KIND_OFF, *ATTACK_LR_CHECK_POS, false, 0, 0.0, 0, false, false, false, false, true, *COLLISION_SITUATION_MASK_GA, *COLLISION_CATEGORY_MASK_ALL, *COLLISION_PART_MASK_ALL, false, Hash40::new("collision_attr_fire"), *ATTACK_SOUND_LEVEL_L, *COLLISION_SOUND_ATTR_FIRE, *ATTACK_REGION_KICK);

                if AttackModule::is_infliction_status(fighter.module_accessor, *COLLISION_KIND_MASK_HIT) {
                    LUIGI_DAIR_DIVING[entry_id] = false;
                    LUIGI_DAIR_TIMER[entry_id] = 0;
                    AttackModule::clear(fighter.module_accessor, 1, false);
                    KineticModule::clear_speed_all(fighter.module_accessor);
                    KineticModule::add_speed(fighter.module_accessor, &Vector3f { x: 0.0, y: 2.3, z: 0.0 });
                    macros::EFFECT(fighter, Hash40::new("sys_bomb_d"), Hash40::new("top"), 0, 2, 0, 0, 0, 0, 1.1, 0, 0, 0, 0, 0, 0, true);
                    StatusModule::change_status_request_from_script(fighter.module_accessor, *FIGHTER_STATUS_KIND_FALL, true);
                    return;
                }
            }
        } else {
            if LUIGI_DAIR_DIVING[entry_id] {
                AttackModule::clear(fighter.module_accessor, 1, false);
            }
            LUIGI_DAIR_DIVING[entry_id] = false;
            LUIGI_DAIR_TIMER[entry_id] = 0;
        }

        // --- 3. MASCHINENGEWEHR-CANCEL (Jeder A-Druck bricht sofort ab & feuert die Hitbox ohne Ausholzeit!) ---
        let is_normal_attack = status_kind == *FIGHTER_STATUS_KIND_ATTACK
            || status_kind == *FIGHTER_STATUS_KIND_ATTACK_100
            || status_kind == *FIGHTER_STATUS_KIND_ATTACK_DASH
            || status_kind == *FIGHTER_STATUS_KIND_ATTACK_S3
            || status_kind == *FIGHTER_STATUS_KIND_ATTACK_HI3
            || status_kind == *FIGHTER_STATUS_KIND_ATTACK_LW3
            || status_kind == *FIGHTER_STATUS_KIND_ATTACK_S4_START
            || status_kind == *FIGHTER_STATUS_KIND_ATTACK_S4
            || status_kind == *FIGHTER_STATUS_KIND_ATTACK_HI4_START
            || status_kind == *FIGHTER_STATUS_KIND_ATTACK_HI4
            || status_kind == *FIGHTER_STATUS_KIND_ATTACK_LW4_START
            || status_kind == *FIGHTER_STATUS_KIND_ATTACK_LW4
            || status_kind == *FIGHTER_STATUS_KIND_ATTACK_AIR;

        if is_normal_attack {
            // Beschleunigt die Animation extrem (6x Tempo), damit die Hitbox sofort da ist!
            MotionModule::set_rate(fighter.module_accessor, 6.0);

            // Erlaubt sofortiges Abbrechen in die nächste Attacke – auch ohne Treffer!
            CancelModule::enable_cancel(fighter.module_accessor);

            // Wenn du mitten im Angriff erneut A drückst -> sofortiger Reset für den nächsten Schlag!
            if ControlModule::check_button_trigger(fighter.module_accessor, *CONTROL_PAD_BUTTON_ATTACK) {
                let reset_status = if is_air { *FIGHTER_STATUS_KIND_FALL } else { *FIGHTER_STATUS_KIND_WAIT };
                StatusModule::change_status_request_from_script(fighter.module_accessor, reset_status, true);
            }
        }
    }
}

pub fn install() {
    Agent::new("luigi")
        .on_line(Main, luigi_frame)
        .install();
}
