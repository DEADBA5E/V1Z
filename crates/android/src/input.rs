use android_activity::input::{MotionAction, MotionEvent};
use egui::{Pos2, TouchPhase};
use show::Host;

pub fn touch(motion: &MotionEvent<'_>, scale: f32, host: &mut Host) {
    let action = motion.action();
    let acting = motion.pointer_index();
    for (i, p) in motion.pointers().enumerate() {
        let phase = match action {
            MotionAction::Down => TouchPhase::Start,
            MotionAction::PointerDown if i == acting => TouchPhase::Start,
            MotionAction::Up => TouchPhase::End,
            MotionAction::PointerUp if i == acting => TouchPhase::End,
            MotionAction::Cancel => TouchPhase::Cancel,
            MotionAction::Move | MotionAction::PointerDown | MotionAction::PointerUp => {
                TouchPhase::Move
            }
            _ => continue,
        };
        let pos = Pos2::new(p.x() / scale, p.y() / scale);
        host.touch(p.pointer_id() as u64, phase, pos);
    }
}
