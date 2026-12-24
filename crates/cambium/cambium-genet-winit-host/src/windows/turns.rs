use cambium::ProjectionId;

#[derive(Default)]
pub(super) struct FrameTurns {
    waiting: Vec<ProjectionId>,
}

impl FrameTurns {
    pub(super) fn order(&mut self, waiting: &[ProjectionId]) -> Vec<ProjectionId> {
        self.waiting.retain(|id| waiting.contains(id));
        for id in waiting {
            if !self.waiting.contains(id) {
                self.waiting.push(*id);
            }
        }
        self.waiting.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: ProjectionId = ProjectionId(0);
    const B: ProjectionId = ProjectionId(1);
    const C: ProjectionId = ProjectionId(2);

    #[test]
    fn windows_that_all_keep_asking_get_the_same_number_of_frames() {
        let mut turns = FrameTurns::default();
        let mut drawing = A;
        let mut frames = [0; 3];
        for _ in 0..30 {
            let waiting = [A, B, C].map(|id| (id != drawing).then_some(id));
            let waiting = waiting.into_iter().flatten().collect::<Vec<_>>();
            drawing = turns.order(&waiting)[0];
            frames[drawing.0 as usize] += 1;
        }
        assert_eq!(frames, [10, 10, 10]);
    }

    #[test]
    fn a_window_keeps_its_place_until_it_stops_waiting() {
        let mut turns = FrameTurns::default();
        assert_eq!(turns.order(&[C]), [C]);
        assert_eq!(turns.order(&[A, C]), [C, A]);
        assert_eq!(turns.order(&[A, B, C]), [C, A, B]);
        assert_eq!(turns.order(&[A, B]), [A, B]);
        assert_eq!(turns.order(&[A, B, C]), [A, B, C]);
        assert!(turns.order(&[]).is_empty());
    }
}
