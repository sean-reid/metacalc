use crate::rig::*;
use mcemu::Stop;

/// The most visits one condition made in a whole finish, run an instruction at a time: at each
/// entry of fin_account the visits since its last call are the condition just checked.
pub fn stepped_condition_visits(eg: &mut Eg, budget: u16) -> u16 {
    let account = eg.rig.label("FIN_ACCOUNT");
    let (visits, last) = (k("V_VISITS"), k("V_LAST"));
    let mut most = 0;
    for call in 0.. {
        let mut regs = eg.regs(u8::from(call == 0), 0x5A5A);
        regs.bc = budget;
        eg.rig.prepare("EG_FINISH", regs);
        let mut run = eg.rig.m.run(eg.rig.label("CALL_ENTRY"), 1);
        loop {
            if eg.rig.m.pc() == account {
                let (now, then) = (eg.word(visits), eg.word(last));
                most = most.max(now.wrapping_sub(then));
            }
            if run.stop == Stop::Halted {
                break;
            }
            assert_eq!(run.stop, Stop::Limit);
            run = eg.rig.m.resume(1);
        }
        let status = eg.rig.outcome(0).status();
        if status != MORE {
            assert_eq!(status, OK);
            break;
        }
    }
    most
}

/// EG_DONE as it stands when the finish, run an instruction at a time from the start, first reaches
/// `label`: None when the finish ends without reaching it. The machine is left where it stopped.
pub fn done_when_reached(eg: &mut Eg, budget: u16, label: &str) -> Option<Vec<u8>> {
    let target = eg.rig.label(label);
    for call in 0.. {
        let mut regs = eg.regs(u8::from(call == 0), 0x5A5A);
        regs.bc = budget;
        eg.rig.prepare("EG_FINISH", regs);
        let mut run = eg.rig.m.run(eg.rig.label("CALL_ENTRY"), 1);
        loop {
            if eg.rig.m.pc() == target {
                return Some(eg.bytes(k("EG_DONE"), k("EG_DONE_SIZE")));
            }
            if run.stop == Stop::Halted {
                break;
            }
            assert_eq!(run.stop, Stop::Limit);
            run = eg.rig.m.resume(1);
        }
        if eg.rig.outcome(0).status() != MORE {
            return None;
        }
    }
    None
}
