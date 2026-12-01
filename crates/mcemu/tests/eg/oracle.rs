use crate::mirror::Mirror;
use crate::rig::*;
use crate::state::State;
use mcedit::{Act, GoalState, Trial};

/// One step of a replay on both sides: the model's and the Z80's.
pub struct Both<'a, 'm> {
    pub eg: Eg,
    pub trial: Trial<'a>,
    pub mirror: &'m Mirror<'a>,
    pub steps: usize,
    pub label: String,
    pub log_at: u16,
    pub screen: Option<u32>,
}

impl<'a, 'm> Both<'a, 'm> {
    pub fn start(
        library: &[u8],
        base: u16,
        mirror: &'m Mirror<'a>,
        theorem: &str,
    ) -> Option<Both<'a, 'm>> {
        let id = mirror.db.find(theorem).unwrap();
        let mut trial = Trial::start(mirror.catalog.clone(), id).ok()?;
        trial.set_finish(false);
        let mut eg = Eg::new(library, base);
        assert_eq!(eg.start(mirror.number(theorem)), OK, "start {theorem}");
        eg.rig.poke(LOG_AT, &[0x77; EG_LOG_MAX]);
        assert_eq!(eg.log_start(LOG_AT), OK, "log start {theorem}");
        Some(Both {
            log_at: LOG_AT,
            screen: None,
            eg,
            trial,
            mirror,
            steps: 0,
            label: theorem.to_string(),
        })
    }

    /// A session the engine opened from `bytes` and the model opened from the same bytes.
    pub fn opened(eg: Eg, mirror: &'m Mirror<'a>, bytes: &[u8], label: &str) -> Both<'a, 'm> {
        let (trial, screen) = Trial::open(mirror.catalog.clone(), bytes).unwrap();
        Both {
            eg,
            trial,
            mirror,
            steps: 0,
            label: label.to_string(),
            log_at: LOG_AT,
            screen,
        }
    }

    /// Takes `step` on both sides. Returns the engine's status and the model's error, if any.
    pub fn step(&mut self, goal: u32, act: Act) -> (u8, Option<mcedit::Error>) {
        let (entry, regs_hl) = match act {
            Act::Apply(a) => ("EG_APPLY", self.mirror.catalog.number(a).unwrap() as u16),
            Act::Close(h) => {
                let at = self
                    .trial
                    .session()
                    .hypotheses()
                    .iter()
                    .position(|&(s, _)| s == h)
                    .unwrap();
                ("EG_CLOSE", at as u16)
            }
        };
        let mut regs = self.eg.regs(goal as u8, regs_hl);
        regs.de = 0;
        let out = self.eg.call(entry, regs);
        let model = match act {
            Act::Apply(a) => self.trial.apply(goal, a).map(drop),
            Act::Close(h) => self.trial.close(goal, h),
        };
        self.steps += 1;
        if model.is_ok() {
            assert_eq!(out.status(), OK, "the engine refused a step the model took");
            let word = match act {
                Act::Apply(_) => regs_hl,
                Act::Close(_) => 0x4000 | regs_hl,
            };
            assert_eq!(self.eg.log_append(self.log_at, goal as u8 | 0x80, word), OK);
            let screen = (!self.steps.is_multiple_of(3)).then_some(goal);
            assert_eq!(
                self.eg
                    .log_screen(self.log_at, screen.map_or(0xFF, |g| g as u8)),
                OK
            );
            self.screen = screen;
            assert_eq!(
                out.hl as usize,
                self.trial.work(),
                "visits of {} step {} {:?} on goal {goal}: {} conditions, {} goals, term {:?}",
                self.label,
                self.steps,
                act,
                self.trial.counts().conditions,
                self.trial.session().goal_count(),
                self.trial.session().show_goal(goal)
            );
        }
        (out.status(), model.err())
    }

    /// Every field the brief names, compared after a step.
    pub fn compare(&mut self, ctx: &str) {
        let st = State::read(&mut self.eg);
        let log = self.eg.log_bytes(self.log_at);
        assert_eq!(log, self.trial.save(self.screen), "{ctx}: the log's bytes");
        let session = self.trial.session();
        let store = session.store();
        let counts = self.trial.counts();
        assert_eq!(st.goals(), session.goal_count(), "{ctx}: goals");
        assert_eq!(st.unknowns(), store.meta_count(), "{ctx}: unknowns");
        assert_eq!(st.heap_used(), counts.heap, "{ctx}: heap bytes");
        assert_eq!(st.conds(), session.sizes().conditions, "{ctx}: conditions");
        assert_eq!(st.conds(), counts.conditions, "{ctx}: counted conditions");
        let mut open = 0;
        for g in 0..session.goal_count() {
            let goal = session.goal(g as u32).unwrap();
            let e = st.goal(g);
            let mut want = Vec::new();
            self.mirror.resolved(store, goal.term, &mut want);
            let mut got = Vec::new();
            st.resolve(e.term, &mut got);
            assert_eq!(got, want, "{ctx}: goal {g}'s term");
            match goal.state {
                GoalState::Open => {
                    open += 1;
                    assert_eq!(e.state, 0, "{ctx}: goal {g} open");
                }
                GoalState::Applied {
                    assertion,
                    metas,
                    first,
                } => {
                    assert_eq!(e.state, 1, "{ctx}: goal {g} applied");
                    assert_eq!(
                        usize::from(e.number),
                        self.mirror.catalog.number(assertion).unwrap(),
                        "{ctx}: goal {g}'s assertion"
                    );
                    assert_eq!(
                        u32::from(e.first_unknown),
                        metas,
                        "{ctx}: goal {g} first unknown"
                    );
                    assert_eq!(
                        u32::from(e.first_child),
                        first,
                        "{ctx}: goal {g} first child"
                    );
                    assert_eq!(
                        e.children,
                        session.children(g as u32).len(),
                        "{ctx}: children"
                    );
                }
                GoalState::Closed { hyp } => {
                    assert_eq!(e.state, 2, "{ctx}: goal {g} closed");
                    let at = session
                        .hypotheses()
                        .iter()
                        .position(|&(s, _)| s == hyp)
                        .unwrap();
                    assert_eq!(usize::from(e.number), at, "{ctx}: goal {g}'s hypothesis");
                }
            }
        }
        assert_eq!(st.byte("V_NOPEN"), open, "{ctx}: open goals");
        for m in 0..store.meta_count() {
            let (bound, var) = st.unknown(m);
            assert_eq!(
                bound != 0,
                !store.is_unbound(m as u32),
                "{ctx}: unknown {m} bound"
            );
            let node = store.meta_term(m as u32).unwrap();
            let mut want = Vec::new();
            self.mirror.resolved(store, node, &mut want);
            let mut got = Vec::new();
            if bound == 0 {
                got.extend([0xFF, m as u8]);
            } else {
                st.resolve(bound, &mut got);
            }
            assert_eq!(want, got, "{ctx}: unknown {m}");
            assert_eq!(
                Some(self.mirror.typecode(var)),
                store.meta_typecode(m as u32),
                "{ctx}: unknown {m}'s typecode"
            );
        }
    }
}
